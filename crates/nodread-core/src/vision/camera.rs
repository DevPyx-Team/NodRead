//! Webcam capture through `nokhwa`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};
use serde::Serialize;

use super::frame::OwnedFrame;
use super::{Result, VisionError};

/// A camera connected to the computer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraInfo {
    pub index: u32,
    pub name: String,
}

/// Requested capture settings. The closest supported mode is used.
#[derive(Debug, Clone, Copy)]
pub struct CameraConfig {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Default for CameraConfig {
    /// 640x480 is plenty for head pose and keeps processing cheap.
    fn default() -> Self {
        Self {
            index: 0,
            width: 640,
            height: 480,
            fps: 30,
        }
    }
}

/// Asks the operating system for camera access. On macOS this shows the
/// permission prompt the first time; elsewhere it returns `true` at once.
/// Blocks until the user answers.
pub fn request_permission() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    if nokhwa::nokhwa_check() {
        return true;
    }
    let (tx, rx) = mpsc::channel();
    nokhwa::nokhwa_initialize(move |granted| {
        let _ = tx.send(granted);
    });
    rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false)
}

/// Lists the cameras available on this computer.
pub fn list_cameras() -> Result<Vec<CameraInfo>> {
    let cameras = nokhwa::query(ApiBackend::Auto)?;
    Ok(cameras
        .into_iter()
        .filter_map(|c| match c.index() {
            CameraIndex::Index(index) => Some(CameraInfo {
                index: *index,
                name: c.human_name(),
            }),
            CameraIndex::String(_) => None,
        })
        .collect())
}

/// The most recent camera image, waiting to be processed.
#[derive(Default)]
struct Slot {
    buffer: Option<nokhwa::Buffer>,
    error: Option<String>,
}

struct Shared {
    latest: Mutex<Slot>,
    ready: Condvar,
    running: AtomicBool,
}

/// A running camera.
///
/// A background thread reads every image the camera produces and keeps only
/// the newest one. Processing therefore always works on the freshest image:
/// if it is slower than the camera, older images are dropped instead of
/// piling up (the macOS backend queues them without limit, which made the
/// display fall further and further behind).
pub struct Camera {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    name: String,
    mode: String,
    frame: OwnedFrame,
}

impl Camera {
    /// Opens the camera and starts streaming.
    pub fn open(config: CameraConfig) -> Result<Self> {
        let shared = Arc::new(Shared {
            latest: Mutex::new(Slot::default()),
            ready: Condvar::new(),
            running: AtomicBool::new(true),
        });
        let (opened_tx, opened_rx) = mpsc::channel();
        let thread_shared = shared.clone();
        // The nokhwa camera cannot move between threads: it is created,
        // used and closed on the capture thread.
        let worker = std::thread::Builder::new()
            .name("camera".into())
            .spawn(move || {
                let mut inner = match open_device(&config) {
                    Ok(inner) => inner,
                    Err(error) => {
                        let _ = opened_tx.send(Err(error));
                        return;
                    }
                };
                let _ = opened_tx.send(Ok((inner.info().human_name(), describe(&inner))));
                capture_loop(&mut inner, &thread_shared);
                let _ = inner.stop_stream();
            })
            .map_err(|e| VisionError::Camera(e.to_string()))?;

        let (name, mode) = opened_rx
            .recv()
            .map_err(|_| VisionError::Camera("camera thread stopped".into()))??;
        Ok(Self {
            shared,
            worker: Some(worker),
            name,
            mode,
            frame: OwnedFrame::default(),
        })
    }

    /// Name of the camera.
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// The mode in use: width, height, frames per second and pixel format.
    pub fn mode(&self) -> String {
        self.mode.clone()
    }

    /// Returns the newest image not yet returned, waiting for one if needed,
    /// converted to RGB. The returned frame is reused by the next call.
    pub fn next_frame(&mut self) -> Result<&OwnedFrame> {
        let buffer = {
            let mut slot = self.shared.latest.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(error) = slot.error.take() {
                    return Err(VisionError::Camera(error));
                }
                if let Some(buffer) = slot.buffer.take() {
                    break buffer;
                }
                let (guard, timeout) = self
                    .shared
                    .ready
                    .wait_timeout(slot, FRAME_TIMEOUT)
                    .unwrap_or_else(|e| e.into_inner());
                slot = guard;
                if timeout.timed_out() && slot.buffer.is_none() {
                    return Err(VisionError::Camera(
                        "the camera stopped sending images".into(),
                    ));
                }
            }
        };
        let resolution = buffer.resolution();
        let len = (resolution.width() * resolution.height() * 3) as usize;
        self.frame.width = resolution.width();
        self.frame.height = resolution.height();
        self.frame.data.resize(len, 0);
        buffer.decode_image_to_buffer::<RgbFormat>(&mut self.frame.data)?;
        Ok(&self.frame)
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.shared.running.store(false, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

const FRAME_TIMEOUT: Duration = Duration::from_secs(3);

fn open_device(config: &CameraConfig) -> Result<nokhwa::Camera> {
    let index = CameraIndex::Index(config.index);
    let any = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut inner = nokhwa::Camera::new(index, any)?;

    // Choose the mode ourselves: uncompressed formats only (MJPEG decoding
    // is not compiled in), closest to the requested size.
    let formats = inner.compatible_camera_formats().unwrap_or_default();
    if let Some(best) = pick_format(&formats, config) {
        let exact = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(best));
        inner.set_camera_requset(exact)?;
    } else {
        // Some backends (macOS) list no modes: ask for the size directly,
        // otherwise the camera stays at its largest (often 1080p, seven
        // times more pixels to convert than needed).
        let _ = inner.set_resolution(Resolution::new(config.width, config.height));
    }
    if inner.frame_format() == FrameFormat::MJPEG {
        return Err(VisionError::Camera(
            "this camera only offers MJPEG, which is not supported yet".into(),
        ));
    }
    inner.open_stream()?;
    Ok(inner)
}

fn describe(inner: &nokhwa::Camera) -> String {
    let f = inner.camera_format();
    format!(
        "{}x{} @ {} fps, {}",
        f.width(),
        f.height(),
        f.frame_rate(),
        f.format()
    )
}

/// Reads images as fast as the camera sends them, replacing the previous
/// unprocessed one each time.
fn capture_loop(inner: &mut nokhwa::Camera, shared: &Shared) {
    while shared.running.load(Ordering::SeqCst) {
        let result = inner.frame();
        let mut slot = shared.latest.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Ok(buffer) => slot.buffer = Some(buffer),
            Err(error) => {
                slot.error = Some(error.to_string());
                shared.ready.notify_all();
                return;
            }
        }
        shared.ready.notify_all();
    }
}

/// Picks the uncompressed mode closest to the requested size, then the
/// frame rate closest to (but not above, when possible) the requested one.
fn pick_format(formats: &[CameraFormat], config: &CameraConfig) -> Option<CameraFormat> {
    let wanted_pixels = (config.width * config.height) as i64;
    formats
        .iter()
        .filter(|f| f.format() != FrameFormat::MJPEG)
        .min_by_key(|f| {
            let pixels = (f.width() * f.height()) as i64;
            let size_gap = (pixels - wanted_pixels).abs();
            let fps = f.frame_rate() as i64;
            let fps_gap = if fps >= config.fps as i64 {
                fps - config.fps as i64
            } else {
                1000 + config.fps as i64 - fps
            };
            (size_gap, fps_gap)
        })
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_uncompressed_mode_near_640x480() {
        let formats = [
            CameraFormat::new_from(1920, 1080, FrameFormat::NV12, 30),
            CameraFormat::new_from(640, 480, FrameFormat::MJPEG, 30),
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 15),
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 30),
            CameraFormat::new_from(320, 240, FrameFormat::YUYV, 30),
        ];
        let best = pick_format(&formats, &CameraConfig::default()).unwrap();
        assert_eq!(
            best,
            CameraFormat::new_from(640, 480, FrameFormat::YUYV, 30)
        );
    }
}
