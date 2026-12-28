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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub percent: u16,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjustment {
    Level(u8),
    Mute(bool),
}

#[derive(serde::Deserialize)]
struct Sink {
    #[serde(flatten)]
    output: Output,
    // Optional on older servers. Missing volume data must not prevent
    // choosing a device or masquerade as zero volume.
    #[serde(default)]
    volume: serde_json::Value,
    mute: Option<bool>,
}
impl Sink {
    fn volume(&self) -> Option<Volume> {
        let channels = self.volume.as_object()?;
        // pactl normalizes the unamplified maximum to 65536. Use the
        // loudest channel, keeping values above 100% visible until edited.
        let raw = channels
            .values()
            .filter_map(|ch| ch.get("value")?.as_u64())
            .max()?;
        let percent = raw.checked_mul(100)?.checked_add(32768)? / 65536;
        Some(Volume {
            percent: u16::try_from(percent).ok()?,
            muted: self.mute?,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub outputs: Vec<Output>,
    pub current: String,
    pub volume: Option<Volume>,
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
            self.request(None, None);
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
        self.request(view.pending.clone(), None);
        true
    }

    /// One write per completed gesture, always addressed to the sink the
    /// user saw at press time. Confirm its state with a fresh query.
    pub fn adjust(&mut self, sink: &str, change: Adjustment, view: &mut Snapshot) -> bool {
        if sink.is_empty()
            || view.current != sink
            || view.volume.is_none()
            || view.pending.is_some()
        {
            return false;
        }
        let Some(v) = view.volume.as_mut() else {
            return false;
        };
        match change {
            Adjustment::Level(value) => v.percent = u16::from(value.min(100)),
            Adjustment::Mute(mute) => v.muted = mute,
        }
        view.pending = Some(sink.into());
        view.error = None;
        self.request(None, Some((sink.to_string(), change)));
        true
    }

    fn request(&mut self, target: Option<String>, adjustment: Option<(String, Adjustment)>) {
        // A selection supersedes any older read already in flight.
        let (tx, rx) = mpsc::channel();
        self.response = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let run = |args: &[&str]| command::run("pactl", args, Duration::from_secs(2));
            let result = if let Some((sink, change)) = adjustment {
                adjust(&sink, change, run)
            } else {
                snapshot(target.as_deref(), run)
            };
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

fn adjust(
    sink: &str,
    change: Adjustment,
    mut run: impl FnMut(&[&str]) -> io::Result<String>,
) -> Snapshot {
    let (verb, value) = match change {
        Adjustment::Level(level) => ("set-sink-volume", format!("{}%", level.min(100))),
        Adjustment::Mute(mute) => ("set-sink-mute", u8::from(mute).to_string()),
    };
    let failed = run(&[verb, sink, &value]).is_err();
    let mut next = snapshot(None, run);
    if next.current == sink
        && (failed
            || next.volume.is_none_or(|v| match change {
                Adjustment::Level(level) => v.percent != u16::from(level.min(100)),
                Adjustment::Mute(mute) => v.muted != mute,
            }))
    {
        next.error = Some("Couldn’t change volume");
    }
    next
}

fn snapshot(target: Option<&str>, mut run: impl FnMut(&[&str]) -> io::Result<String>) -> Snapshot {
    let rejected = target.is_some_and(|name| run(&["set-default-sink", name]).is_err());
    let Ok(data) = run(&["-f", "json", "list", "sinks"]) else {
        return Snapshot::unavailable();
    };
    let Ok(mut sinks) = serde_json::from_str::<Vec<Sink>>(&data) else {
        return Snapshot::unavailable();
    };
    sinks.retain(|s| !s.output.name.is_empty());
    let current = if sinks.is_empty() {
        String::new()
    } else {
        let Ok(current) = run(&["get-default-sink"]) else {
            return Snapshot::unavailable();
        };
        current
    };
    let error = (rejected || target.is_some_and(|name| name != current))
        .then_some("Couldn’t change audio output");
    let volume = sinks
        .iter()
        .find(|s| s.output.name == current)
        .and_then(Sink::volume);
    Snapshot {
        outputs: sinks.into_iter().map(|s| s.output).collect(),
        current,
        volume,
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

#[cfg(test)]
mod volume_tests {
    use super::*;
    const JSON: &str = r#"[{"name":"usb","mute":true,"volume":{"left":{"value":32000},"right":{"value":32768}}},{"name":"speakers","mute":false,"volume":{"mono":{"value":81920}}}]"#;
    #[test]
    fn volume_reads_the_default_sink_and_verifies_normalized_levels() {
        let run = |cmd: &[&str]| match cmd {
            ["-f", "json", "list", "sinks"] => Ok(JSON.into()),
            ["get-default-sink"] => Ok("usb".into()),
            ["set-sink-volume", "usb", "50%" | "100%"] | ["set-sink-mute", "usb", "1"] => {
                Ok(String::new())
            }
            _ => panic!("unexpected {cmd:?}"),
        };
        let next = adjust("usb", Adjustment::Level(50), run);
        assert_eq!(
            next.volume,
            Some(Volume {
                percent: 50,
                muted: true
            })
        );
        assert_eq!(next.error, None);
        assert!(adjust("usb", Adjustment::Level(180), run).error.is_some());
        assert_eq!(adjust("usb", Adjustment::Mute(true), run).error, None);
        let amplified = snapshot(None, |cmd| {
            if cmd == ["get-default-sink"] {
                Ok("speakers".into())
            } else {
                run(cmd)
            }
        });
        assert_eq!(
            amplified.volume,
            Some(Volume {
                percent: 125,
                muted: false
            })
        );
    }
    #[test]
    fn no_volume_or_changed_sink_never_starts_an_adjustment() {
        let mut audio = Audio::default();
        let mut view = Snapshot {
            current: "speakers".into(),
            ..Default::default()
        };
        assert!(!audio.adjust("speakers", Adjustment::Level(50), &mut view));
        view.volume = Some(Volume {
            percent: 10,
            muted: false,
        });
        assert!(!audio.adjust("usb", Adjustment::Mute(true), &mut view));
        assert!(audio.response.is_none());
    }
}
