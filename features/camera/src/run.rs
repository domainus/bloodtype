//! Runs the camera's effects: starting and stopping feeds and keeping photos, off the UI thread.

use std::sync::atomic::Ordering;

use rune::native_surface::{ByteFrame, ColorInfo, Format, Matrix as SurfaceMatrix, Transfer};
use rycast_control::transport::Responder;
use rycast_os::OsError;
use rycast_os::camera::{Facing, Frame as CameraFrame, Matrix, Session};
use rycast_os::image::Rgba;

use crate::{CameraHost, Event, Effect, Keep, Kept, Phase, Pick, REMEMBERED, Remembered, Services, step};

/// Starts or stops the camera to match whether its preview is `showing`. The app calls it after
/// every launcher transition.
pub fn follow(h: &mut dyn CameraHost, showing: bool) {
    let on = !matches!(h.camera().phase, Phase::Off);
    match (showing, on) {
        (true, false) => dispatch(h, Event::Open),
        (false, true) => dispatch(h, Event::Close),
        _ => {}
    }
}

/// Flips the preview (and the photos after it) left to right.
pub fn toggle_mirror(h: &mut dyn CameraHost) -> String {
    let surface = &h.camera().surface;
    let mirrored = !surface.is_mirrored();
    surface.set_mirrored(mirrored);
    let message = if mirrored { "Mirrored" } else { "Not mirrored" };
    h.toast(message.into());
    message.into()
}

/// Feeds the machine and runs its effects.
pub fn dispatch(h: &mut dyn CameraHost, ev: Event) {
    for effect in step(h.camera_mut(), ev) {
        match effect {
            Effect::Start { attempt, pick, replacing } => start(h, attempt, pick, replacing),
            Effect::Stop(session) => {
                if rune::task::spawn("rycast-camera-stop", move || drop(session)).is_err() {
                    eprintln!("rycast: couldn't start a thread to stop the camera");
                }
            }
            Effect::Grab => h.camera().grab.store(true, Ordering::Release),
            Effect::Keep { image, keep, reply } => keep_photo(h, image, keep, reply),
            Effect::Clear => h.camera().surface.clear(),
            Effect::Toast(message) => h.toast(message),
            Effect::Reply(r, reply) => r.respond(reply),
            Effect::Remember(device) => h.services().store.write(&REMEMBERED, &Remembered { camera: Some(device.id) }),
        }
    }
}

/// Opens a camera off the UI thread. Its frames go from the camera's thread straight into the
/// preview surface; a wanted still goes through the inbox.
fn start(h: &dyn CameraHost, attempt: u64, pick: Pick, replacing: Option<Session>) {
    let Services { camera, store, post, .. } = h.services();
    let (surface, grab) = (h.camera().surface.clone(), h.camera().grab.clone());
    grab.store(false, Ordering::Release);
    let job = move || {
        drop(replacing);
        let devices = camera.devices();
        // A camera unplugged since is passed over for the default.
        let present = |id: &str| devices.iter().find(|d| d.id == id).cloned();
        let device = match pick {
            Pick::Last(Some(last)) => present(&last.id),
            Pick::Last(None) => store.read(&REMEMBERED).camera.and_then(|id| present(&id)),
            Pick::After(current) => rycast_os::camera::next(&devices, Some(&current)),
            Pick::This(device) => present(&device.id),
        };
        let sink_post = post.clone();
        let mut id = 0u64;
        let sink = Box::new(move |frame: CameraFrame| {
            if !frame.is_whole() {
                return;
            }
            if grab.swap(false, Ordering::AcqRel) {
                let facing = if surface.is_mirrored() { Facing::Mirrored } else { Facing::AsShot };
                sink_post(Event::Grabbed(frame.still(facing)));
            }
            id += 1;
            if let Err(e) = surface.push_bytes(byte_frame(frame), id) {
                eprintln!("rycast: camera frame dropped: {e}");
            }
        });
        let result = camera.start(device.as_ref(), sink).map(|session| (session, devices));
        post(Event::Started { attempt, result });
    };
    if rune::task::spawn("rycast-camera", job).is_err() {
        (h.services().post)(Event::Started { attempt, result: Err(OsError::Failed("couldn't start a thread for the camera".into())) });
    }
}

/// A camera frame as the surface takes it: full-range NV12.
fn byte_frame(f: CameraFrame) -> ByteFrame {
    let (matrix, transfer) = match f.matrix {
        Matrix::Bt601 => (SurfaceMatrix::Bt601, Transfer::Srgb),
        Matrix::Bt709 => (SurfaceMatrix::Bt709, Transfer::Bt709),
    };
    ByteFrame { width: f.width, height: f.height, format: Format::Nv12Full, color: ColorInfo { matrix, transfer, ..ColorInfo::default() }, planes: [f.luma, f.chroma] }
}

/// Saves the photo to Pictures or copies it, off the UI thread.
fn keep_photo(h: &mut dyn CameraHost, image: Rgba, keep: Keep, reply: Option<Responder>) {
    let Services { clipboard, pictures, post, .. } = h.services();
    let job = move || {
        let result = match keep {
            Keep::Copy => clipboard.write_image(&image).map(|()| Kept::Copied).map_err(|e| e.to_string()),
            Keep::Save => save(&image, pictures),
        };
        post(Event::Kept { result, reply });
    };
    // A reply left in the dropped job reads as a failure on the command line.
    if let Err(e) = rune::task::spawn("rycast-photo", job) {
        h.toast(format!("Couldn't keep the photo: {e}"));
    }
}

/// Writes a PNG named like a macOS screenshot ("Rycast Photo 2026-12-09 at 10.15.32.png").
fn save(image: &Rgba, pictures: Option<std::path::PathBuf>) -> Result<Kept, String> {
    let folder = pictures.ok_or("there's no Pictures folder")?;
    let t = rune::LocalTime::at(rycast_platform::wall_ms() as i64);
    let name = format!("Rycast Photo {:04}-{:02}-{:02} at {:02}.{:02}.{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second);
    let png = image.png().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // Two photos in the same second: "… (2).png", as macOS names screenshots.
    let path = (1..).map(|n| if n == 1 { folder.join(format!("{name}.png")) } else { folder.join(format!("{name} ({n}).png")) }).find(|p| !p.exists()).unwrap_or_else(|| folder.join(format!("{name}.png")));
    std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Kept::Saved(path))
}
