//! The tracking thread: camera → face tracker → filters → gesture engine →
//! actions in the reading app. It streams `pose` events to the windows (live
//! gauges, overlay) and `calibration` events during a calibration.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nodread_core::filter::OneEuroFilter;
use nodread_core::gestures::{
    CalibrationPhase, CalibrationSession, GestureEngine, GestureOutput, PageAction, RelativePose,
    filter_params,
};
use nodread_core::pose::HeadAngles;
use nodread_core::vision::{
    Camera, CameraConfig, FaceTracker, TrackerConfig, VisionError, request_permission,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::actions::PageTurn;
use crate::platform::{self, AppInfo, Permission};
use crate::settings::{Binding, Settings};
use crate::sites;
use crate::state::{CameraState, lock, state};

/// Requests sent to the tracking thread.
pub enum Command {
    Calibrate,
    CancelCalibration,
    Recenter,
}

/// Starts and stops the tracking thread.
#[derive(Default)]
pub struct Tracking {
    running: Arc<AtomicBool>,
    /// Incremented at every start: a thread being replaced stays quiet.
    session: Arc<AtomicU64>,
    worker: Mutex<Option<JoinHandle<()>>>,
    commands: Mutex<Option<Sender<Command>>>,
}

impl Tracking {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// (Re)starts the camera and tracking.
    pub fn start(&self, app: &AppHandle) {
        let session = self.session.fetch_add(1, Ordering::SeqCst) + 1;
        self.stop();
        self.running.store(true, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        *lock(&self.commands) = Some(tx);
        let running = self.running.clone();
        let current = self.session.clone();
        let app = app.clone();
        let handle = std::thread::Builder::new()
            .name("tracking".into())
            .spawn(move || {
                let result = run(&app, &running, &rx);
                if current.load(Ordering::SeqCst) != session {
                    return;
                }
                running.store(false, Ordering::SeqCst);
                let s = state(&app);
                s.scroller.set_speed(0.0);
                s.update_status(&app, |st| {
                    st.face = false;
                    st.calibrating = false;
                    st.camera_name = None;
                    match &result {
                        Ok(()) => {
                            st.camera = CameraState::Off;
                            st.error = None;
                        }
                        Err(error) => {
                            st.camera = CameraState::Error;
                            st.error = Some(error_code(error).into());
                        }
                    }
                });
                if let Err(error) = result {
                    eprintln!("NodRead: tracking stopped: {error}");
                }
            });
        match handle {
            Ok(handle) => *lock(&self.worker) = Some(handle),
            Err(error) => eprintln!("NodRead: could not start tracking: {error}"),
        }
    }

    /// Asks the thread to stop without waiting (safe on the UI thread).
    pub fn signal_stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Stops the camera; waits until it is released. Never call it on the
    /// UI thread: the tracking thread may be waiting for it.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        lock(&self.commands).take();
        let worker = lock(&self.worker).take();
        if let Some(handle) = worker {
            let _ = handle.join();
        }
    }

    /// Returns `false` if the camera is not running.
    pub fn send(&self, command: Command) -> bool {
        lock(&self.commands)
            .as_ref()
            .is_some_and(|tx| tx.send(command).is_ok())
    }
}

fn error_code(error: &VisionError) -> &'static str {
    match error {
        VisionError::CameraPermissionDenied => "cameraDenied",
        VisionError::Camera(_) => "cameraError",
        _ => "engineError",
    }
}

/// Sent for every processed frame.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PoseEvent {
    face: bool,
    /// Filtered absolute angles, in degrees.
    pitch: f32,
    yaw: f32,
    roll: f32,
    presence: f32,
    /// Frames analysed per second, and time spent per frame.
    fps: f32,
    processing_ms: f32,
    /// Camera image width / height.
    aspect: f32,
    /// Face mesh points scaled to 0..1000 (x, y); only when a window shows them.
    points: Vec<[u16; 2]>,
    /// Gesture state, once calibrated and outside a calibration.
    gesture: Option<GestureEvent>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GestureEvent {
    /// Angles relative to the neutral position (positive: down, right).
    relative: RelativePose,
    /// Gestures produce actions in the current app.
    active: bool,
    /// The scroll speed is applied by NodRead's own test page, not the system.
    in_app: bool,
    #[serde(flatten)]
    output: GestureOutput,
}

/// Sent when a gesture turns the page.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PageActionEvent {
    action: PageAction,
    /// The page to turn is NodRead's test page.
    in_app: bool,
}

struct Filters {
    pitch: OneEuroFilter,
    yaw: OneEuroFilter,
    roll: OneEuroFilter,
}

impl Filters {
    fn new(smoothing: f32) -> Self {
        let params = filter_params(smoothing);
        Self {
            pitch: OneEuroFilter::new(params),
            yaw: OneEuroFilter::new(params),
            roll: OneEuroFilter::new(params),
        }
    }

    fn set_smoothing(&mut self, smoothing: f32) {
        let params = filter_params(smoothing);
        for f in [&mut self.pitch, &mut self.yaw, &mut self.roll] {
            f.set_params(params);
        }
    }

    fn apply(&mut self, raw: HeadAngles, t: f64) -> HeadAngles {
        HeadAngles {
            pitch_deg: self.pitch.filter(raw.pitch_deg, t),
            yaw_deg: self.yaw.filter(raw.yaw_deg, t),
            roll_deg: self.roll.filter(raw.roll_deg, t),
        }
    }

    fn reset(&mut self) {
        self.pitch.reset();
        self.yaw.reset();
        self.roll.reset();
    }
}

/// How often slow-changing things are checked.
const FOREGROUND_EVERY: Duration = Duration::from_millis(400);
const PERMISSIONS_EVERY: Duration = Duration::from_secs(3);
const LOCK_EVERY: Duration = Duration::from_secs(2);
/// Without a face for this long, analyse only a couple of images per second.
const AWAY_AFTER: Duration = Duration::from_secs(10);
const AWAY_INTERVAL: Duration = Duration::from_millis(500);
/// Below this scrolling speed (pixels per second), a page that does not move
/// is not taken for the end of the page.
const MIN_WATCHED_SPEED: f32 = 20.0;

/// Whether an app's profile designates an on-screen button.
fn uses_buttons(settings: &Settings, app_id: &str) -> bool {
    settings.app(app_id).is_some_and(|p| {
        matches!(p.bindings.next, Binding::Button { .. })
            || matches!(p.bindings.previous, Binding::Button { .. })
    })
}

fn open_camera(app: &AppHandle, settings: &Settings) -> Result<Camera, VisionError> {
    let camera = Camera::open(CameraConfig {
        index: settings.camera.index,
        ..CameraConfig::default()
    })?;
    let name = format!("{} · {}", camera.name(), camera.mode());
    state(app).update_status(app, |s| {
        s.camera = CameraState::Running;
        s.error = None;
        s.camera_name = Some(name);
    });
    Ok(camera)
}

fn run(
    app: &AppHandle,
    running: &AtomicBool,
    commands: &Receiver<Command>,
) -> Result<(), VisionError> {
    let s = state(app);
    s.update_status(app, |st| st.camera = CameraState::Starting);
    if !request_permission() {
        s.update_status(app, |st| st.camera_permission = Permission::Denied);
        return Err(VisionError::CameraPermissionDenied);
    }
    let mut settings = s.settings();
    let mut version = s.settings_version();
    let mut tracker = FaceTracker::new(TrackerConfig::default())?;
    let mut camera = Some(open_camera(app, &settings)?);
    let own_pid = std::process::id() as i32;

    let mut filters = Filters::new(settings.smoothing);
    let mut engine = GestureEngine::new(settings.gestures);
    let mut calibration: Option<CalibrationSession> = None;
    let mut last_angles: Option<HeadAngles> = None;

    let started = Instant::now();
    let mut last_processed: Option<Instant> = None;
    let mut last_face = Instant::now();
    let mut fps = (Instant::now(), 0u32, 0.0f32);
    let mut foreground: Option<AppInfo> = None;
    let mut checked_foreground = Instant::now() - FOREGROUND_EVERY;
    let mut checked_permissions = Instant::now() - PERMISSIONS_EVERY;
    let mut checked_lock = Instant::now();
    let mut accessibility = Permission::Unknown;

    while running.load(Ordering::SeqCst) {
        // Settings changed: refresh the copy used by this loop.
        let v = s.settings_version();
        if v != version {
            version = v;
            settings = s.settings();
            filters.set_smoothing(settings.smoothing);
        }

        // Screen locked: release the camera until it is unlocked.
        if checked_lock.elapsed() >= LOCK_EVERY {
            checked_lock = Instant::now();
            let locked = settings.privacy.stop_on_lock && platform::screen_locked();
            if locked && camera.is_some() {
                camera = None;
                s.scroller.set_speed(0.0);
                s.update_status(app, |st| {
                    st.camera = CameraState::Locked;
                    st.face = false;
                });
            } else if !locked && camera.is_none() {
                camera = Some(open_camera(app, &settings)?);
                tracker.reset();
            }
        }
        let Some(cam) = camera.as_mut() else {
            std::thread::sleep(Duration::from_millis(500));
            continue;
        };

        // Pace the analysis: the target rate, or slowly when nobody is there.
        let away = settings.privacy.pause_when_absent && last_face.elapsed() > AWAY_AFTER;
        let interval = if away {
            AWAY_INTERVAL
        } else {
            Duration::from_secs_f32(1.0 / settings.camera.fps.max(1) as f32)
        };
        if let Some(previous) = last_processed {
            let next = previous + interval.mul_f32(0.95);
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
        }
        let frame = cam.next_frame()?;
        let now = Instant::now();
        last_processed = Some(now);
        let t = (now - started).as_secs_f64();

        let observation = tracker.process(&frame.as_frame())?;
        let processing_ms = now.elapsed().as_secs_f32() * 1000.0;
        fps.1 += 1;
        if fps.0.elapsed() >= Duration::from_secs(1) {
            fps.2 = fps.1 as f32 / fps.0.elapsed().as_secs_f32();
            fps = (Instant::now(), 0, fps.2);
        }

        let angles = match &observation {
            Some(obs) => {
                last_face = now;
                Some(filters.apply(obs.angles, t))
            }
            None => {
                // Face lost: everything stops at once.
                filters.reset();
                None
            }
        };
        if angles.is_some() {
            last_angles = angles;
        }

        // Slow checks: foreground app and permissions.
        if checked_foreground.elapsed() >= FOREGROUND_EVERY {
            checked_foreground = Instant::now();
            let previous = foreground.as_ref().map(|a| a.pid);
            foreground = platform::frontmost_app();
            // A browser in front: follow the site of its front tab.
            s.site_watcher.watch(
                foreground
                    .as_ref()
                    .filter(|a| sites::is_browser(&a.id))
                    .map(|a| a.pid),
            );
            // A new app in front whose profile designates a button: let it
            // expose its content now rather than at the first page turn.
            if let Some(app) = &foreground
                && previous != Some(app.pid)
                && (sites::is_browser(&app.id) || uses_buttons(&settings, &app.id))
            {
                platform::prepare_app(app.pid);
            }
        }
        let site = s.site_watcher.current();
        if checked_permissions.elapsed() >= PERMISSIONS_EVERY {
            checked_permissions = Instant::now();
            accessibility = platform::accessibility_permission(false);
        }
        let is_self = foreground.as_ref().is_some_and(|a| a.pid == own_pid);
        // The profile in effect: the site's in a browser, else the app's.
        let profile_key =
            settings.profile_key(foreground.as_ref().map(|a| a.id.as_str()), site.as_deref());
        s.update_status(app, |st| {
            st.face = observation.is_some();
            st.away = away;
            st.calibrating = calibration.is_some();
            st.foreground.clone_from(&foreground);
            st.foreground_is_self = is_self;
            if !is_self && foreground.is_some() {
                st.reading_app.clone_from(&foreground);
                st.reading_site.clone_from(&site);
                st.reading_profile.clone_from(&profile_key);
                st.reading_configured = profile_key
                    .as_deref()
                    .is_some_and(|key| settings.app(key).is_some());
            }
            st.camera_permission = Permission::Granted;
            st.accessibility = accessibility;
        });

        while let Ok(command) = commands.try_recv() {
            match command {
                Command::Calibrate => calibration = Some(CalibrationSession::new(t)),
                Command::CancelCalibration => {
                    if calibration.take().is_some() {
                        let _ = app.emit("calibration-cancelled", ());
                    }
                }
                Command::Recenter => {
                    if let Some(angles) = last_angles {
                        s.update_settings(app, |st| {
                            if let Some(c) = st.calibration.as_mut() {
                                c.recenter(angles);
                            }
                        });
                        let _ = app.emit("recentered", ());
                    }
                }
            }
        }

        // Guided calibration in progress: it takes over the frames.
        let mut gesture = None;
        if let Some(session) = calibration.as_mut() {
            s.scroller.set_speed(0.0);
            let phase = session.update(t, angles);
            if let CalibrationPhase::Done { result } = &phase {
                if let Ok(c) = result {
                    s.update_settings(app, |st| st.calibration = Some(*c));
                }
                calibration = None;
            }
            let _ = app.emit("calibration", phase);
        } else if let Some(c) = settings.calibration {
            let app_id = profile_key.as_deref();
            let profile = app_id.and_then(|id| settings.app(id));
            // macOS needs the accessibility permission to act on other apps.
            let allowed = is_self || accessibility != Permission::Denied;
            // A page turn set to "nothing" in this app is not even tracked.
            let mut gestures = settings.gestures_for(app_id);
            if !is_self {
                let bindings = settings.bindings_for(app_id);
                if bindings.next == Binding::None {
                    gestures.next_enabled = false;
                    gestures.auto_next = false;
                }
                if bindings.previous == Binding::None {
                    gestures.previous_enabled = false;
                }
            }
            let auto_next = gestures.auto_next;
            engine.set_settings(gestures);
            engine.set_active(settings.enabled && profile.is_none_or(|p| p.enabled) && allowed);
            let relative = angles.map(|a| c.relative(a));
            // Bottom of the page: the test page reports it; for other apps,
            // watch them (accessibility), only while it matters.
            let watch = auto_next && !is_self && engine.is_active();
            // Scrolling down at a visible pace (the previous frame's speed).
            s.end_watcher.watch(
                watch.then(|| foreground.as_ref().map(|a| a.pid)).flatten(),
                s.scroller.speed() > MIN_WATCHED_SPEED,
            );
            let page_end = if is_self {
                s.page_end.load(Ordering::Relaxed)
            } else {
                watch && s.end_watcher.at_end()
            };
            let output = engine.update(t, relative, page_end);

            s.scroller
                .set_speed(if is_self { 0.0 } else { output.scroll_speed });
            if let Some(action) = output.action {
                let _ = app.emit(
                    "page-action",
                    PageActionEvent {
                        action,
                        in_app: is_self,
                    },
                );
                if !is_self {
                    let bindings = settings.bindings_for(app_id);
                    let binding = match action {
                        PageAction::Next => bindings.next.clone(),
                        PageAction::Previous => bindings.previous.clone(),
                    };
                    s.actions.send(PageTurn {
                        action,
                        app: foreground.clone(),
                        binding,
                    });
                }
            }
            if let (Some(shift), true) = (output.neutral_shift, output.recentered) {
                s.update_settings(app, |st| {
                    if let Some(c) = st.calibration.as_mut() {
                        c.shift(shift);
                    }
                });
                let _ = app.emit("recentered", ());
            }
            gesture = Some(GestureEvent {
                relative: relative.unwrap_or_default(),
                active: engine.is_active(),
                in_app: is_self,
                output,
            });
        } else {
            s.scroller.set_speed(0.0);
        }

        let (w, h) = (frame.width as f32, frame.height.max(1) as f32);
        let a = angles.unwrap_or_default();
        let points = match &observation {
            Some(obs) if s.wants_points() => obs.landmarks[..468]
                .iter()
                .map(|p| {
                    let x = (p[0] / w * 1000.0).clamp(0.0, 1000.0) as u16;
                    let y = (p[1] / h * 1000.0).clamp(0.0, 1000.0) as u16;
                    [x, y]
                })
                .collect(),
            _ => Vec::new(),
        };
        let _ = app.emit(
            "pose",
            PoseEvent {
                face: observation.is_some(),
                pitch: a.pitch_deg,
                yaw: a.yaw_deg,
                roll: a.roll_deg,
                presence: observation.as_ref().map_or(0.0, |o| o.presence),
                fps: fps.2,
                processing_ms,
                aspect: w / h,
                points,
                gesture,
            },
        );
    }
    s.scroller.set_speed(0.0);
    Ok(())
}
