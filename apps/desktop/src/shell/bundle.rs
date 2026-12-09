//! Running from Rycast.app (`apps/desktop/scripts/build-app.sh`). The installer links the
//! bundle's binary onto PATH as `rycast`, so a command (`rycast status`) is a plain CLI call,
//! but a bare `rycast` from a shell would otherwise start the app as a child of the terminal,
//! where macOS charges Accessibility and Input Monitoring to the terminal, not to Rycast. That
//! launch is handed to the bundle instead: to the running Rycast if there is one, else to
//! LaunchServices (`open`), so the app always runs as itself.

/// The `.app` bundle holding `exe`, if it sits at `<bundle>.app/Contents/MacOS/<exe>`.
fn bundle_of(exe: &std::path::Path) -> Option<&std::path::Path> {
    let bundle = exe.parent()?.parent()?.parent()?;
    let macos = exe.parent()?.file_name()? == "MacOS" && exe.parent()?.parent()?.file_name()? == "Contents";
    (macos && bundle.extension()? == "app").then_some(bundle)
}

/// Whether this launch was handed off (the caller then exits). Only for a launch through a
/// link: started from the bundle itself (Finder, `open`, login), the path is already the real one.
pub fn hand_off() -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let Ok(real) = exe.canonicalize() else { return false };
    let Some(bundle) = bundle_of(&real) else { return false };
    if exe == real {
        return false;
    }
    let data = rycast_platform::Paths::resolve().data;
    let socket = rycast_control::transport::socket_path(&data);
    match rycast_control::transport::send(&socket, rycast_control::Command::Open { query: None }) {
        rycast_control::Reply::Error { code: rycast_control::ErrorCode::NotRunning, .. } => {}
        _ => return true,
    }
    match std::process::Command::new("/usr/bin/open").arg(bundle).status() {
        Ok(st) if st.success() => true,
        // Couldn't hand it over: run here rather than not at all.
        _ => false,
    }
}
