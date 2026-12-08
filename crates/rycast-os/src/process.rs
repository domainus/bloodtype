//! Running a program: the `Process` service, and the tools other engines shell out to
//! (`mdfind`, `plocate`, `osascript`, `curl`).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{OsError, OsResult};

/// A finished program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl Output {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// The output, or an error carrying stderr when the program failed.
    pub fn ok(self) -> OsResult<Self> {
        if self.status == 0 { Ok(self) } else { Err(OsError::Failed(format!("exit {}: {}", self.status, self.stderr.trim()))) }
    }
}

/// The longest a program may run before it is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Runs `program` with `args`, feeding it `stdin`, and waits up to `timeout`.
pub fn run(program: &str, args: &[String], stdin: Option<&[u8]>, timeout: Duration) -> OsResult<Output> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => OsError::Unsupported(format!("`{program}` is not installed")),
            _ => OsError::Failed(format!("{program}: {e}")),
        })?;
    if let (Some(bytes), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let bytes = bytes.to_vec();
        std::thread::spawn(move || pipe.write_all(&bytes));
    }
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(o) = out.as_mut() {
            o.read_to_end(&mut buf).ok();
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(e) = err.as_mut() {
            e.read_to_string(&mut buf).ok();
        }
        buf
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > timeout {
            child.kill().ok();
            child.wait().ok();
            return Err(OsError::Failed(format!("{program} took longer than {}s and was stopped", timeout.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(Output {
        status: status.code().unwrap_or(-1),
        stdout: reader.join().unwrap_or_default(),
        stderr: err_reader.join().unwrap_or_default(),
    })
}

/// Convenience: run with string args and no input, default timeout, failing on a non-zero exit.
pub fn run_ok(program: &str, args: &[&str]) -> OsResult<Output> {
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    run(program, &args, None, DEFAULT_TIMEOUT)?.ok()
}

/// Starts `program` and lets it run on its own (an app being launched). The child is reaped on
/// a thread so it never lingers as a zombie.
pub fn spawn_detached(program: &str, args: &[String]) -> OsResult<()> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| OsError::Failed(format!("{program}: {e}")))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Opens a URL or file in its default app (`open` on macOS, `xdg-open` on Linux).
pub fn open(target: &str) -> OsResult<()> {
    let program = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    spawn_detached(program, &[target.to_owned()])
}
