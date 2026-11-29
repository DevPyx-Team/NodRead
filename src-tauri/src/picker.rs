//! Designating the "next page" button (or a position) on screen.
//!
//! The picker window covers the screen; a thread follows the pointer and
//! asks the accessibility API which element of the reading app lies under
//! it, so the interface can outline it. On click, the interface asks how to
//! use it (this button / this position, next / previous page) and
//! [`commit`] saves the choice in the app's profile.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nodread_core::gestures::PageAction;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::platform::{self, AppInfo, ElementInfo, Rect};
use crate::settings::{AppProfile, Binding};
use crate::state::{lock, state};
use crate::{sites, ui};

pub struct PickerSession {
    pub target: AppInfo,
    hovered: Option<ElementInfo>,
    stop: Arc<AtomicBool>,
}

/// Sent to the picker window at each pointer move.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hover {
    /// Outline in window coordinates (CSS pixels), if an element is under the pointer.
    pub frame: Option<Rect>,
    pub label: String,
    pub role: String,
}

/// Sent when the picker opens.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickerInfo {
    pub app: AppInfo,
    /// Where the choice is saved: the site shown in a browser, or the app.
    pub profile_name: String,
    pub action: PageAction,
    /// Designating buttons is possible on this platform.
    pub buttons_supported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PickKind {
    Button,
    Position,
}

/// Where a window sits and how its CSS pixels map to the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placement {
    /// Device pixels per CSS pixel.
    scale: f64,
    /// Window origin, in physical pixels.
    origin: (f64, f64),
    /// Native screen coordinates are points (macOS) rather than pixels.
    points: bool,
}

impl Placement {
    pub(crate) fn of(window: &WebviewWindow) -> Self {
        let pos = window.outer_position().unwrap_or_default();
        Self {
            scale: window.scale_factor().unwrap_or(1.0),
            origin: (f64::from(pos.x), f64::from(pos.y)),
            points: cfg!(target_os = "macos"),
        }
    }

    /// Factor from native screen units to physical pixels.
    fn native(&self) -> f64 {
        if self.points { self.scale } else { 1.0 }
    }

    /// A native screen rectangle in window coordinates (CSS pixels).
    pub(crate) fn to_local(self, r: Rect) -> Rect {
        let k = self.native();
        Rect {
            x: (r.x * k - self.origin.0) / self.scale,
            y: (r.y * k - self.origin.1) / self.scale,
            width: r.width * k / self.scale,
            height: r.height * k / self.scale,
        }
    }

    /// A window point (CSS pixels) in native screen coordinates.
    fn to_native(self, x: f64, y: f64) -> (f64, f64) {
        let k = self.native();
        (
            (self.origin.0 + x * self.scale) / k,
            (self.origin.1 + y * self.scale) / k,
        )
    }
}

/// Opens the picker for `target` (or the app in front).
pub fn start(app: &AppHandle, target: Option<AppInfo>, action: PageAction) -> Result<(), String> {
    let own = std::process::id() as i32;
    let target = target
        .or_else(platform::frontmost_app)
        .filter(|a| a.pid != own)
        .ok_or("chooseApp")?;
    cancel(app);
    platform::activate_app(target.pid);
    std::thread::sleep(Duration::from_millis(250));

    let pointer = platform::pointer_location().unwrap_or((0.0, 0.0));
    let window = ui::show_picker(app, pointer).map_err(|e| e.to_string())?;

    let stop = Arc::new(AtomicBool::new(false));
    *lock(&state(app).picker) = Some(PickerSession {
        target: target.clone(),
        hovered: None,
        stop: stop.clone(),
    });
    let info = PickerInfo {
        app: target.clone(),
        profile_name: profile_of(&target).1,
        action,
        buttons_supported: !cfg!(target_os = "linux"),
    };
    // Give the page a moment to load before sending.
    let app_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = window.emit("picker-start", &info);
        follow_pointer(&app_handle, &window, &target, &stop);
    });
    Ok(())
}

fn follow_pointer(app: &AppHandle, window: &WebviewWindow, target: &AppInfo, stop: &AtomicBool) {
    let mut last: Option<(f64, f64)> = None;
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
        let Some(pointer) = platform::pointer_location() else {
            continue;
        };
        if last == Some(pointer) {
            continue;
        }
        last = Some(pointer);
        let element = element_under(window, target.pid, pointer.0, pointer.1);
        let hover = Hover {
            frame: element
                .as_ref()
                .map(|e| Placement::of(window).to_local(e.frame)),
            label: element
                .as_ref()
                .map(|e| e.descriptor.label.clone())
                .unwrap_or_default(),
            role: element
                .as_ref()
                .map(|e| e.descriptor.role.clone())
                .unwrap_or_default(),
        };
        if let Some(session) = lock(&state(app).picker).as_mut() {
            session.hovered = element;
        }
        let _ = window.emit("picker-hover", hover);
    }
}

/// On Windows, the picker window itself would be found under the pointer:
/// let the pointer through for the duration of the query.
fn element_under(window: &WebviewWindow, pid: i32, x: f64, y: f64) -> Option<ElementInfo> {
    if cfg!(windows) {
        let _ = window.set_ignore_cursor_events(true);
        std::thread::sleep(Duration::from_millis(15));
        let found = platform::element_at(pid, x, y);
        let _ = window.set_ignore_cursor_events(false);
        found
    } else {
        platform::element_at(pid, x, y)
    }
}

/// Saves the choice made at window point (`x`, `y`) and closes the picker.
pub fn commit(
    app: &AppHandle,
    kind: PickKind,
    action: PageAction,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let window = app.get_webview_window(ui::PICKER).ok_or("picker closed")?;
    let session = lock(&state(app).picker).take().ok_or("picker closed")?;
    session.stop.store(true, Ordering::Relaxed);
    let binding = match kind {
        PickKind::Position => {
            let (nx, ny) = Placement::of(&window).to_native(x, y);
            Binding::Position { x: nx, y: ny }
        }
        PickKind::Button => {
            // The element under the point clicked, not under the pointer
            // now: it has since moved to the dialog's Save button.
            let (nx, ny) = Placement::of(&window).to_native(x, y);
            let element = element_under(&window, session.target.pid, nx, ny)
                .or_else(|| session.hovered.clone())
                .ok_or("noElement")?;
            Binding::Button {
                element: element.descriptor,
            }
        }
    };
    let target = session.target.clone();
    let (profile_id, profile_name) = profile_of(&target);
    state(app).update_settings(app, |s| {
        if s.app(&profile_id).is_none() {
            s.apps.push(AppProfile {
                id: profile_id.clone(),
                name: profile_name.clone(),
                ..AppProfile::default()
            });
        }
        if let Some(profile) = s.apps.iter_mut().find(|a| a.id == profile_id) {
            match action {
                PageAction::Next => profile.bindings.next = binding,
                PageAction::Previous => profile.bindings.previous = binding,
            }
        }
    });
    let _ = window.close();
    platform::activate_app(target.pid);
    let _ = app.emit("picker-saved", &target);
    Ok(())
}

/// The profile (id, name) a choice made in `target` belongs to: in a
/// browser, the site shown in its front tab, not every site.
fn profile_of(target: &AppInfo) -> (String, String) {
    match sites::is_browser(&target.id)
        .then(|| platform::web_page_url(target.pid))
        .flatten()
        .and_then(|url| sites::site_of(&url))
    {
        Some(site) => (sites::profile_id(&site), site),
        None => (target.id.clone(), target.name.clone()),
    }
}

/// Closes the picker without saving.
pub fn cancel(app: &AppHandle) {
    let session = lock(&state(app).picker).take();
    if let Some(session) = session {
        session.stop.store(true, Ordering::Relaxed);
        platform::activate_app(session.target.pid);
    }
    if let Some(window) = app.get_webview_window(ui::PICKER) {
        let _ = window.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETINA_MAC: Placement = Placement {
        scale: 2.0,
        origin: (0.0, 0.0),
        points: true,
    };

    const SECOND_SCREEN_WINDOWS: Placement = Placement {
        scale: 1.5,
        origin: (1920.0, 0.0),
        points: false,
    };

    #[test]
    fn mac_points_map_to_css_pixels_one_to_one() {
        let r = RETINA_MAC.to_local(Rect {
            x: 100.0,
            y: 50.0,
            width: 80.0,
            height: 20.0,
        });
        assert_eq!((r.x, r.y, r.width, r.height), (100.0, 50.0, 80.0, 20.0));
        assert_eq!(RETINA_MAC.to_native(100.0, 50.0), (100.0, 50.0));
    }

    #[test]
    fn windows_pixels_account_for_scale_and_monitor_offset() {
        // A button at physical (2070, 300) on a 150 % screen placed right of the main one.
        let r = SECOND_SCREEN_WINDOWS.to_local(Rect {
            x: 2070.0,
            y: 300.0,
            width: 150.0,
            height: 60.0,
        });
        assert_eq!((r.x, r.y, r.width, r.height), (100.0, 200.0, 100.0, 40.0));
        assert_eq!(
            SECOND_SCREEN_WINDOWS.to_native(100.0, 200.0),
            (2070.0, 300.0)
        );
    }

    #[test]
    fn conversions_round_trip() {
        for p in [RETINA_MAC, SECOND_SCREEN_WINDOWS] {
            let (nx, ny) = p.to_native(321.5, 87.25);
            let back = p.to_local(Rect {
                x: nx,
                y: ny,
                width: 0.0,
                height: 0.0,
            });
            assert!((back.x - 321.5).abs() < 1e-9 && (back.y - 87.25).abs() < 1e-9);
        }
    }
}
