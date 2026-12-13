//! Rycast's on-disk state: small documents (JSON) and blobs in one folder, not a database.
//!
//! - A document is named by a [`Doc`], which ties its name to its type, so a document is
//!   never read as the wrong type and a misspelt name can't quietly read as empty.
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
use std::marker::PhantomData;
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

/// One JSON document: its file name (without `.json`) and the type it holds. Declare each
/// document once, as a constant beside its type.
pub struct Doc<T> {
    name: &'static str,
    kind: PhantomData<fn() -> T>,
}

impl<T> Doc<T> {
    pub const fn new(name: &'static str) -> Self {
        Self { name, kind: PhantomData }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }
}

/// Where a store's writes go.
#[derive(Clone)]
enum Writes {
    /// To disk, through one writer thread (started on the first write) that clones share.
    Kept(Arc<Mutex<Option<Sender<Job>>>>),
    /// Nowhere: a run that only looks at the user's state (a headless preview the live app
    /// started) reads it and must never change it.
    Dropped,
}

/// A folder of documents and blobs. Clones share one writer thread.
#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    writes: Writes,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("dir", &self.dir).finish()
    }
}

impl Store {
    /// A store rooted at `dir`. Nothing touches the disk until the first read or write.
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), writes: Writes::Kept(Arc::default()) }
    }

    /// A store rooted at `dir` that reads as [`Store::open`] does and drops every write.
    pub fn read_only(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), writes: Writes::Dropped }
    }

    /// A store for a subfolder, sharing this one's writer (a plugin's own data, say).
    pub fn scope(&self, sub: &str) -> Self {
        Self { dir: self.dir.join(sub), writes: self.writes.clone() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// Reads `doc`, or its default when it is missing or doesn't parse. Blocking: call it at
    /// startup or off the UI thread.
    pub fn read<T: DeserializeOwned + Default>(&self, doc: &Doc<T>) -> T {
        let path = self.path(doc.name);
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

    /// Saves `doc`. Returns at once; the writer thread puts it on disk.
    pub fn write<T: Serialize>(&self, doc: &Doc<T>, value: &T) {
        match serde_json::to_vec_pretty(value) {
            Ok(bytes) => self.send(Job::Write(self.path(doc.name), bytes)),
            Err(e) => eprintln!("rycast-store: can't serialize {}: {e}", doc.name),
        }
    }

    /// Deletes `doc` (off the UI thread).
    pub fn remove<T>(&self, doc: &Doc<T>) {
        self.send(Job::Remove(self.path(doc.name)));
    }

    /// Reads a blob (an icon, a clipboard image). Blocking.
    pub fn read_blob(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(name)).ok()
    }

    /// Saves a blob. Returns at once.
    pub fn write_blob(&self, name: &str, bytes: Vec<u8>) {
        self.send(Job::Write(self.dir.join(name), bytes));
    }

    /// Deletes a blob. Returns at once.
    pub fn remove_blob(&self, name: &str) {
        self.send(Job::Remove(self.dir.join(name)));
    }

    /// Waits until every write queued so far is on disk (before quitting).
    pub fn flush(&self) {
        let (tx, rx) = channel();
        self.send(Job::Flush(tx));
        rx.recv().ok();
    }

    fn send(&self, job: Job) {
        let writer = match &self.writes {
            Writes::Kept(writer) => writer,
            Writes::Dropped => {
                if let Job::Flush(done) = job {
                    done.send(()).ok();
                }
                return;
            }
        };
        let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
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

/// What a burst of jobs leaves one file as.
enum Change {
    Write(Vec<u8>),
    Remove,
}

/// The writer thread: waits for a job, then takes everything queued behind it so a burst of
/// writes to one document lands once.
fn drain(rx: Receiver<Job>) {
    while let Ok(first) = rx.recv() {
        // The last write or removal of each file wins.
        let mut pending: BTreeMap<PathBuf, Change> = BTreeMap::new();
        let mut flushes = Vec::new();
        for job in std::iter::once(first).chain(rx.try_iter()) {
            match job {
                Job::Write(path, bytes) => {
                    pending.insert(path, Change::Write(bytes));
                }
                Job::Remove(path) => {
                    pending.insert(path, Change::Remove);
                }
                Job::Flush(done) => flushes.push(done),
            }
        }
        for (path, change) in pending {
            run(match change {
                Change::Write(bytes) => Job::Write(path, bytes),
                Change::Remove => Job::Remove(path),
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
