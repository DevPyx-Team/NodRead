//! The menu bar (macOS) or notification area (Windows, Linux) icon.
//!
//! Left click opens the popover (`tray` window); right click, and every
//! click on Linux where click events are not available, opens a native menu.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Position, Size, Wry};

use std::sync::Mutex;

use crate::settings::Language;
use crate::shortcuts::{self, ShortcutAction};
use crate::state::{lock, state};
use crate::ui;

const ICON: &[u8] = include_bytes!("../icons/tray.png");
const TRAY_ID: &str = "nodread";

/// Menu labels in the system language (French or English).
struct Labels {
    open: &'static str,
    active: &'static str,
    recenter: &'static str,
    pick: &'static str,
    hide_elements: &'static str,
    recalibrate: &'static str,
    test: &'static str,
    quit: &'static str,
}

fn labels(language: Language) -> Labels {
    if language.is_french() {
        Labels {
            open: "Réglages…",
            active: "Actif",
            recenter: "Recentrer la tête",
            pick: "Choisir le bouton « suivant »…",
            hide_elements: "Masquer / afficher les éléments à l'écran",
            recalibrate: "Recalibrer…",
            test: "Page d'essai…",
            quit: "Quitter NodRead",
        }
    } else {
        Labels {
            open: "Settings…",
            active: "Active",
            recenter: "Recentre the head",
            pick: "Choose the “next” button…",
            hide_elements: "Hide / show on-screen elements",
            recalibrate: "Recalibrate…",
            test: "Test page…",
            quit: "Quit NodRead",
        }
    }
}

/// The native menu, in the interface language.
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let settings = state(app).settings();
    let l = labels(settings.display.language);
    let active = CheckMenuItem::with_id(
        app,
        "toggle",
        l.active,
        true,
        settings.enabled,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &active,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "recenter", l.recenter, true, None::<&str>)?,
            &MenuItem::with_id(app, "pick", l.pick, true, None::<&str>)?,
            &MenuItem::with_id(app, "hideElements", l.hide_elements, true, None::<&str>)?,
            &MenuItem::with_id(app, "recalibrate", l.recalibrate, true, None::<&str>)?,
            &MenuItem::with_id(app, "test", l.test, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "settings", l.open, true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", l.quit, true, None::<&str>)?,
        ],
    )?;
    *lock(&app.state::<TrayMenu>().active) = Some(active);
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TrayMenu {
        active: Mutex::new(None),
    });
    let menu = menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(ICON)?)
        .icon_as_template(true)
        .tooltip("NodRead")
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "linux"))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => shortcuts::run(app, ShortcutAction::Toggle),
            "recenter" => shortcuts::run(app, ShortcutAction::Recenter),
            "pick" => shortcuts::run(app, ShortcutAction::Pick),
            "hideElements" => shortcuts::run(app, ShortcutAction::HideElements),
            "recalibrate" => shortcuts::run(app, ShortcutAction::Recalibrate),
            "test" => {
                let _ = ui::show_test(app);
            }
            "settings" => ui::show_main(app, None),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray: &TrayIcon<Wry>, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let (position, size) = physical(rect.position, rect.size);
                ui::toggle_tray(tray.app_handle(), position, size);
            }
        })
        .build(app)?;
    Ok(())
}

fn physical(position: Position, size: Size) -> (PhysicalPosition<f64>, PhysicalSize<f64>) {
    let position = match position {
        Position::Physical(p) => PhysicalPosition::new(f64::from(p.x), f64::from(p.y)),
        Position::Logical(p) => PhysicalPosition::new(p.x, p.y),
    };
    let size = match size {
        Size::Physical(s) => PhysicalSize::new(f64::from(s.width), f64::from(s.height)),
        Size::Logical(s) => PhysicalSize::new(s.width, s.height),
    };
    (position, size)
}

/// Keeps a handle on the "Active" item to reflect the master switch.
struct TrayMenu {
    active: Mutex<Option<CheckMenuItem<Wry>>>,
}

/// Updates the "Active" check mark.
pub fn sync(app: &AppHandle, enabled: bool) {
    if let Some(menu) = app.try_state::<TrayMenu>()
        && let Some(active) = lock(&menu.active).as_ref()
    {
        let _ = active.set_checked(enabled);
    }
}

/// Rebuilds the native menu after a change of language.
pub fn relabel(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}
