//! NodRead's windows:
//! - `main`: settings (and the first-launch screen);
//! - `overlay`: transparent, always on top; shows the reading indicator, the
//!   edge bar and the camera preview, and the calibration. It lets clicks
//!   through, except over its elements, which can be dragged at any time;
//! - `picker`: full screen while designating a button or a position;
//! - `tray`: the menu bar popover;
//! - `test`: a page to try the gestures.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition,
    PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::picker::Placement;
use crate::platform::{self, Rect};
use crate::state::{lock, state};

pub const MAIN: &str = "main";
pub const OVERLAY: &str = "overlay";
pub const PICKER: &str = "picker";
pub const TRAY: &str = "tray";
pub const TEST: &str = "test";

const TRAY_SIZE: (f64, f64) = (360.0, 580.0);

/// Shows and focuses the settings window, optionally on a given page.
pub fn show_main(app: &AppHandle, page: Option<&str>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(page) = page {
            let _ = window.emit("navigate", page);
        }
    }
    hide(app, TRAY);
}

pub fn hide(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.hide();
    }
}

/// A monitor's position and size, in logical units.
fn logical_area(monitor: &Monitor) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let scale = monitor.scale_factor();
    (
        monitor.position().to_logical(scale),
        monitor.size().to_logical(scale),
    )
}

/// Makes a window cover a whole monitor. Logical units: on macOS, a size in
/// physical pixels given to a hidden, non-resizable window can be ignored.
fn place_on(window: &WebviewWindow, monitor: &Monitor) {
    let (position, size) = logical_area(monitor);
    let _ = window.set_position(position);
    let _ = window.set_size(size);
}

/// The primary monitor, in logical units (position, size).
fn primary_area(app: &AppHandle) -> Option<(LogicalPosition<f64>, LogicalSize<f64>)> {
    app.primary_monitor().ok()?.as_ref().map(logical_area)
}

/// Creates the overlay (hidden) at startup.
pub fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    let mut builder =
        WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("overlay.html".into()));
    if let Some((position, size)) = primary_area(app) {
        builder = builder
            .position(position.x, position.y)
            .inner_size(size.width, size.height);
    }
    let window = builder
        .title("NodRead")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        // A drag starts with the first click, even though NodRead is not in front.
        .accept_first_mouse(true)
        .build()?;
    if let Ok(Some(monitor)) = window.primary_monitor() {
        place_on(&window, &monitor);
    }
    let _ = window.set_ignore_cursor_events(true);
    let handle = app.clone();
    std::thread::Builder::new()
        .name("overlay-pointer".into())
        .spawn(move || follow_pointer(&handle))?;
    // Readers often go full screen: stay visible there too.
    #[cfg(target_os = "macos")]
    if let Ok(ns_window) = window.ns_window() {
        crate::platform::float_over_fullscreen(ns_window);
    }
    Ok(())
}

/// Last applied overlay state (visible, interactive), to avoid redundant calls.
static OVERLAY_STATE: Mutex<Option<(bool, bool)>> = Mutex::new(None);
/// The overlay's elements, reported by its interface.
static HIT_AREAS: Mutex<Vec<HitArea>> = Mutex::new(Vec::new());
/// The pointer is over one of them.
static HOVERING: AtomicBool = AtomicBool::new(false);
/// One of them is being dragged.
static DRAGGING: AtomicBool = AtomicBool::new(false);

/// An on-screen element of the overlay, in window coordinates (CSS pixels).
#[derive(Debug, Clone, Deserialize)]
pub struct HitArea {
    pub key: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl HitArea {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

pub fn set_hit_areas(areas: Vec<HitArea>) {
    *lock(&HIT_AREAS) = areas;
}

pub fn set_dragging(dragging: bool) {
    DRAGGING.store(dragging, Ordering::Relaxed);
}

/// The overlay takes the mouse during the calibration and over its elements;
/// everywhere else, clicks go to the app below.
fn apply_mouse(window: &WebviewWindow, interactive: bool) {
    let _ = window.set_ignore_cursor_events(!(interactive || HOVERING.load(Ordering::Relaxed)));
}

/// Follows the pointer (25 times per second, only while the overlay is
/// shown) and tells the overlay which element it is over.
fn follow_pointer(app: &AppHandle) {
    let mut last_pointer = None;
    let mut hovered: Option<String> = None;
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let Some(window) = app.get_webview_window(OVERLAY) else {
            continue;
        };
        // While dragging, the overlay keeps the mouse whatever the pointer does.
        if DRAGGING.load(Ordering::Relaxed) {
            continue;
        }
        let (visible, interactive) = lock(&OVERLAY_STATE).unwrap_or((false, false));
        if !visible && hovered.is_none() {
            continue;
        }
        let pointer = platform::pointer_location();
        if visible && !interactive && pointer == last_pointer {
            continue;
        }
        last_pointer = pointer;
        let now = match pointer {
            Some((x, y)) if visible && !interactive => {
                let p = Placement::of(&window).to_local(Rect {
                    x,
                    y,
                    width: 0.0,
                    height: 0.0,
                });
                lock(&HIT_AREAS)
                    .iter()
                    .find(|a| a.contains(p.x, p.y))
                    .map(|a| a.key.clone())
            }
            _ => None,
        };
        if now == hovered {
            continue;
        }
        let left = now.is_none();
        hovered = now;
        HOVERING.store(!left, Ordering::Relaxed);
        apply_mouse(&window, interactive);
        let _ = window.emit("overlay-hover", &hovered);
        // Clicking the overlay brought NodRead to the front: give the
        // focus back to the reading app once the pointer leaves.
        if left
            && !interactive
            && window.is_focused().unwrap_or(false)
            && let Some(reading) = state(app).status().reading_app
        {
            platform::activate_app(reading.pid);
        }
    }
}

/// Shows or hides the overlay and decides whether it takes the mouse,
/// according to the settings and the status.
pub fn sync_overlay(app: &AppHandle) {
    let Some(window) = app.get_webview_window(OVERLAY) else {
        return;
    };
    let s = state(app);
    let settings = s.settings();
    let status = s.status();
    let d = settings.display;
    let interactive = status.calibrating || s.overlay_needs_mouse.load(Ordering::Relaxed);
    // Shown only while reading in an app (or a site) added in Apps; the
    // last reading app counts, so clicking the overlay itself (which brings
    // NodRead to the front) does not hide it.
    let visible = interactive
        || (settings.enabled
            && settings.onboarding_done
            && status.reading_configured
            && status.camera != crate::state::CameraState::Off
            && !d.elements_hidden
            && (d.indicator || d.scroll_bar || d.turn_bar || d.camera_preview));
    let mut last = lock(&OVERLAY_STATE);
    if *last == Some((visible, interactive)) {
        return;
    }
    *last = Some((visible, interactive));
    drop(last);
    apply_mouse(&window, interactive);
    if visible {
        // Cover the whole screen again (the display may have changed).
        if let Ok(Some(monitor)) = window.primary_monitor() {
            place_on(&window, &monitor);
        }
        let _ = window.show();
        if interactive {
            let _ = window.set_focus();
        }
    } else {
        let _ = window.hide();
    }
}

/// Opens the test page.
pub fn show_test(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(TEST) {
        let _ = window.show();
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, TEST, WebviewUrl::App("test.html".into()))
        .title("NodRead — Page d'essai")
        .inner_size(900.0, 820.0)
        .min_inner_size(600.0, 500.0)
        .center()
        .build()?;
    Ok(())
}

/// Toggles the menu bar popover below (or above) the tray icon.
pub fn toggle_tray(app: &AppHandle, icon: PhysicalPosition<f64>, icon_size: PhysicalSize<f64>) {
    if let Some(window) = app.get_webview_window(TRAY)
        && window.is_visible().unwrap_or(false)
    {
        let _ = window.hide();
        return;
    }
    let window = match app.get_webview_window(TRAY) {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, TRAY, WebviewUrl::App("tray.html".into()))
                .title("NodRead")
                .inner_size(TRAY_SIZE.0, TRAY_SIZE.1)
                .transparent(true)
                .decorations(false)
                // The card draws its own shadow: a native one would outline
                // the whole (larger, transparent) window behind it.
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .build();
            let Ok(w) = built else { return };
            let hide_on_blur = w.clone();
            w.on_window_event(move |event| {
                if let WindowEvent::Focused(false) = event {
                    let _ = hide_on_blur.hide();
                }
            });
            w
        }
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = LogicalSize::new(TRAY_SIZE.0, TRAY_SIZE.1).to_physical::<f64>(scale);
    let monitor_height = window
        .current_monitor()
        .ok()
        .flatten()
        .map_or(f64::MAX, |m| f64::from(m.size().height));
    let x = icon.x + icon_size.width / 2.0 - size.width / 2.0;
    // Menu bar at the top (macOS): below the icon. Taskbar at the bottom: above.
    let y = if icon.y < monitor_height / 2.0 {
        icon.y + icon_size.height + 4.0
    } else {
        icon.y - size.height - 4.0
    };
    let _ = window.set_position(PhysicalPosition::new(x.max(0.0), y.max(0.0)));
    let _ = window.show();
    let _ = window.set_focus();
}

/// Fits the menu bar popover to its content (logical pixels), so nothing
/// is cut and nothing shows around the card. Below the menu bar it grows
/// downwards; above a taskbar, upwards.
pub fn fit_tray(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window(TRAY) else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let (Ok(old), Ok(position)) = (window.inner_size(), window.outer_position()) else {
        return;
    };
    let new = LogicalSize::new(TRAY_SIZE.0, height.ceil()).to_physical::<f64>(scale);
    let monitor_height = window
        .current_monitor()
        .ok()
        .flatten()
        .map_or(f64::MAX, |m| f64::from(m.size().height));
    if f64::from(position.y) > monitor_height / 2.0 {
        let y = f64::from(position.y) + f64::from(old.height) - new.height;
        let _ = window.set_position(PhysicalPosition::new(f64::from(position.x), y));
    }
    let _ = window.set_size(new);
}

/// Opens the full-screen picker on the monitor under the pointer.
pub fn show_picker(app: &AppHandle, at: (f64, f64)) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(PICKER) {
        let _ = window.close();
    }
    let monitor = app
        .available_monitors()?
        .into_iter()
        .find(|m| contains(m, at))
        .or(app.primary_monitor()?);
    let mut builder = WebviewWindowBuilder::new(app, PICKER, WebviewUrl::App("picker.html".into()));
    // Size given at creation: macOS may ignore a later resize of a hidden,
    // non-resizable window, which left the picker over part of the screen.
    if let Some(monitor) = &monitor {
        let (position, size) = logical_area(monitor);
        builder = builder
            .position(position.x, position.y)
            .inner_size(size.width, size.height);
    }
    let window = builder
        .title("NodRead")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()?;
    if let Some(monitor) = &monitor {
        place_on(&window, monitor);
    }
    // AppKit window settings must be changed on the main thread.
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        let _ = app.run_on_main_thread(move || {
            if let Ok(ns_window) = w.ns_window() {
                crate::platform::float_over_fullscreen(ns_window);
            }
        });
    }
    window.show()?;
    window.set_focus()?;
    Ok(window)
}

/// Whether a monitor contains a point given in native screen coordinates.
fn contains(monitor: &Monitor, (x, y): (f64, f64)) -> bool {
    let scale = if cfg!(target_os = "macos") {
        monitor.scale_factor()
    } else {
        1.0
    };
    let pos = monitor.position();
    let size = monitor.size();
    let (px, py) = (x * scale, y * scale);
    px >= f64::from(pos.x)
        && py >= f64::from(pos.y)
        && px < f64::from(pos.x) + f64::from(size.width)
        && py < f64::from(pos.y) + f64::from(size.height)
}
