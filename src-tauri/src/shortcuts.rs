//! NodRead's keyboard shortcuts (activate, recentre, choose the button...)
//! and the actions they trigger, shared with the tray menu and the
//! interface.

use nodread_core::gestures::PageAction;
use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Shortcuts;
use crate::state::state;
use crate::tracking::Command;
use crate::{picker, ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    Toggle,
    Recenter,
    Pick,
    HideElements,
    Recalibrate,
    Settings,
    /// Only from the menus: quits NodRead.
    Quit,
}

/// Registers the shortcuts system-wide, or none when they should only work
/// while NodRead is in front (the windows then handle the keys themselves).
pub fn register(app: &AppHandle, shortcuts: &Shortcuts) {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    if !shortcuts.global {
        return;
    }
    let entries = [
        (&shortcuts.toggle, ShortcutAction::Toggle),
        (&shortcuts.recenter, ShortcutAction::Recenter),
        (&shortcuts.pick, ShortcutAction::Pick),
        (&shortcuts.hide_elements, ShortcutAction::HideElements),
        (&shortcuts.recalibrate, ShortcutAction::Recalibrate),
        (&shortcuts.settings, ShortcutAction::Settings),
    ];
    for (keys, action) in entries {
        if keys.trim().is_empty() {
            continue;
        }
        let result = manager.on_shortcut(keys.as_str(), move |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                run(app, action);
            }
        });
        if let Err(error) = result {
            eprintln!("NodRead: shortcut {keys} unavailable: {error}");
        }
    }
}

/// Performs a shortcut action.
pub fn run(app: &AppHandle, action: ShortcutAction) {
    let s = state(app);
    match action {
        ShortcutAction::Toggle => {
            s.update_settings(app, |st| st.enabled = !st.enabled);
        }
        ShortcutAction::Recenter => {
            s.tracking.send(Command::Recenter);
        }
        ShortcutAction::Pick => {
            // Accessibility calls can take a moment: keep them off the UI thread.
            let app = app.clone();
            std::thread::spawn(move || {
                if let Err(error) = picker::start(&app, None, PageAction::Next) {
                    eprintln!("NodRead: picker: {error}");
                }
            });
        }
        ShortcutAction::HideElements => toggle_elements(app),
        ShortcutAction::Recalibrate => start_calibration(app),
        ShortcutAction::Settings => ui::show_main(app, None),
        ShortcutAction::Quit => app.exit(0),
    }
}

/// Hides every on-screen element, or shows them again (see
/// [`crate::settings::DisplaySettings::toggle_elements`]).
pub fn toggle_elements(app: &AppHandle) {
    state(app).update_settings(app, |s| s.display.toggle_elements());
}

/// Starts a guided calibration, turning NodRead on if needed.
pub fn start_calibration(app: &AppHandle) {
    let s = state(app);
    if !s.settings().enabled {
        s.update_settings(app, |st| st.enabled = true);
    }
    if !s.tracking.is_running() {
        s.tracking.start(app);
    }
    s.tracking.send(Command::Calibrate);
}
