//! Rycast's on-disk state: small documents (JSON) and blobs in one folder, not a database.
//!
//! - [`Store::read`] loads a document once, at startup or when a feature first needs it. A
//!   missing or unreadable document reads as its `Default`, so a corrupt file never stops the
//!   launcher (the bad copy is kept beside it as `<name>.bad`).
//! - [`Store::write`] serializes on the caller's thread (cheap, small documents) and hands the
//!   bytes to one writer thread, which coalesces repeated writes of the same document and
//!   replaces each file atomically (write a temporary file, then rename). The UI thread never
//!   touches the disk to save.
//!
//! Headless: no Rune, no clock. `rycast-catalog`, the plugin host and the shell share one
//! [`Store`] (cheap to clone) and carve out folders with [`Store::scope`].

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

enum Job {
    Write(PathBuf, Vec<u8>),
    Remove(PathBuf),
    /// Answers once every job queued before it is on disk.
    Flush(Sender<()>),
}

/// A folder of documents and blobs. Clones share one writer thread.
#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    writer: Arc<Mutex<Option<Sender<Job>>>>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("dir", &self.dir).finish()
    }
}

impl Store {
    /// A store rooted at `dir`. Nothing touches the disk until the first read or write.
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), writer: Arc::default() }
    }

    /// A store for a subfolder, sharing this one's writer (a plugin's own data, say).
    pub fn scope(&self, sub: &str) -> Self {
        Self { dir: self.dir.join(sub), writer: self.writer.clone() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// Reads document `name`, or its default when it is missing or doesn't parse. Blocking:
    /// call it at startup or off the UI thread.
    pub fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let path = self.path(name);
        let Ok(bytes) = std::fs::read(&path) else { return T::default() };
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("rycast-store: {} is unreadable ({e}); starting from empty", path.display());
                std::fs::rename(&path, path.with_extension("json.bad")).ok();
                T::default()
            }
        }
    }

    /// Saves document `name`. Returns at once; the writer thread puts it on disk.
    pub fn write<T: Serialize + ?Sized>(&self, name: &str, value: &T) {
        match serde_json::to_vec_pretty(value) {
            Ok(bytes) => self.send(Job::Write(self.path(name), bytes)),
            Err(e) => eprintln!("rycast-store: can't serialize {name}: {e}"),
        }
    }

    /// Deletes document `name` (off the UI thread).
    pub fn remove(&self, name: &str) {
        self.send(Job::Remove(self.path(name)));
    }

    /// Reads a blob (an icon, a clipboard image). Blocking.
    pub fn read_blob(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(name)).ok()
    }

    /// Saves a blob. Returns at once.
    pub fn write_blob(&self, name: &str, bytes: Vec<u8>) {
        self.send(Job::Write(self.dir.join(name), bytes));
    }

    /// Waits until every write queued so far is on disk (before quitting).
    pub fn flush(&self) {
        let (tx, rx) = channel();
        self.send(Job::Flush(tx));
        rx.recv().ok();
    }

    fn send(&self, job: Job) {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = writer.get_or_insert_with(|| {
            let (tx, rx) = channel();
            let spawned = std::thread::Builder::new().name("rycast-store".into()).spawn(move || drain(rx));
            if let Err(e) = spawned {
                eprintln!("rycast-store: can't start the writer thread: {e}");
            }
            tx
        });
        if let Err(std::sync::mpsc::SendError(job)) = tx.send(job) {
            // The writer died; write inline rather than lose the user's data.
            *writer = None;
            run(job);
        }
    }
}

/// The writer thread: waits for a job, then takes everything queued behind it so a burst of
/// writes to one document lands once.
fn drain(rx: Receiver<Job>) {
    while let Ok(first) = rx.recv() {
        let mut pending: BTreeMap<PathBuf, Option<Vec<u8>>> = BTreeMap::new();
        let mut flushes = Vec::new();
        for job in std::iter::once(first).chain(rx.try_iter()) {
            match job {
                Job::Write(path, bytes) => {
                    pending.insert(path, Some(bytes));
                }
                Job::Remove(path) => {
                    pending.insert(path, None);
                }
                Job::Flush(done) => flushes.push(done),
            }
        }
        for (path, bytes) in pending {
            run(match bytes {
                Some(bytes) => Job::Write(path, bytes),
                None => Job::Remove(path),
            });
        }
        for done in flushes {
            done.send(()).ok();
        }
    }
}

fn run(job: Job) {
    match job {
        Job::Write(path, bytes) => {
            if let Err(e) = write_atomic(&path, &bytes) {
                eprintln!("rycast-store: can't write {}: {e}", path.display());
            }
        }
        Job::Remove(path) => {
            std::fs::remove_file(&path).ok();
        }
        Job::Flush(done) => {
            done.send(()).ok();
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}
