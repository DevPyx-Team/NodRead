//! Desktop shell of NodRead: windows, tray icon, shortcuts, and the bridge
//! between the interface and the engine (`nodread-core`).
//!
//! - [`tracking`]: camera → head pose → gestures, on a background thread;
//! - [`actions`]: scrolling and page turns in the reading app;
//! - [`platform`]: what depends on the operating system;
//! - [`settings`] and [`state`]: what is configured and what is happening;
//! - [`ui`], [`tray`], [`picker`], [`shortcuts`]: windows and controls;
//! - [`commands`]: what the interface can call.

mod actions;
mod commands;
mod keys;
mod picker;
mod platform;
mod settings;
mod shortcuts;
mod sites;
mod state;
mod tracking;
mod tray;
mod ui;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use settings::{CloseAction, Settings};
use state::{AppState, state};

/// Side effects of a settings change (called by `AppState::update_settings`).
pub(crate) fn apply_settings(app: &AppHandle, before: &Settings, after: &Settings) {
    let camera_changed = before.camera.index != after.camera.index;
    let should_run = after.enabled && after.onboarding_done;
    let did_run = before.enabled && before.onboarding_done;
    if should_run != did_run || (should_run && camera_changed) {
        let app = app.clone();
        // Stopping waits for the camera thread: never do it on the UI thread.
        std::thread::spawn(move || {
            let s = state(&app);
            if should_run {
                s.tracking.start(&app);
            } else {
                s.tracking.stop();
            }
        });
    }
    if before.shortcuts != after.shortcuts {
        shortcuts::register(app, &after.shortcuts);
    }
    if before.enabled != after.enabled {
        tray::sync(app, after.enabled);
    }
    if before.display.language != after.display.language {
        tray::relabel(app);
    }
    ui::sync_overlay(app);
}

/// Builds and starts the application. Blocks until the app quits.
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            ui::show_main(app, None);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle();
            let settings = settings::load(handle);
            app.manage(AppState::new(handle, settings.clone()));
            ui::create_overlay(handle)?;
            tray::create(handle)?;
            shortcuts::register(handle, &settings.shortcuts);
            if settings.enabled && settings.onboarding_done {
                state(handle).tracking.start(handle);
            }
            ui::show_main(handle, (!settings.onboarding_done).then_some("welcome"));
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window: keep NodRead running in the menu
            // bar, quit, or ask, as set in Display.
            if window.label() == ui::MAIN
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                match state(window.app_handle()).settings().close_action {
                    CloseAction::Background => {
                        let _ = window.hide();
                    }
                    CloseAction::Quit => window.app_handle().exit(0),
                    CloseAction::Ask => {
                        let _ = window.emit("close-asked", ());
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::update_settings,
            commands::run_shortcut,
            commands::start_tracking,
            commands::start_calibration,
            commands::cancel_calibration,
            commands::want_face_points,
            commands::set_page_end,
            commands::list_cameras,
            commands::list_running_apps,
            commands::add_app,
            commands::start_picker,
            commands::picker_commit,
            commands::picker_cancel,
            commands::request_accessibility,
            commands::check_permissions,
            commands::open_system_settings,
            commands::open_project_page,
            commands::show_window,
            commands::hide_window,
            commands::fit_tray,
            commands::overlay_needs_mouse,
            commands::overlay_hit_areas,
            commands::overlay_dragging,
            commands::reset_settings,
            commands::undo_reset,
            commands::finish_onboarding,
            commands::uninstall,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start NodRead");

    app.run(|app, event| match event {
        RunEvent::Exit => {
            // The process ends right after: the system releases the camera.
            state(app).tracking.signal_stop();
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => ui::show_main(app, None),
        _ => {}
    });
}
