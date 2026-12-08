//! The OS's own file index: Spotlight (`mdfind`) on macOS, `plocate` / `locate` on Linux. Rycast
//! keeps no file index of its own.

use std::path::PathBuf;

use crate::process;
use crate::{OsError, OsResult};

/// Files whose name contains `query`, at most `limit`, as the OS index returns them.
pub fn search(query: &str, limit: usize) -> OsResult<Vec<PathBuf>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let out = if cfg!(target_os = "macos") {
        process::run_ok("mdfind", &["-name", query])?
    } else {
        let n = limit.to_string();
        match process::run_ok("plocate", &["-i", "-l", &n, query]) {
            Err(OsError::Unsupported(_)) => process::run_ok("locate", &["-i", "-l", &n, query])
                .map_err(|_| OsError::Unsupported("file search needs `plocate` or `locate`".into()))?,
            other => other?,
        }
    };
    Ok(out.text().lines().filter(|l| !l.is_empty()).take(limit).map(PathBuf::from).collect())
}
