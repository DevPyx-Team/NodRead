//! Application state shared by commands, threads and windows.
//!
//! The settings and the live status live here. Every change goes through
//! [`AppState::update_settings`] or [`AppState::update_status`], which save
//! (for settings), broadcast the new value to every window, and trigger the
//! side effects (camera restart, shortcuts, overlay).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use nodread_core::gestures::GestureSettings;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::actions::{ActionWorker, EndWatcher, Scroller};
use crate::picker::PickerSession;
use crate::platform::{AppInfo, Permission};
use crate::settings::{self, Settings};
use crate::sites::SiteWatcher;
use crate::tracking::Tracking;

/// Locks a mutex, recovering the data if another thread panicked with it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CameraState {
    #[default]
    Off,
    Starting,
    Running,
    /// Camera closed while the screen is locked.
    Locked,
    Error,
}

/// What is happening right now. Sent to the windows as `status` events.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub camera: CameraState,
    /// `cameraDenied`, `cameraError` or `engineError` when `camera` is `error`.
    pub error: Option<String>,
    /// Camera name and mode, when running.
    pub camera_name: Option<String>,
    pub face: bool,
    /// Nobody in front of the screen for a while: fewer images analysed.
    pub away: bool,
    pub calibrating: bool,
    pub camera_permission: Permission,
    pub accessibility: Permission,
    /// The app in front (NodRead included).
    pub foreground: Option<AppInfo>,
    /// The foreground app is NodRead itself.
    pub foreground_is_self: bool,
    /// The last app other than NodRead that was in front: the reading app
    /// the settings refer to while the settings window is open.
    pub reading_app: Option<AppInfo>,
    /// The site shown when the reading app is a browser (`example.org`).
    pub reading_site: Option<String>,
    /// The profile in effect for the reading app: its site's or its own id.
    pub reading_profile: Option<String>,
    /// The reading app (or its site) was added in Apps: the on-screen
    /// elements show only then.
    pub reading_configured: bool,
    /// Gesture thresholds in effect (presets applied to the calibration),
    /// for the gauges' marks. Computed here so the interface does not have
    /// to duplicate `nodread_core::gestures::apply_presets`.
    pub thresholds: GestureSettings,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            camera: CameraState::Off,
            error: None,
            camera_name: None,
            face: false,
            away: false,
            calibrating: false,
            camera_permission: Permission::Unknown,
            accessibility: Permission::Unknown,
            foreground: None,
            foreground_is_self: false,
            reading_app: None,
            reading_site: None,
            reading_profile: None,
            reading_configured: false,
            thresholds: GestureSettings::default(),
        }
    }
}

pub struct AppState {
    settings: Mutex<Settings>,
    /// Incremented at every settings change, so threads can cheaply notice.
    settings_version: AtomicU64,
    status: Mutex<Status>,
    pub tracking: Tracking,
    pub scroller: Scroller,
    pub actions: ActionWorker,
    /// Scroll position of the reading app, for the automatic next page.
    pub end_watcher: EndWatcher,
    /// The site shown by the browser in front.
    pub site_watcher: SiteWatcher,
    /// The built-in test page is scrolled to the bottom.
    pub page_end: AtomicBool,
    /// Windows that display the face points (they cost bandwidth).
    pub points_wanted: Mutex<HashSet<String>>,
    pub picker: Mutex<Option<PickerSession>>,
    /// Settings before the last reset, for "Undo".
    pub before_reset: Mutex<Option<Settings>>,
    /// The overlay shows something to click (a calibration result).
    pub overlay_needs_mouse: AtomicBool,
}

impl AppState {
    pub fn new(app: &AppHandle, settings: Settings) -> Self {
        let status = Status {
            thresholds: settings.gestures_for(None),
            // Known from the start, not only once the camera runs.
            accessibility: crate::platform::accessibility_permission(false),
            ..Status::default()
        };
        Self {
            settings: Mutex::new(settings),
            settings_version: AtomicU64::new(1),
            status: Mutex::new(status),
            tracking: Tracking::default(),
            scroller: Scroller::new(),
            actions: ActionWorker::new(app.clone()),
            end_watcher: EndWatcher::new(),
            site_watcher: SiteWatcher::new(),
            page_end: AtomicBool::new(false),
            points_wanted: Mutex::default(),
            picker: Mutex::default(),
            before_reset: Mutex::default(),
            overlay_needs_mouse: AtomicBool::new(false),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn settings_version(&self) -> u64 {
        self.settings_version.load(Ordering::Acquire)
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// Changes the settings, saves them, tells every window and applies the
    /// side effects. Returns the new settings.
    pub fn update_settings(&self, app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Settings {
        let (before, after) = {
            let mut current = lock(&self.settings);
            let before = current.clone();
            change(&mut current);
            current.sanitize();
            (before, current.clone())
        };
        if before == after {
            return after;
        }
        self.settings_version.fetch_add(1, Ordering::AcqRel);
        if let Err(error) = settings::save(app, &after) {
            eprintln!("NodRead: could not save the settings: {error}");
        }
        // Thresholds first: pages redraw when the settings arrive.
        let thresholds = after.gestures_for(None);
        self.update_status(app, |st| st.thresholds = thresholds);
        let _ = app.emit("settings", &after);
        crate::apply_settings(app, &before, &after);
        after
    }

    /// Replaces all settings (reset, undo).
    pub fn replace_settings(&self, app: &AppHandle, settings: Settings) -> Settings {
        self.update_settings(app, |s| *s = settings)
    }

    /// Changes the status and tells every window if it changed.
    pub fn update_status(&self, app: &AppHandle, change: impl FnOnce(&mut Status)) {
        let after = {
            let mut status = lock(&self.status);
            let before = status.clone();
            change(&mut status);
            if *status == before {
                return;
            }
            status.clone()
        };
        let _ = app.emit("status", &after);
        crate::ui::sync_overlay(app);
    }

    pub fn wants_points(&self) -> bool {
        !lock(&self.points_wanted).is_empty()
    }
}

/// Shortcut to the state from any place holding an `AppHandle`.
pub fn state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}
