//! Commands called by the interface with `invoke("name", { ... })`.
//!
//! They stay thin: the logic lives in the other modules. Errors are returned
//! as short codes (`chooseApp`, `noElement`...) the interface translates.

use nodread_core::gestures::PageAction;
use nodread_core::vision::{CameraInfo, list_cameras as query_cameras};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use crate::picker::{self, PickKind};
use crate::platform::{self, AppInfo, Permission};
use crate::settings::{self, AppProfile, Settings};
use crate::shortcuts::{self, ShortcutAction};
use crate::state::{Status, lock, state};
use crate::tracking::Command;
use crate::ui;

/// Where the project lives; used by the About page.
pub const REPOSITORY_URL: &str = "https://github.com/DevPyx-Team/NodRead";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppDetails {
    version: &'static str,
    core_version: &'static str,
    platform: &'static str,
    /// Designating buttons on screen is available.
    buttons_supported: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialState {
    settings: Settings,
    status: Status,
    app: AppDetails,
}

/// Everything a window needs when it opens.
#[tauri::command]
pub fn get_state(app: AppHandle) -> InitialState {
    let s = state(&app);
    InitialState {
        settings: s.settings(),
        status: s.status(),
        app: AppDetails {
            version: env!("CARGO_PKG_VERSION"),
            core_version: nodread_core::version(),
            platform: std::env::consts::OS,
            buttons_supported: !cfg!(target_os = "linux"),
        },
    }
}

/// Applies a partial settings update (any subset of the settings object).
#[tauri::command]
pub fn update_settings(app: AppHandle, patch: Value) -> Result<Settings, String> {
    let s = state(&app);
    let next = s.settings().patched(&patch)?;
    Ok(s.replace_settings(&app, next))
}

#[tauri::command]
pub fn run_shortcut(app: AppHandle, action: ShortcutAction) {
    shortcuts::run(&app, action);
}

/// Starts the camera now (asks for the permission the first time).
#[tauri::command]
pub fn start_tracking(app: AppHandle) {
    let s = state(&app);
    if !s.tracking.is_running() {
        s.tracking.start(&app);
    }
}

#[tauri::command]
pub fn start_calibration(app: AppHandle) {
    shortcuts::start_calibration(&app);
}

#[tauri::command]
pub fn cancel_calibration(app: AppHandle) {
    state(&app).tracking.send(Command::CancelCalibration);
}

/// Whether the calling window wants the face points in `pose` events.
#[tauri::command]
pub fn want_face_points(app: AppHandle, window: WebviewWindow, wanted: bool) {
    let s = state(&app);
    let mut set = lock(&s.points_wanted);
    if wanted {
        set.insert(window.label().to_string());
    } else {
        set.remove(window.label());
    }
}

/// The test page reports whether it is scrolled to the bottom.
#[tauri::command]
pub fn set_page_end(app: AppHandle, at_end: bool) {
    state(&app)
        .page_end
        .store(at_end, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
pub async fn list_cameras() -> Vec<CameraInfo> {
    tauri::async_runtime::spawn_blocking(|| query_cameras().unwrap_or_default())
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn list_running_apps() -> Vec<AppInfo> {
    tauri::async_runtime::spawn_blocking(platform::running_apps)
        .await
        .unwrap_or_default()
}

/// Adds a profile for an app (no-op if it already has one).
#[tauri::command]
pub fn add_app(app: AppHandle, id: String, name: String) -> Settings {
    state(&app).update_settings(&app, |s| {
        if s.app(&id).is_none() {
            s.apps.push(AppProfile {
                id,
                name,
                ..AppProfile::default()
            });
        }
    })
}

/// Opens the button picker for an app's profile (or the app in front).
#[tauri::command]
pub async fn start_picker(
    app: AppHandle,
    app_id: Option<String>,
    action: PageAction,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let target = match app_id {
            // A website: the browser it was last seen in (the reading app).
            Some(id) if id.starts_with(crate::sites::SITE_PREFIX) => {
                state(&app).status().reading_app
            }
            Some(id) => Some(
                platform::running_apps()
                    .into_iter()
                    .find(|a| a.id == id)
                    .ok_or("appNotRunning")?,
            ),
            None => None,
        };
        picker::start(&app, target, action)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn picker_commit(
    app: AppHandle,
    kind: PickKind,
    action: PageAction,
    x: f64,
    y: f64,
) -> Result<(), String> {
    picker::commit(&app, kind, action, x, y)
}

#[tauri::command]
pub fn picker_cancel(app: AppHandle) {
    picker::cancel(&app);
}

/// Asks macOS for the accessibility permission (shows the system prompt).
/// If it is not granted, an entry left by an earlier build is forgotten
/// first, so that the prompt adds one matching this build.
#[tauri::command]
pub fn request_accessibility(app: AppHandle) -> Permission {
    #[cfg(target_os = "macos")]
    if platform::accessibility_permission(false) != Permission::Granted {
        platform::reset_permission("Accessibility", &app.config().identifier);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    platform::accessibility_permission(true)
}

/// Current permission states, checked now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    camera: Permission,
    accessibility: Permission,
}

/// The result is also stored in the shared status, so that every window sees
/// it and later status events do not bring back an outdated value.
#[tauri::command]
pub fn check_permissions(app: AppHandle) -> Permissions {
    let camera = platform::camera_permission();
    let accessibility = platform::accessibility_permission(false);
    state(&app).update_status(&app, |st| {
        st.accessibility = accessibility;
        // Only a decided answer: elsewhere "not needed" would fight with the
        // "granted" set by the running camera.
        if matches!(camera, Permission::Granted | Permission::Denied) {
            st.camera_permission = camera;
        }
    });
    Permissions {
        camera,
        accessibility,
    }
}

/// Opens the system settings page for a permission.
#[tauri::command]
pub fn open_system_settings(app: AppHandle, permission: String) -> Result<(), String> {
    let url = if cfg!(target_os = "macos") {
        match permission.as_str() {
            "camera" => "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera",
            _ => "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        }
    } else if cfg!(windows) {
        "ms-settings:privacy-webcam"
    } else {
        return Err("unsupported".into());
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Opens one of the project's pages: `source`, `issues` or `ideas`.
#[tauri::command]
pub fn open_project_page(app: AppHandle, page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "issues" => format!("{REPOSITORY_URL}/issues/new?labels=bug"),
        // Discussions may be off on the repository: ideas are issues too.
        "ideas" => format!("{REPOSITORY_URL}/issues/new?labels=enhancement"),
        _ => REPOSITORY_URL.to_string(),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn show_window(app: AppHandle, name: String, page: Option<String>) -> Result<(), String> {
    match name.as_str() {
        "main" => ui::show_main(&app, page.as_deref()),
        "test" => ui::show_test(&app).map_err(|e| e.to_string())?,
        other => return Err(format!("unknown window {other}")),
    }
    Ok(())
}

/// The overlay shows a dialog the user must be able to click.
#[tauri::command]
pub fn overlay_needs_mouse(app: AppHandle, needed: bool) {
    state(&app)
        .overlay_needs_mouse
        .store(needed, std::sync::atomic::Ordering::Relaxed);
    ui::sync_overlay(&app);
}

/// The menu bar popover's content height changed (logical pixels).
#[tauri::command]
pub fn fit_tray(app: AppHandle, height: f64) {
    ui::fit_tray(&app, height);
}

#[tauri::command]
pub fn hide_window(window: WebviewWindow) {
    let _ = window.hide();
}

/// Where the overlay's elements are (window coordinates, CSS pixels): the
/// overlay takes the mouse only over them, so they can be moved at any time.
#[tauri::command]
pub fn overlay_hit_areas(areas: Vec<ui::HitArea>) {
    ui::set_hit_areas(areas);
}

/// An overlay element is being dragged: the overlay keeps the mouse until it
/// is dropped, even if the pointer moves faster than the element.
#[tauri::command]
pub fn overlay_dragging(dragging: bool) {
    ui::set_dragging(dragging);
}

/// Back to the original settings, calibration included. Can be undone.
#[tauri::command]
pub fn reset_settings(app: AppHandle) -> Settings {
    let s = state(&app);
    *lock(&s.before_reset) = Some(s.settings());
    s.replace_settings(
        &app,
        Settings {
            onboarding_done: true,
            ..Settings::default()
        },
    )
}

#[tauri::command]
pub fn undo_reset(app: AppHandle) -> Option<Settings> {
    let s = state(&app);
    let previous = lock(&s.before_reset).take()?;
    Some(s.replace_settings(&app, previous))
}

#[tauri::command]
pub fn finish_onboarding(app: AppHandle) {
    let s = state(&app);
    s.update_settings(&app, |st| st.onboarding_done = true);
    if s.settings().enabled && !s.tracking.is_running() {
        s.tracking.start(&app);
    }
}

/// Uninstalls NodRead: moves the app to the Trash (or starts the platform
/// uninstaller), then erases the settings and quits. Returns `notRemoved`
/// when the app could not be moved (nothing is erased then), `manual` when
/// the app must be removed by hand (the settings are erased).
#[tauri::command]
pub async fn uninstall(app: AppHandle) -> Result<String, String> {
    // Stopping waits for the camera thread: keep it off the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        state(&app).tracking.stop();
        let outcome = remove_application()?;
        if outcome != "notRemoved" {
            settings::erase(&app);
        }
        // macOS: forget the camera and accessibility permissions too, so a
        // later install starts clean.
        #[cfg(target_os = "macos")]
        if outcome == "done" {
            platform::reset_permission("All", &app.config().identifier);
        }
        if outcome == "done" {
            app.exit(0);
        }
        Ok(outcome)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// macOS: moves NodRead.app to the Trash. Fails when NodRead was launched
/// from its disk image (read-only).
#[cfg(target_os = "macos")]
fn remove_application() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // .../NodRead.app/Contents/MacOS/nodread
    let bundle = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("notBundled")?;
    Ok(match crate::platform::move_to_trash(bundle) {
        Ok(()) => "done",
        Err(_) => "notRemoved",
    }
    .into())
}

/// Windows: starts the uninstaller installed next to NodRead.
#[cfg(windows)]
fn remove_application() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let uninstaller = exe.with_file_name("uninstall.exe");
    if !uninstaller.exists() {
        return Ok("manual".into());
    }
    std::process::Command::new(uninstaller)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok("done".into())
}

/// Linux: deletes the AppImage; packages are removed with the package manager.
#[cfg(target_os = "linux")]
fn remove_application() -> Result<String, String> {
    match std::env::var("APPIMAGE") {
        Ok(image) => {
            std::fs::remove_file(image).map_err(|e| e.to_string())?;
            Ok("done".into())
        }
        Err(_) => Ok("manual".into()),
    }
}
