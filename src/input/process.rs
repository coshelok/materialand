//! Spawn and reap clients off the input thread. A public display name is the
//! only child-supplied text allowed in feedback. Never log argv, environment,
//! the launch path, child output or the raw error (which can include a path).
use crate::{app::Wake, notifications::Notice};
use std::{
    cell::Cell,
    io,
    os::unix::process::{CommandExt, ExitStatusExt},
    process::{Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};

const STARTUP: Duration = Duration::from_secs(2);

type Failure = (u64, Notice);

pub(crate) struct Launches {
    next_id: Cell<u64>,
    pub wake: Wake,
    pub direct_session: bool,
    failures: SyncSender<Failure>,
    pending: Receiver<Failure>,
}

impl Default for Launches {
    fn default() -> Self {
        let (failures, pending) = mpsc::sync_channel(32);
        Self {
            wake: Wake::default(),
            direct_session: false,
            next_id: Cell::new(1),
            failures,
            pending,
        }
    }
}

impl Launches {
    /// The ID ties a failing child to its own pending window animation.
    pub fn spawn_program(&self, args: &[String], name: &str) -> Option<u64> {
        let (program, args) = args.split_first()?;
        let mut command = Command::new(program);
        command
            .args(args)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DBUS_STARTER_ADDRESS")
            .env_remove("DBUS_STARTER_BUS_TYPE")
            .env("XDG_SESSION_TYPE", "wayland")
            .env("XDG_CURRENT_DESKTOP", "Materialand");
        self.launch(command, name)
    }

    pub(super) fn spawn_system(&self, args: &[&str], name: &str) {
        let Some((program, args)) = args.split_first() else {
            return;
        };
        let mut command = Command::new(program);
        command.args(args);
        self.launch(command, name);
    }

    pub fn errors(&self) -> impl Iterator<Item = Failure> + '_ {
        self.pending.try_iter()
    }

    pub fn failed(&self, name: &str, error: io::Error) {
        report(&self.failures, &self.wake, 0, name, spawn_reason(error));
    }

    fn launch(&self, mut command: Command, name: &str) -> Option<u64> {
        if self.direct_session {
            restore_child_signals(&mut command);
        }
        let id = self.next_id.get();
        self.next_id.set(id.wrapping_add(1).max(1));
        let failures = self.failures.clone();
        let wake = self.wake.clone();
        let label = name.chars().take(128).collect::<String>();
        // The same worker that waits for the child handles slow exec() calls.
        // Failure to allocate a worker never leaves an unreaped process behind.
        if let Err(error) = std::thread::Builder::new()
            .name("app-launch".into())
            .spawn(move || {
                if let Some(reason) = run(command) {
                    report(&failures, &wake, id, &label, reason);
                }
            })
        {
            self.failed(name, error);
            return None;
        }
        Some(id)
    }
}

// calloop blocks these signals on the DRM event thread for signalfd. Both
// the worker and any fork inherit its mask, which otherwise survives exec.
fn restore_child_signals(command: &mut Command) {
    // SAFETY: this runs in the single-threaded child only. All signal-set
    // calls are async-signal-safe and the mask storage lives on its stack.
    unsafe {
        command.pre_exec(|| {
            let mut mask = std::mem::zeroed::<libc::sigset_t>();
            if libc::sigemptyset(&mut mask) != 0
                || libc::sigaddset(&mut mask, libc::SIGINT) != 0
                || libc::sigaddset(&mut mask, libc::SIGTERM) != 0
                || libc::sigprocmask(libc::SIG_UNBLOCK, &mask, std::ptr::null_mut()) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

fn run(mut command: Command) -> Option<String> {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    drop(command); // Discard arguments even if the child lives for hours.
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return Some(spawn_reason(error)),
    };
    let start = Instant::now();
    let status = child.wait().ok()?;
    exit_reason(status, start.elapsed())
}

fn spawn_reason(error: io::Error) -> String {
    match error.raw_os_error() {
        Some(libc::ENOENT) => "Program or interpreter not found".into(),
        Some(libc::EACCES | libc::EPERM) => "Permission denied".into(),
        Some(libc::ENOTDIR) => "Invalid program path".into(),
        Some(libc::ENOEXEC) => "Unsupported executable format".into(),
        Some(libc::ENOMEM) => "Out of memory".into(),
        Some(libc::EAGAIN) => "System busy. Try again shortly".into(),
        Some(n) => format!("Could not start process (OS error {n})"),
        None => format!("Could not start process ({})", error.kind()),
    }
}

fn exit_reason(status: ExitStatus, elapsed: Duration) -> Option<String> {
    // Successful single-instance launchers often exit immediately. A later
    // nonzero exit is not evidence that the program failed to open.
    if elapsed > STARTUP || status.success() {
        return None;
    }
    match status.code() {
        Some(code) => Some(format!("Exited during startup (code {code})")),
        None => status
            .signal()
            .map(|n| format!("Stopped during startup (signal {n})")),
    }
}

fn report(tx: &SyncSender<Failure>, wake: &Wake, id: u64, name: &str, reason: String) {
    tracing::warn!(%reason, "application launch failed");
    let name: String = name.chars().filter(|c| !c.is_control()).take(128).collect();
    let notice = Notice {
        app: "MateriaLand".into(),
        summary: format!("Could not start {name}"),
        body: reason,
        ..Default::default()
    };
    if tx.try_send((id, notice)).is_ok() {
        wake.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_exec_only_reports_public_label_and_redacted_reason() {
        let launches = Launches::default();
        let launch_id =
            launches.spawn_program(&["/dev/null/private".into(), "secret".into()], "Map\ns");
        let (id, failure) = launches
            .pending
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!(Some(id), launch_id);
        assert_eq!(failure.summary, "Could not start Maps");
        assert!(!format!("{failure:?}").contains("private"));
        assert!(!format!("{failure:?}").contains("secret"));
        assert_eq!(
            spawn_reason(io::Error::from_raw_os_error(libc::EACCES)),
            "Permission denied"
        );
        assert_eq!(
            spawn_reason(io::Error::from_raw_os_error(libc::ENOENT)),
            "Program or interpreter not found"
        );
        assert!(!spawn_reason(io::Error::other("private")).contains("private"));
    }

    #[test]
    fn direct_session_children_can_receive_termination_signals() {
        use calloop::signals::{Signal, Signals};
        let _signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM]).unwrap();
        let launches = Launches {
            direct_session: true,
            ..Default::default()
        };
        // Signal only this temporary shell. With a leaked mask it exits 42.
        let id = launches.spawn_program(
            &[
                "/bin/sh".into(),
                "-c".into(),
                "kill -TERM $$; exit 42".into(),
            ],
            "Test",
        );
        let (failed, notice) = launches
            .pending
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!(id, Some(failed));
        assert_eq!(
            notice.body,
            format!("Stopped during startup (signal {})", libc::SIGTERM)
        );
    }

    #[test]
    fn successful_handoffs_and_late_errors_are_silent() {
        assert_eq!(run(Command::new("/bin/true")), None);
        assert_eq!(
            run(Command::new("/bin/false")).unwrap(),
            "Exited during startup (code 1)"
        );
        let failed = ExitStatus::from_raw(42 << 8);
        assert_eq!(
            exit_reason(failed, STARTUP + Duration::from_millis(1)),
            None
        );
        let killed = ExitStatus::from_raw(libc::SIGABRT);
        assert!(exit_reason(killed, Duration::ZERO)
            .unwrap()
            .contains("signal"));
    }
}
