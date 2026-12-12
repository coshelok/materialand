//! Output selection is independent of the system bus and never blocks a frame.
use super::command;
use std::{
    io,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Output {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub outputs: Vec<Output>,
    pub current: String,
    pub loading: bool,
    pub pending: Option<String>,
    pub error: Option<&'static str>,
}

#[derive(Default)]
pub struct Audio {
    wake: crate::app::Wake,
    response: Option<Receiver<Snapshot>>,
    next_refresh: Option<Instant>,
}

impl Audio {
    pub fn new(wake: crate::app::Wake) -> Self {
        Self {
            wake,
            ..Default::default()
        }
    }

    pub fn poll(&mut self, open: bool, view: &mut Snapshot) -> bool {
        // Let an in-flight request finish when the page closes. Reopening it
        // rapidly must not spawn another pactl process for every click.
        if !open {
            self.next_refresh = None;
            if self.response.is_none() {
                return false;
            }
        }
        let mut changed = false;
        if let Some(rx) = &self.response {
            let next = match rx.try_recv() {
                Ok(snapshot) => snapshot,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Snapshot::unavailable(),
            };
            self.response = None;
            changed = *view != next;
            *view = next;
            self.next_refresh = open.then(|| Instant::now() + Duration::from_secs(4));
        }
        if open
            && self
                .next_refresh
                .is_none_or(|deadline| Instant::now() >= deadline)
        {
            if self.next_refresh.is_none() {
                *view = Snapshot {
                    loading: true,
                    ..Snapshot::default()
                };
                changed = true;
            }
            self.request(None);
        }
        changed
    }

    pub fn select(&mut self, index: usize, view: &mut Snapshot) -> bool {
        let Some(output) = view.outputs.get(index) else {
            return false;
        };
        if view.pending.is_some() || view.current == output.name {
            return false;
        }
        view.pending = Some(output.name.clone());
        view.error = None;
        self.request(view.pending.clone());
        true
    }

    fn request(&mut self, target: Option<String>) {
        // A selection supersedes any older read already in flight.
        let (tx, rx) = mpsc::channel();
        self.response = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let result = snapshot(target.as_deref(), |args| {
                command::run("pactl", args, Duration::from_secs(2))
            });
            if tx.send(result).is_ok() {
                wake.notify();
            }
        });
    }
}

impl Snapshot {
    fn unavailable() -> Self {
        Self {
            error: Some("Audio unavailable. Check pactl and the audio service."),
            ..Self::default()
        }
    }
}

fn snapshot(target: Option<&str>, mut run: impl FnMut(&[&str]) -> io::Result<String>) -> Snapshot {
    let rejected = target.is_some_and(|name| run(&["set-default-sink", name]).is_err());
    let Ok(data) = run(&["-f", "json", "list", "sinks"]) else {
        return Snapshot::unavailable();
    };
    let Ok(mut outputs) = serde_json::from_str::<Vec<Output>>(&data) else {
        return Snapshot::unavailable();
    };
    outputs.retain(|o| !o.name.is_empty());
    let current = if outputs.is_empty() {
        String::new()
    } else {
        let Ok(current) = run(&["get-default-sink"]) else {
            return Snapshot::unavailable();
        };
        current
    };
    let error = (rejected || target.is_some_and(|name| name != current))
        .then_some("Couldn’t change audio output");
    Snapshot {
        outputs,
        current,
        loading: false,
        pending: None,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_is_confirmed_by_rereading_the_server() {
        for (applied, default) in [(true, "usb"), (false, "speakers")] {
            let result = snapshot(Some("usb"), |cmd| match cmd {
                ["set-default-sink", "usb"] => Ok(String::new()),
                ["-f", "json", "list", "sinks"] => Ok(
                    r#"[{"name":"speakers"},{"name":"usb","description":"USB headphones"}]"#.into(),
                ),
                ["get-default-sink"] => Ok(default.into()),
                _ => panic!("unexpected command {cmd:?}"),
            });
            assert_eq!(result.outputs[1].description, "USB headphones");
            assert_eq!(result.current, default);
            assert_eq!(result.error.is_none(), applied);
        }
    }
    #[test]
    fn closing_and_reopening_the_page_reuses_a_pending_read() {
        let (tx, rx) = mpsc::channel();
        let mut audio = Audio {
            response: Some(rx),
            ..Audio::default()
        };
        let mut view = Snapshot {
            loading: true,
            ..Snapshot::default()
        };
        assert!(!audio.poll(false, &mut view));
        assert!(!audio.poll(true, &mut view));
        tx.send(Snapshot::unavailable()).unwrap();
        assert!(audio.poll(true, &mut view));
        assert!(view.error.is_some() && !view.loading);
        assert!(!audio.poll(false, &mut view));
        assert!(audio.next_refresh.is_none() && audio.response.is_none());
    }

    #[test]
    fn missing_audio_and_empty_device_lists_are_distinct() {
        assert!(snapshot(None, |_| Err(io::ErrorKind::NotFound.into()))
            .error
            .is_some());
        assert_eq!(snapshot(None, |_| Ok("[]".into())), Snapshot::default());
        assert!(snapshot(None, |_| Ok("invalid".into())).error.is_some());
    }
}
