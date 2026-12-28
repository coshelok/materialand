//! Install watches before reading each directory. Missing roots are tracked
//! via the closest existing parent, filtered to the next path component.
use crate::config::{self, AppEntry};
use smithay::reexports::rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags},
    io::Errno,
};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    io,
    mem::MaybeUninit,
    os::{
        fd::OwnedFd,
        unix::{ffi::OsStrExt, net::UnixStream},
    },
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Watch {
    fd: Option<OwnedFd>,
    folders: HashSet<i32>,
    missing: HashMap<i32, Vec<OsString>>,
    retry: bool,
}

impl Watch {
    pub fn scan(dirs: &[PathBuf]) -> (Self, Vec<AppEntry>) {
        let mut watch = Self::default();
        match inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK) {
            Ok(fd) => watch.fd = Some(fd),
            Err(error) => watch.retry(error),
        }
        let apps = config::scan_with_watch(dirs, |dir| watch.add(dir));
        (watch, apps)
    }

    fn retry(&mut self, error: Errno) {
        if !self.retry {
            tracing::warn!(%error, "incomplete application watches, retrying in 30s");
        }
        self.retry = true;
    }

    fn add(&mut self, dir: &Path) {
        let Some(fd) = &self.fd else { return };
        let mask = WatchFlags::ONLYDIR
            | WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::DELETE
            | WatchFlags::MOVE
            | WatchFlags::MOVE_SELF
            | WatchFlags::DELETE_SELF
            | WatchFlags::ATTRIB;
        let mut child = dir;
        for path in dir.ancestors() {
            match inotify::add_watch(fd, path, mask) {
                Ok(wd) => {
                    if path == dir {
                        self.folders.insert(wd);
                    } else if let Some(name) = child.file_name() {
                        self.missing.entry(wd).or_default().push(name.to_owned());
                        // A racing mkdir may have preceded the ancestor watch.
                        self.retry |= child.is_dir();
                    }
                    return;
                }
                Err(Errno::NOENT | Errno::NOTDIR) => child = path,
                Err(error) => return self.retry(error),
            }
        }
        self.retry(Errno::NOENT);
    }

    fn relevant(&self, event: &inotify::Event<'_>) -> bool {
        // Queue overflow, unmount and a watched directory moving or vanishing
        // have no basename. All require rebuilding the entire watch set.
        let Some(name) = event.file_name() else {
            return true;
        };
        let name = name.to_bytes();
        (self.folders.contains(&event.wd())
            && (event.events().contains(ReadFlags::ISDIR)
                || [".desktop", ".png", ".svg", ".xpm"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix.as_bytes()))))
            || self
                .missing
                .get(&event.wd())
                .is_some_and(|children| children.iter().any(|child| child.as_bytes() == name))
    }

    pub fn changed(&self, stop: &UnixStream) -> io::Result<bool> {
        let mut sources = vec![PollFd::new(stop, PollFlags::IN)];
        if let Some(fd) = &self.fd {
            sources.push(PollFd::new(fd, PollFlags::IN));
        }
        let timeout = self.retry.then_some(Timespec {
            tv_sec: 30,
            tv_nsec: 0,
        });
        let mut buf = [MaybeUninit::uninit(); 4096];
        loop {
            match poll(&mut sources, timeout.as_ref()) {
                Err(Errno::INTR) => continue,
                Err(e) => return Err(e.into()),
                Ok(0) => return Ok(true),
                Ok(_) if !sources[0].revents().is_empty() => return Ok(false),
                Ok(_) => {}
            }
            if let Some(fd) = &self.fd {
                let mut events = inotify::Reader::new(fd, &mut buf);
                loop {
                    match events.next() {
                        Ok(event) if self.relevant(&event) => return Ok(true),
                        Ok(_) => {}
                        Err(Errno::AGAIN | Errno::INTR) => break,
                        Err(e) => return Err(e.into()),
                    }
                    if events.is_buffer_empty() {
                        break;
                    }
                }
            }
        }
    }
}
