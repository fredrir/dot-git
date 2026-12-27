use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::Config;

const DEBOUNCE: Duration = Duration::from_millis(120);

#[derive(Clone, Debug, PartialEq, Eq)]
struct EntryStamp {
    length: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
    link: Option<PathBuf>,
    #[cfg(unix)]
    unix: (u64, u64, i64, i64, i64, i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    link: Option<EntryStamp>,
    target: Option<EntryStamp>,
}

impl FileStamp {
    fn capture(path: &Path) -> Option<Self> {
        let link = capture_entry(path, false);
        let target = capture_entry(path, true);
        (link.is_some() || target.is_some()).then_some(Self { link, target })
    }
}

fn capture_entry(path: &Path, follow: bool) -> Option<EntryStamp> {
    let metadata = match if follow {
        std::fs::metadata(path)
    } else {
        std::fs::symlink_metadata(path)
    } {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(_) => return None,
    };
    let link = (!follow && metadata.is_symlink())
        .then(|| std::fs::read_link(path).ok())
        .flatten();
    #[cfg(unix)]
    let unix = {
        use std::os::unix::fs::MetadataExt;
        (
            metadata.dev(),
            metadata.ino(),
            metadata.mtime(),
            metadata.mtime_nsec(),
            metadata.ctime(),
            metadata.ctime_nsec(),
        )
    };
    Some(EntryStamp {
        length: metadata.len(),
        modified: metadata.modified().ok(),
        created: metadata.created().ok(),
        link,
        #[cfg(unix)]
        unix,
    })
}

pub enum WatchEvent {
    None,
    Reloaded(Config),
    ResetToDefault(Config),
    Error(Config, String),
}

pub struct Watcher {
    path: Option<PathBuf>,
    observed: Option<FileStamp>,
    pending_since: Option<Instant>,
    had_error: bool,
}

impl Watcher {
    pub fn new(path: Option<PathBuf>) -> (Self, Config, Option<String>) {
        let observed = path.as_deref().and_then(FileStamp::capture);
        let (config, error) = match path.as_deref() {
            Some(path) => Config::load_path(path),
            None => (Config::default(), None),
        };
        let watcher = Self {
            path,
            observed,
            pending_since: None,
            had_error: error.is_some(),
        };
        (watcher, config, error)
    }

    pub fn pending_wait(&self) -> Option<Duration> {
        let since = self.pending_since?;
        Some(DEBOUNCE.saturating_sub(since.elapsed()))
    }

    pub fn poll(&mut self) -> WatchEvent {
        let Some(path) = self.path.as_deref() else {
            return WatchEvent::None;
        };
        let current = FileStamp::capture(path);
        if current != self.observed {
            self.observed = current;
            self.pending_since = Some(Instant::now());
            return WatchEvent::None;
        }
        let Some(since) = self.pending_since else {
            return WatchEvent::None;
        };
        if since.elapsed() < DEBOUNCE {
            return WatchEvent::None;
        }
        self.pending_since = None;
        self.load_current()
    }

    pub fn reload_now(&mut self) -> WatchEvent {
        let Some(path) = self.path.as_deref() else {
            return WatchEvent::None;
        };
        let current = FileStamp::capture(path);
        let changed = current != self.observed || self.pending_since.is_some();
        self.observed = current;
        self.pending_since = None;
        if !changed && !self.had_error {
            return WatchEvent::None;
        }
        self.load_current()
    }

    fn load_current(&mut self) -> WatchEvent {
        let Some(path) = self.path.as_deref() else {
            return WatchEvent::None;
        };
        if self.observed.is_none() {
            self.had_error = false;
            return WatchEvent::ResetToDefault(Config::default());
        }
        let (config, error) = Config::load_path(path);
        match error {
            Some(message) => {
                self.had_error = true;
                WatchEvent::Error(config, message)
            }
            None => {
                self.had_error = false;
                WatchEvent::Reloaded(config)
            }
        }
    }
}
