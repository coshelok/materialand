//! MPRIS on the compositor's private session bus. Query only while a player surface is visible.
use super::bus::Properties;
use std::{sync::mpsc, time::Duration};
use tokio::time::timeout;
use zbus::Connection;

const PATH: &str = "/org/mpris/MediaPlayer2";
const INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const PREFIX: &str = "org.mpris.MediaPlayer2.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Previous,
    PlayPause,
    Next,
}
impl Command {
    fn method(self) -> &'static str {
        match self {
            Self::Previous => "Previous",
            Self::PlayPause => "PlayPause",
            Self::Next => "Next",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Player {
    pub owner: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub failed: bool,
    pub enabled: [bool; 3],
}
impl Player {
    fn from_properties(owner: String, name: &str, mut props: Properties) -> Option<Self> {
        let metadata = props
            .remove("Metadata")
            .and_then(|v| Properties::try_from(v).ok())
            .unwrap_or_default();
        let playing = string(&props, "PlaybackStatus")? == "Playing";
        let flag = |key: &str| {
            props
                .get(key)
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false)
        };
        let fallback = name
            .trim_start_matches(PREFIX)
            .split('.')
            .next()
            .unwrap_or(name);
        let title = string(&metadata, "xesam:title")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(fallback);
        let artists = metadata
            .get("xesam:artist")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| Vec::<String>::try_from(v).ok())
            .unwrap_or_default();
        let artist = artists.first().map_or(fallback, String::as_str);
        let clean = |s: &str| s.chars().filter(|c| !c.is_control()).take(256).collect();
        let enabled = if flag("CanControl") {
            [
                flag("CanGoPrevious"),
                flag("CanPause") && (playing || flag("CanPlay")),
                flag("CanGoNext"),
            ]
        } else {
            [false; 3]
        };
        Some(Self {
            owner,
            title: clean(title),
            artist: clean(artist),
            playing,
            enabled,
            failed: false,
        })
    }
}
fn string<'a>(props: &'a Properties, key: &str) -> Option<&'a str> {
    props.get(key).and_then(|v| <&str>::try_from(v).ok())
}

async fn read(conn: &Connection) -> Option<Player> {
    let list = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await
        .ok()?;
    let mut names = list.body().deserialize::<Vec<String>>().ok()?;
    names.retain(|n| n.starts_with(PREFIX));
    names.sort();
    let mut paused = None;
    let mut stopped = None;
    for name in names {
        let call = conn.call_method(
            Some(name.as_str()),
            PATH,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &(INTERFACE,),
        );
        let answer = timeout(Duration::from_millis(450), call).await;
        let Ok(Ok(reply)) = answer else {
            continue;
        };
        let Ok(props) = reply.body().deserialize::<Properties>() else {
            continue;
        };
        let Some(owner) = reply.header().sender().map(ToString::to_string) else {
            continue;
        };
        let is_paused = string(&props, "PlaybackStatus") == Some("Paused");
        let Some(player) = Player::from_properties(owner, &name, props) else {
            continue;
        };
        if player.playing {
            return Some(player);
        }
        if is_paused {
            paused.get_or_insert(player);
        } else {
            stopped.get_or_insert(player);
        }
    }
    paused.or(stopped)
}

async fn send(conn: &Connection, owner: &str, action: Command) -> bool {
    // Use the unique owner from GetAll, so a replacement process never receives stale input.
    matches!(
        timeout(
            Duration::from_secs(1),
            conn.call_method(Some(owner), PATH, Some(INTERFACE), action.method(), &())
        )
        .await,
        Ok(Ok(_))
    )
}

enum Request {
    Visible(bool),
    Control(String, Command),
}
struct Worker {
    tx: mpsc::Sender<Request>,
    rx: mpsc::Receiver<Option<Player>>,
}
#[derive(Default)]
pub struct Media {
    wake: crate::app::Wake,
    worker: Option<Worker>,
    open: bool,
}
impl Media {
    pub fn new(wake: crate::app::Wake) -> Self {
        Self {
            wake,
            ..Default::default()
        }
    }
    pub fn poll(&mut self, open: bool, view: &mut Option<Player>) -> bool {
        if open != self.open {
            self.open = open;
            let worker = self
                .worker
                .get_or_insert_with(|| Worker::start(self.wake.clone()));
            let _ = worker.tx.send(Request::Visible(open));
        }
        let Some(worker) = &self.worker else {
            return false;
        };
        let Some(next) = worker.rx.try_iter().last() else {
            return false;
        };
        let changed = *view != next;
        *view = next;
        changed
    }
    pub fn command(&self, player: &Player, cmd: Command) {
        if let Some(worker) = &self.worker {
            if self.open && player.enabled[cmd as usize] {
                let _ = worker.tx.send(Request::Control(player.owner.clone(), cmd));
            }
        }
    }
}
impl Worker {
    fn start(wake: crate::app::Wake) -> Self {
        let (tx, requests) = mpsc::channel();
        let (updates, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            let mut connection = None;
            let mut visible = false;
            let mut last = None;
            loop {
                let request = if visible {
                    match requests.recv_timeout(Duration::from_secs(2)) {
                        Ok(req) => Some(req),
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                    }
                } else {
                    let Ok(req) = requests.recv() else { break };
                    Some(req)
                };
                if let Some(Request::Visible(open)) = request {
                    visible = open;
                    if !open {
                        continue;
                    }
                }
                let next = rt.block_on(async {
                    if connection.is_none() {
                        let attempt = timeout(Duration::from_secs(1), Connection::session()).await;
                        connection = attempt.ok()?.ok();
                    }
                    let conn = connection.as_ref()?;
                    let failed = if let Some(Request::Control(owner, cmd)) = request {
                        !send(conn, &owner, cmd).await
                    } else {
                        false
                    };
                    let mut player = timeout(Duration::from_secs(2), read(conn)).await.ok()??;
                    player.failed = failed;
                    Some(player)
                });
                if next != last {
                    last = next.clone();
                    if updates.send(next).is_err() {
                        break;
                    }
                    wake.notify();
                }
            }
        });
        Self { tx, rx }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, time::Instant};
    use zbus::zvariant::Value;
    struct TestPlayer(tokio::sync::mpsc::UnboundedSender<Command>);
    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl TestPlayer {
        #[zbus(property)]
        fn playback_status(&self) -> &str {
            "Playing"
        }
        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_pause(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, Value<'static>> {
            HashMap::from([
                ("xesam:title".into(), Value::from("Demo track")),
                ("xesam:artist".into(), Value::from(vec!["An artist"])),
            ])
        }
        fn play_pause(&self) {
            let _ = self.0.send(Command::PlayPause);
        }
        fn previous(&self) {
            let _ = self.0.send(Command::Previous);
        }
        fn next(&self) {
            let _ = self.0.send(Command::Next);
        }
    }

    #[test]
    #[ignore = "requires private D-Bus"]
    fn real_private_bus_exposes_metadata_and_all_transport_commands() {
        let _bus = crate::app::session_bus::SessionBus::start().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let conn = zbus::connection::Builder::session()
                .unwrap()
                .name("org.mpris.MediaPlayer2.demo")
                .unwrap()
                .serve_at(PATH, TestPlayer(tx))
                .unwrap()
                .build()
                .await
                .unwrap();
            let mut media = Media::default();
            let mut view = None;
            assert!(!media.poll(false, &mut view));
            assert!(media.worker.is_none());
            let until = Instant::now() + Duration::from_secs(5);
            while !media.poll(true, &mut view) {
                assert!(Instant::now() < until, "missing media card");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let player = view.as_ref().unwrap();
            assert_eq!(player.title, "Demo track");
            assert_eq!(player.artist, "An artist");
            assert!(player.playing);
            for action in [Command::Previous, Command::PlayPause, Command::Next] {
                media.command(player, action);
                assert_eq!(
                    timeout(Duration::from_secs(2), rx.recv())
                        .await
                        .unwrap()
                        .unwrap(),
                    action
                );
            }
            conn.release_name("org.mpris.MediaPlayer2.demo")
                .await
                .unwrap();
            media.poll(false, &mut view);
            let until = Instant::now() + Duration::from_secs(5);
            while view.is_some() {
                media.poll(true, &mut view);
                assert!(Instant::now() < until, "stale media card");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
    }
}
