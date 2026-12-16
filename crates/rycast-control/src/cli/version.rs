//! `rycast version`: this build's version, and the running app's when it's another build.

use crate::proto::{Command, ErrorCode, Reply};

/// `rycast version`: this binary's version, and the running app's when it's another build (a
/// Homebrew upgrade replaces the app on disk, not the one running). Never fails: with no app
/// running it's just this build.
pub fn report(version: &str, data_dir: &std::path::Path, json: bool) -> String {
    let running = match crate::transport::send(&crate::transport::socket_path(data_dir), Command::Status) {
        Reply::Status(st) => Running::Build(st.version),
        // It speaks another protocol: some other build, which one we can't read.
        Reply::Error { code: ErrorCode::Outdated, .. } => Running::Unreadable,
        _ => Running::Nothing,
    };
    if json {
        let running = match &running {
            Running::Build(v) => serde_json::Value::String(v.clone()),
            Running::Unreadable => serde_json::Value::String("unknown".into()),
            Running::Nothing => serde_json::Value::Null,
        };
        return serde_json::json!({ "version": version, "running": running }).to_string();
    }
    let restart = format!("quit and reopen Rycast to run {version}");
    match running {
        Running::Build(r) if r != version => format!("Rycast {version}\nrunning: Rycast {r} ({restart})"),
        Running::Unreadable => format!("Rycast {version}\nrunning: another Rycast build ({restart})"),
        _ => format!("Rycast {version}"),
    }
}

/// What `rycast version` found running.
enum Running {
    Build(String),
    Unreadable,
    Nothing,
}
