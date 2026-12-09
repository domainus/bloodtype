//! The local transport: a Unix socket in Rycast's data folder, owner-only (0600 in a 0700
//! folder), one JSON line each way. After Spaceman's `control.sock` (`src/control.rs`): a lock
//! file beside it makes the app single-instance, requests are size- and time-bounded, and a
//! handful of clients at most are served at once, so a stuck one never blocks `rycast status`.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use crate::proto::{CONTROL_VERSION, Command, ErrorCode, Reply, Request};

const MAX_REQUEST_BYTES: u64 = 64 * 1024;
const REQUEST_READ_TIMEOUT: Duration = Duration::from_millis(500);
/// How long the app may take to answer most commands (it answers on its next frame-clock tick);
/// [`Command::timeout`] gives a headless question longer.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
/// How much longer than the app's own wait the client waits.
const CLIENT_GRACE: Duration = Duration::from_secs(1);
const MAX_CLIENTS: usize = 4;

/// The socket's path inside the data folder.
pub fn socket_path(data: &Path) -> PathBuf {
    data.join("control.sock")
}

/// Hands a reply back to whoever sent the command: the socket's connection, Quick AI's tool
/// call, or a plugin's `Rycast.Run` promise. Dropping it unanswered reads as a failure there.
pub struct Responder(Box<dyn FnOnce(Reply) + Send>);

impl Responder {
    /// A responder that hands the reply to `f` (on the UI thread, or later from wherever the
    /// answer lands).
    pub fn new(f: impl FnOnce(Reply) + Send + 'static) -> Self {
        Self(Box::new(f))
    }

    fn channel_of(tx: Sender<Reply>) -> Self {
        // The client may have timed out and gone.
        Self::new(move |reply| drop(tx.send(reply)))
    }

    /// A responder whose reply arrives on the returned receiver (Quick AI's tool calls run
    /// through the same answer as the socket's).
    pub fn channel() -> (Self, std::sync::mpsc::Receiver<Reply>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Self::channel_of(tx), rx)
    }

    pub fn respond(self, reply: Reply) {
        (self.0)(reply);
    }
}

/// What the app passes the server: run on whichever thread serves the connection, so it must
/// only queue the command (the app answers on its UI thread).
pub type Submit = Arc<dyn Fn(Command, Responder) + Send + Sync>;

/// A bound, locked socket, not yet serving.
pub struct Listener {
    listener: UnixListener,
    path: PathBuf,
    _lock: File,
}

impl Listener {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Removes the socket when the app exits.
pub struct Serving {
    path: PathBuf,
    _lock: File,
}

impl Drop for Serving {
    fn drop(&mut self) {
        fs::remove_file(&self.path).ok();
    }
}

/// The outcome of [`bind`].
pub enum Bind {
    Bound(Listener),
    /// Another Rycast holds the lock: talk to it instead.
    Running,
    Failed(String),
}

/// Takes the lock and binds the socket. Cheap (a few syscalls): runs before the first frame.
pub fn bind(path: PathBuf) -> Bind {
    match try_bind(path) {
        Ok(Some(l)) => Bind::Bound(l),
        Ok(None) => Bind::Running,
        Err(e) => Bind::Failed(e),
    }
}

fn try_bind(path: PathBuf) -> Result<Option<Listener>, String> {
    let dir = path.parent().ok_or("control socket path has no folder")?;
    fs::create_dir_all(dir).map_err(|e| format!("can't create {}: {e}", dir.display()))?;
    let lock_path = path.with_extension("lock");
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .open(&lock_path)
        .map_err(|e| format!("can't open {}: {e}", lock_path.display()))?;
    if lock.try_lock().is_err() {
        return Ok(None);
    }
    // We hold the lock, so whatever socket is left is a crashed run's.
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("can't remove the old control socket: {e}")),
    }
    let listener = UnixListener::bind(&path).map_err(|e| format!("can't bind {}: {e}", path.display()))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| format!("can't secure the control socket: {e}"))?;
    Ok(Some(Listener { listener, path, _lock: lock }))
}

/// Serves connections on a background thread, handing each command to `submit`.
pub fn serve(l: Listener, submit: Submit) -> Result<Serving, String> {
    let Listener { listener, path, _lock } = l;
    std::thread::Builder::new()
        .name("rycast-control".into())
        .spawn(move || accept(listener, submit))
        .map_err(|e| format!("can't start the control server: {e}"))?;
    Ok(Serving { path, _lock })
}

fn accept(listener: UnixListener, submit: Submit) {
    let active = Arc::new(AtomicUsize::new(0));
    for conn in listener.incoming() {
        let Ok(mut stream) = conn else { continue };
        if active.fetch_add(1, Ordering::AcqRel) >= MAX_CLIENTS {
            active.fetch_sub(1, Ordering::AcqRel);
            stream.set_write_timeout(Some(REQUEST_READ_TIMEOUT)).ok();
            write_reply(&mut stream, &Reply::error(ErrorCode::Busy, "Rycast is busy; retry shortly"));
            continue;
        }
        let (submit, count) = (submit.clone(), active.clone());
        let spawned = std::thread::Builder::new().name("rycast-control-client".into()).spawn(move || {
            handle(stream, &submit);
            count.fetch_sub(1, Ordering::AcqRel);
        });
        if spawned.is_err() {
            active.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

fn handle(mut stream: UnixStream, submit: &Submit) {
    stream.set_read_timeout(Some(REQUEST_READ_TIMEOUT)).ok();
    stream.set_write_timeout(Some(REQUEST_READ_TIMEOUT)).ok();
    let reply = match read_request(&stream) {
        Err(e) => Reply::error(ErrorCode::Invalid, e),
        Ok(req) if req.version != CONTROL_VERSION => Reply::error(
            ErrorCode::Outdated,
            format!("this Rycast speaks control protocol {CONTROL_VERSION}, the command sent {}", req.version),
        ),
        Ok(req) => {
            let (tx, rx) = channel();
            let timeout = req.command.timeout();
            submit(req.command, Responder::channel_of(tx));
            rx.recv_timeout(timeout)
                .unwrap_or_else(|_| Reply::error(ErrorCode::Timeout, "Rycast didn't answer in time"))
        }
    };
    write_reply(&mut stream, &reply);
}

fn read_request(stream: &UnixStream) -> Result<Request, String> {
    let mut line = Vec::new();
    BufReader::new(stream).take(MAX_REQUEST_BYTES + 1).read_until(b'\n', &mut line).map_err(|e| format!("can't read the command: {e}"))?;
    if line.len() as u64 > MAX_REQUEST_BYTES {
        return Err("the command is too large".into());
    }
    serde_json::from_slice(&line).map_err(|e| format!("not a control request: {e}"))
}

fn write_reply(stream: &mut UnixStream, reply: &Reply) {
    let mut line = serde_json::to_vec(reply).unwrap_or_default();
    line.push(b'\n');
    stream.write_all(&line).ok();
}

/// Sends one command to the running app and waits for its reply. Never starts Rycast.
pub fn send(socket: &Path, command: Command) -> Reply {
    let mut stream = match UnixStream::connect(socket) {
        Ok(s) => s,
        Err(_) => return Reply::error(ErrorCode::NotRunning, "Rycast isn't running"),
    };
    let timeout = command.timeout() + CLIENT_GRACE;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();
    let mut line = match serde_json::to_vec(&Request::new(command)) {
        Ok(l) => l,
        Err(e) => return Reply::error(ErrorCode::Failed, e.to_string()),
    };
    line.push(b'\n');
    if let Err(e) = stream.write_all(&line) {
        return Reply::error(ErrorCode::Failed, format!("can't send the command: {e}"));
    }
    stream.shutdown(std::net::Shutdown::Write).ok();
    let mut answer = String::new();
    if let Err(e) = stream.read_to_string(&mut answer) {
        return Reply::error(ErrorCode::Timeout, format!("no answer from Rycast: {e}"));
    }
    serde_json::from_str(answer.trim_end()).unwrap_or_else(|e| Reply::error(ErrorCode::Outdated, format!("can't read Rycast's answer: {e}")))
}
