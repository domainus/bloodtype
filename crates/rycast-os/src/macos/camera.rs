//! The camera on AVFoundation: an `AVCaptureSession` with one video input and a video data
//! output whose delegate copies each frame's NV12 planes out and hands them to the sink.
//!
//! After Tinycast's `CameraSession.swift` (`Tinycast/Features/Camera/Service/`): access is asked
//! for from the gesture that opens the camera, `startRunning` blocks (on a worker thread here)
//! so the first frame is video rather than black, and stopping is never left to deallocation, so
//! the camera light goes out with the preview. Tinycast draws through an
//! `AVCaptureVideoPreviewLayer`; Rycast draws frames itself, so the launcher shows them like any
//! other surface.

use std::sync::Mutex;
use std::sync::mpsc;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::{
    AVAuthorizationStatus, AVCaptureConnection, AVCaptureDevice, AVCaptureDeviceInput, AVCaptureOutput, AVCaptureSession,
    AVCaptureSessionPresetHigh, AVCaptureVideoDataOutput, AVCaptureVideoDataOutputSampleBufferDelegate, AVMediaTypeVideo,
};
use objc2_core_foundation::CFString;
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight,
    CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
    kCVReturnSuccess,
};
use objc2_foundation::{NSBundle, NSDictionary, NSNumber, NSString, ns_string};

use crate::camera::{Camera, Device, Frame, Matrix, Session, Sink};
use crate::{OsError, OsResult};

pub struct AvCamera;

impl Camera for AvCamera {
    fn devices(&self) -> Vec<Device> {
        let Some(video) = video() else { return Vec::new() };
        // Every connected video device, built-in, USB and Continuity alike. The discovery
        // session Tinycast uses needs device types that only exist from macOS 14; Rycast still
        // runs on 13.
        #[allow(deprecated)]
        // SAFETY: `video` is AVFoundation's own media type constant.
        let devices = unsafe { AVCaptureDevice::devicesWithMediaType(video) };
        devices.iter().map(|d| describe(&d)).collect()
    }

    fn start(&self, device: Option<&Device>, sink: Sink) -> OsResult<Session> {
        let video = video().ok_or_else(|| OsError::Unsupported("AVFoundation has no video media type".into()))?;
        // macOS kills a process that asks for the camera without saying why in its Info.plist,
        // and a bare binary has no Info.plist.
        if NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("NSCameraUsageDescription")).is_none() {
            return Err(OsError::Unsupported("the camera works from Rycast.app only (apps/desktop/scripts/build-app.sh --install)".into()));
        }
        if !allowed(video) {
            return Err(OsError::Denied("Rycast has no access to the camera. Allow it in System Settings → Privacy & Security → Camera.".into()));
        }
        // The camera asked for, unless it has been unplugged since: then the default one.
        let wanted = device.and_then(|d| {
            // SAFETY: a plain lookup by id.
            unsafe { AVCaptureDevice::deviceWithUniqueID(&NSString::from_str(&d.id)) }
        });
        // SAFETY: `video` is AVFoundation's own media type constant.
        let chosen = wanted.or_else(|| unsafe { AVCaptureDevice::defaultDeviceWithMediaType(video) }).ok_or_else(|| OsError::Failed("No camera found".into()))?;
        // SAFETY: `chosen` is a live capture device.
        let input = unsafe { AVCaptureDeviceInput::deviceInputWithDevice_error(&chosen) }.map_err(|e| OsError::Failed(e.localizedDescription().to_string()))?;

        // SAFETY: a fresh session and output, configured before the session runs.
        let (session, output) = unsafe { (AVCaptureSession::new(), AVCaptureVideoDataOutput::new()) };
        // SAFETY: the key is CoreVideo's own CFString constant, toll-free bridged to NSString;
        // the value is the NV12 full-range four-character code.
        let settings = unsafe {
            let key: &NSString = &*(std::ptr::from_ref::<CFString>(kCVPixelBufferPixelFormatTypeKey).cast::<NSString>());
            let format = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
            let value: &AnyObject = &format;
            NSDictionary::<NSString, AnyObject>::from_slices(&[key], &[value])
        };
        let delegate = Delegate::new(sink);
        let queue = DispatchQueue::new("app.rycast.camera", None);
        // SAFETY: the session is not running yet; the delegate and queue outlive it (both are
        // kept in `Running`), and the queue is serial, as AVFoundation requires.
        unsafe {
            session.beginConfiguration();
            if session.canSetSessionPreset(AVCaptureSessionPresetHigh) {
                session.setSessionPreset(AVCaptureSessionPresetHigh);
            }
            if !session.canAddInput(&input) {
                session.commitConfiguration();
                return Err(OsError::Failed("the camera is in use by another app".into()));
            }
            session.addInput(&input);
            output.setVideoSettings(Some(&settings));
            output.setAlwaysDiscardsLateVideoFrames(true);
            output.setSampleBufferDelegate_queue(Some(ProtocolObject::from_ref(&*delegate)), Some(&queue));
            if !session.canAddOutput(&output) {
                session.commitConfiguration();
                return Err(OsError::Failed("the camera's video can't be read".into()));
            }
            session.addOutput(&output);
            session.commitConfiguration();
            // Blocks until frames flow; this runs on a worker thread.
            session.startRunning();
        }
        Ok(Session { device: describe(&chosen), running: Box::new(Running { session, output, _delegate: delegate, _queue: queue }) })
    }
}

/// `AVMediaTypeVideo`.
fn video() -> Option<&'static NSString> {
    // SAFETY: a static AVFoundation constant, valid for the process's lifetime.
    unsafe { AVMediaTypeVideo }
}

fn describe(d: &AVCaptureDevice) -> Device {
    // SAFETY: plain property reads.
    unsafe { Device { id: d.uniqueID().to_string(), name: d.localizedName().to_string() } }
}

/// Whether Rycast may use the camera: asks the first time (the OS's prompt, which this waits
/// for), then remembers whatever the user said in System Settings.
fn allowed(video: &NSString) -> bool {
    // SAFETY: `video` is a media type `authorizationStatusForMediaType` accepts.
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(video) } {
        AVAuthorizationStatus::Authorized => true,
        AVAuthorizationStatus::NotDetermined => {
            let (tx, rx) = mpsc::channel();
            let answered = RcBlock::new(move |granted: Bool| {
                tx.send(granted.as_bool()).ok();
            });
            // SAFETY: the handler is called once, on an arbitrary queue; it only sends.
            unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(video, &answered) };
            rx.recv().unwrap_or(false)
        }
        _ => false,
    }
}

/// Everything a running feed holds. Dropping it detaches the delegate and stops the session.
struct Running {
    session: Retained<AVCaptureSession>,
    output: Retained<AVCaptureVideoDataOutput>,
    _delegate: Retained<Delegate>,
    _queue: DispatchRetained<DispatchQueue>,
}

// SAFETY: AVCaptureSession and its outputs may be configured, started and stopped from any
// thread (Apple recommends a background queue); `Running` is only ever moved, then dropped.
unsafe impl Send for Running {}

impl Drop for Running {
    fn drop(&mut self) {
        // SAFETY: detaching the delegate, then stopping; both are allowed while running.
        unsafe {
            self.output.setSampleBufferDelegate_queue(None, None);
            self.session.stopRunning();
        }
    }
}

/// The sink, behind a lock: AVFoundation calls the delegate on its serial queue only.
struct Feed {
    sink: Mutex<Sink>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Delegate` has no `Drop` impl.
    #[unsafe(super(NSObject))]
    #[name = "RycastCameraFeed"]
    #[ivars = Feed]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for Delegate {
        #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
        fn did_output(&self, _output: &AVCaptureOutput, sample: &CMSampleBuffer, _connection: &AVCaptureConnection) {
            // SAFETY: `sample` is live for this call; its image buffer is retained by the return.
            let Some(buffer) = (unsafe { sample.image_buffer() }) else { return };
            if let Some(frame) = copy(&buffer) {
                let mut sink = self.ivars().sink.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                (*sink)(frame);
            }
        }
    }
);

impl Delegate {
    fn new(sink: Sink) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Feed { sink: Mutex::new(sink) });
        // SAFETY: NSObject's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

/// Copies an NV12 buffer's planes out (cropped to even sizes), so the camera's buffer pool gets
/// the buffer straight back.
fn copy(buffer: &CVPixelBuffer) -> Option<Frame> {
    if CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_420YpCbCr8BiPlanarFullRange {
        return None;
    }
    let flags = CVPixelBufferLockFlags::ReadOnly;
    // SAFETY: a live buffer, locked read-only and unlocked below.
    if unsafe { CVPixelBufferLockBaseAddress(buffer, flags) } != kCVReturnSuccess {
        return None;
    }
    let width = CVPixelBufferGetWidth(buffer) & !1;
    let height = CVPixelBufferGetHeight(buffer) & !1;
    let plane = |index: usize, rows: usize| -> Option<Vec<u8>> {
        let base = CVPixelBufferGetBaseAddressOfPlane(buffer, index).cast::<u8>().cast_const();
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, index);
        if base.is_null() || stride < width {
            return None;
        }
        let mut out = Vec::with_capacity(width * rows);
        for row in 0..rows {
            // SAFETY: the plane is locked and holds `rows` rows of `stride >= width` bytes
            // (plane 1 is half height, and its rows hold width/2 CbCr pairs: `width` bytes).
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(base.add(row * stride), width) });
        }
        Some(out)
    };
    let planes = plane(0, height).zip(plane(1, height / 2));
    // SAFETY: balances the lock above.
    unsafe { CVPixelBufferUnlockBaseAddress(buffer, flags) };
    let (luma, chroma) = planes?;
    let matrix = if height >= 720 { Matrix::Bt709 } else { Matrix::Bt601 };
    Some(Frame { width: width as u32, height: height as u32, matrix, luma, chroma })
}
