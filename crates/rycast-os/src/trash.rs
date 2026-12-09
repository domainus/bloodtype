//! Moving files and folders to the Trash (the `Trash` action and `Files.Trash`), where the user
//! can put them back. macOS asks `NSFileManager` (Finder's own Put Back works); Linux follows the
//! freedesktop.org Trash spec for the home trash, and hands anything on another disk to `gio`.

use std::path::Path;

use crate::{Env, OsError, OsResult};

/// Moves `path` to the Trash.
pub fn trash(path: &Path, env: &Env) -> OsResult<()> {
    if std::fs::symlink_metadata(path).is_err() {
        return Err(OsError::Failed(format!("nothing exists at {}", path.display())));
    }
    platform(path, env)
}

#[cfg(target_os = "macos")]
fn platform(path: &Path, _: &Env) -> OsResult<()> {
    crate::macos::trash(path)
}

#[cfg(not(target_os = "macos"))]
fn platform(path: &Path, env: &Env) -> OsResult<()> {
    match env.data_dirs.first().map(|d| d.join("Trash")) {
        Some(home_trash) => match spec(path, &home_trash) {
            Ok(()) => Ok(()),
            // Another disk can't rename into the home trash: `gio` finds that disk's own.
            Err(_) => crate::process::run_ok("gio", &["trash", &path.to_string_lossy()]).map(drop),
        },
        None => crate::process::run_ok("gio", &["trash", &path.to_string_lossy()]).map(drop),
    }
}

/// The freedesktop.org Trash spec, home trash only: claim `info/<name>.trashinfo` (created
/// exclusively, so two moves never take one name), then rename the file into `files/<name>`.
#[cfg(not(target_os = "macos"))]
fn spec(path: &Path, trash: &Path) -> OsResult<()> {
    use std::io::Write;
    let absolute = std::path::absolute(path)?;
    let (files, info) = (trash.join("files"), trash.join("info"));
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let base = absolute.file_name().map_or_else(|| "item".to_owned(), |n| n.to_string_lossy().into_owned());
    for n in 1..1000 {
        let name = if n == 1 { base.clone() } else { format!("{base}.{n}") };
        let info_path = info.join(format!("{name}.trashinfo"));
        let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&info_path) else { continue };
        if files.join(&name).exists() {
            drop(f);
            std::fs::remove_file(&info_path).ok();
            continue;
        }
        write!(f, "[Trash Info]\nPath={}\nDeletionDate={}\n", encode(&absolute.to_string_lossy()), deletion_date())?;
        drop(f);
        return std::fs::rename(&absolute, files.join(&name)).map_err(|e| {
            std::fs::remove_file(&info_path).ok();
            OsError::from(e)
        });
    }
    Err(OsError::Failed(format!("no free name in the Trash for {base}")))
}

/// A path as the spec writes it: percent-encoded, `/` kept.
#[cfg(not(target_os = "macos"))]
fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// Now as `YYYY-MM-DDThh:mm:ss`. The spec asks for local time; this crate has no time zones, so
/// it is UTC (file managers only sort and show it).
#[cfg(not(target_os = "macos"))]
fn deletion_date() -> String {
    let secs = (rycast_platform::wall_ms() / 1000) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}
