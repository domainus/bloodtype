//! The camera: a live feed of frames for Open Camera's preview, and stills taken from it.
//!
//! The behaviour follows Tinycast's camera (`Tinycast/Features/Camera/Service/CameraSession.swift`):
//! ask for access from the gesture that needs it, start on the camera last used (or the system's
//! default), cycle through every camera the machine offers, and stop the moment the preview
//! closes so the camera light goes out with it. Unlike Tinycast, frames come back as bytes
//! rather than into a platform preview layer, so the launcher draws them like any other surface
//! and Linux can feed the same view later.
//!
//! Frames are NV12 (a full-range luma plane, then interleaved CbCr at half size): what cameras
//! hand out natively, and 1.5 bytes a pixel, so a 1080p feed is about 90 MB/s of copying.

use crate::image::Rgba;
use crate::{OsError, OsResult};

/// A camera the machine offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// Stable across launches and replugs (AVFoundation's `uniqueID`).
    pub id: String,
    pub name: String,
}

/// How a frame's YCbCr turns into RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matrix {
    /// Standard definition.
    Bt601,
    /// HD: every camera feed 720p and up.
    Bt709,
}

/// One frame of the feed: full-range NV12, rows tightly packed.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub matrix: Matrix,
    /// `width * height` bytes.
    pub luma: Vec<u8>,
    /// `width * height / 2` bytes: Cb, Cr pairs at half resolution both ways.
    pub chroma: Vec<u8>,
}

/// Which way a still faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// As the camera sees it.
    AsShot,
    /// Flipped left to right, as a mirror (and the preview, by default) shows you.
    Mirrored,
}

impl Frame {
    /// The frame as straight-alpha RGBA, flipped when `facing` says so.
    pub fn still(&self, facing: Facing) -> Rgba {
        let (w, h) = (self.width as usize, self.height as usize);
        // Full-range coefficients (ITU-R BT.601 / BT.709).
        let (rv, gu, gv, bu) = match self.matrix {
            Matrix::Bt601 => (1.402, 0.344_136, 0.714_136, 1.772),
            Matrix::Bt709 => (1.5748, 0.187_324, 0.468_124, 1.8556),
        };
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let luma = f32::from(self.luma[y * w + x]);
                let c = (y / 2) * w + (x / 2) * 2;
                let u = f32::from(self.chroma[c]) - 128.0;
                let v = f32::from(self.chroma[c + 1]) - 128.0;
                let out_x = match facing {
                    Facing::AsShot => x,
                    Facing::Mirrored => w - 1 - x,
                };
                let o = (y * w + out_x) * 4;
                pixels[o] = (luma + rv * v).clamp(0.0, 255.0) as u8;
                pixels[o + 1] = (luma - gu * u - gv * v).clamp(0.0, 255.0) as u8;
                pixels[o + 2] = (luma + bu * u).clamp(0.0, 255.0) as u8;
                pixels[o + 3] = 255;
            }
        }
        Rgba { width: self.width, height: self.height, pixels }
    }

    /// Whether the planes match the size (a backend's frame always does).
    pub fn is_whole(&self) -> bool {
        let n = self.width as usize * self.height as usize;
        self.width > 0 && self.height > 0 && self.width.is_multiple_of(2) && self.height.is_multiple_of(2) && self.luma.len() == n && self.chroma.len() == n / 2
    }
}

/// Where each frame goes. Runs on the camera's own thread, about 30 times a second: hand the
/// frame on and return.
pub type Sink = Box<dyn FnMut(Frame) + Send>;

/// A running feed. Dropping it stops the camera (and its light); that can block for a moment,
/// so drop it off the UI thread.
pub struct Session {
    pub device: Device,
    /// The backend's handle; dropping it stops the capture.
    pub running: Box<dyn Send>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("device", &self.device).finish_non_exhaustive()
    }
}

/// A platform's cameras.
pub trait Camera: Send + Sync {
    /// Every camera, in the order [`next`] cycles them.
    fn devices(&self) -> Vec<Device>;
    /// Starts `device` (or the system's default), sending every frame to `sink`, and returns
    /// once frames are flowing (Tinycast waits too: the first frame shown is video, not black).
    /// The first time, it asks the user for access and waits for the answer;
    /// [`OsError::Denied`] means they said no.
    fn start(&self, device: Option<&Device>, sink: Sink) -> OsResult<Session>;
}

/// The camera after `current` in `devices`, wrapping; the first when `current` is gone
/// (unplugged) or none. Tinycast's `switchToNextDevice` cycles the same way.
pub fn next(devices: &[Device], current: Option<&Device>) -> Option<Device> {
    let at = current.and_then(|c| devices.iter().position(|d| d.id == c.id));
    match at {
        Some(i) => devices.get((i + 1) % devices.len()).cloned(),
        None => devices.first().cloned(),
    }
}

/// A platform with no camera backend yet.
pub struct NoCamera(pub &'static str);

impl Camera for NoCamera {
    fn devices(&self) -> Vec<Device> {
        Vec::new()
    }

    fn start(&self, _: Option<&Device>, _: Sink) -> OsResult<Session> {
        Err(OsError::Unsupported(self.0.into()))
    }
}

/// A camera that films a moving test card: what headless looks at the app (`--scene camera`)
/// show on a machine with no camera, through the same start, frames, stills and switching as a
/// real one. Two cards, so Switch Camera has somewhere to go.
pub struct TestCard;

/// 30 frames a second, as a webcam sends them.
const CARD_FRAME: std::time::Duration = std::time::Duration::from_millis(33);

impl Camera for TestCard {
    fn devices(&self) -> Vec<Device> {
        ["Test Card", "Test Card (Wide Bars)"].iter().enumerate().map(|(i, name)| Device { id: format!("test-card-{i}"), name: (*name).to_owned() }).collect()
    }

    fn start(&self, device: Option<&Device>, mut sink: Sink) -> OsResult<Session> {
        let device = device.cloned().or_else(|| self.devices().into_iter().next()).ok_or_else(|| OsError::Failed("No camera found".into()))?;
        let bars = if device.id.ends_with('1') { 4 } else { 8 };
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new().name("rycast-test-card".into()).spawn(move || {
            let mut n = 0u32;
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                sink(card(1280, 720, bars, n));
                n = n.wrapping_add(1);
                std::thread::sleep(CARD_FRAME);
            }
        })?;
        Ok(Session { device, running: Box::new(StopOnDrop(stop)) })
    }
}

struct StopOnDrop(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Colour bars over a grey ramp, with a white column sweeping across (so motion and mirroring
/// show), in full-range NV12.
fn card(width: u32, height: u32, bars: u32, n: u32) -> Frame {
    // (Y, Cb, Cr) for white, yellow, cyan, green, magenta, red, blue, black (BT.709 full range).
    const COLOURS: [(u8, u8, u8); 8] = [(255, 128, 128), (237, 16, 139), (201, 154, 16), (182, 42, 27), (73, 214, 229), (54, 102, 240), (18, 240, 118), (0, 128, 128)];
    let (w, h) = (width as usize, height as usize);
    let sweep = (n as usize * 8) % w;
    let mut luma = vec![0u8; w * h];
    let mut chroma = vec![128u8; w * h / 2];
    for y in 0..h {
        for x in 0..w {
            let in_bars = y < h * 2 / 3;
            let colour = COLOURS[(x * bars as usize / w) * 8 / bars as usize];
            let mut l = if in_bars { colour.0 } else { (x * 255 / w) as u8 };
            if x.abs_diff(sweep) < 6 {
                l = 255;
            }
            luma[y * w + x] = l;
            if y % 2 == 0 && x % 2 == 0 && in_bars && x.abs_diff(sweep) >= 6 {
                let c = (y / 2) * w + x;
                chroma[c] = colour.1;
                chroma[c + 1] = colour.2;
            }
        }
    }
    Frame { width, height, matrix: Matrix::Bt709, luma, chroma }
}
