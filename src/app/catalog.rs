//! Scan once for startup identities. The worker decodes the first artwork
//! concurrently with startup, then publishes complete replacements between frames.
mod watch;
use super::Wake;
use crate::{
    config::{self, AppEntry},
    desktop::State,
    graphics::app_icons::AppIcons,
};
use std::{io, os::unix::net::UnixStream, path::PathBuf, sync::mpsc, thread, time::Duration};
use watch::Watch;

struct Snapshot {
    apps: Vec<AppEntry>,
    terminal: AppEntry,
    icons: AppIcons,
}

pub(crate) struct Catalog {
    updates: mpsc::Receiver<Snapshot>,
    // Closing this endpoint interrupts the worker even if no packages change.
    _lifetime: UnixStream,
}

impl Catalog {
    pub(super) fn start(dirs: Vec<PathBuf>, wake: Wake) -> io::Result<(Vec<AppEntry>, Self)> {
        let (lifetime, stop) = UnixStream::pair()?;
        // Bound memory when the session is inactive. Dropping the receiver
        // also releases the sender if blocked on a full channel.
        let (tx, updates) = mpsc::sync_channel(1);
        let (mut watch, mut apps) = Watch::scan(&dirs);
        let initial = apps.clone();
        thread::Builder::new()
            .name("app-catalog".into())
            .spawn(move || {
                loop {
                    let snapshot = Snapshot {
                        terminal: config::select_terminal(&apps),
                        icons: AppIcons::load(&apps),
                        apps,
                    };
                    if tx.send(snapshot).is_err() {
                        return;
                    }
                    wake.notify();
                    match watch.changed(&stop) {
                        Ok(false) => return,
                        Ok(true) => (),
                        Err(error) => {
                            tracing::warn!(%error, "application catalog watcher stopped");
                            return;
                        }
                    }
                    // Coalesce a package transaction. Rebuild the watch set as we
                    // traverse so moves/deletions cannot leave orphaned watches.
                    thread::sleep(Duration::from_millis(180));
                    (watch, apps) = Watch::scan(&dirs);
                }
            })?;
        Ok((
            initial,
            Self {
                updates,
                _lifetime: lifetime,
            },
        ))
    }
}

pub(super) fn poll(state: &mut State) -> bool {
    let Some(snapshot) = state
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.updates.try_iter().last())
    else {
        return false;
    };
    let apps = crate::shell::Shell::session_apps(snapshot.apps);
    if apps != state.shell.apps || snapshot.terminal != state.shell.terminal_app {
        state.shortcut_drag = None;
        if state.shell.launcher_open {
            crate::input::stop_touchpad_scroll(state);
        }
        state.shell.replace_apps(apps, snapshot.terminal);
    }
    state.shell.set_app_icons(snapshot.icons);
    if let Some(switcher) = &mut state.switcher {
        switcher.cache = None;
    }
    true
}

#[cfg(test)]
mod tests;
