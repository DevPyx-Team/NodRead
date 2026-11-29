//! Linux: X11 (EWMH) for applications. Designating a button (AT-SPI) is not
//! supported yet; per-app keyboard shortcuts and positions work. On Wayland,
//! the foreground application cannot be known: the default profile applies.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

use super::{AppInfo, ElementDescriptor, ElementInfo, Permission, PressError, Rect};

struct X11 {
    conn: RustConnection,
    root: Window,
}

impl X11 {
    fn connect() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        Some(Self { conn, root })
    }

    fn atom(&self, name: &str) -> Option<u32> {
        Some(
            self.conn
                .intern_atom(false, name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
    }

    fn windows_property(&self, window: Window, name: &str) -> Vec<Window> {
        let Some(atom) = self.atom(name) else {
            return Vec::new();
        };
        self.conn
            .get_property(false, window, atom, AtomEnum::WINDOW, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn pid(&self, window: Window) -> Option<i32> {
        let atom = self.atom("_NET_WM_PID")?;
        let reply = self
            .conn
            .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        reply.value32()?.next().map(|p| p as i32)
    }

    /// WM_CLASS holds "instance\0class\0"; the class names the application.
    fn class(&self, window: Window) -> Option<String> {
        let reply = self
            .conn
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()?
            .reply()
            .ok()?;
        let text = String::from_utf8_lossy(&reply.value).to_string();
        text.split('\0')
            .rfind(|s| !s.is_empty())
            .map(str::to_string)
    }

    fn app(&self, window: Window) -> Option<AppInfo> {
        let class = self.class(window)?;
        Some(AppInfo {
            id: class.to_lowercase(),
            name: class,
            pid: self.pid(window).unwrap_or(0),
        })
    }
}

pub fn frontmost_app() -> Option<AppInfo> {
    let x = X11::connect()?;
    let window = *x.windows_property(x.root, "_NET_ACTIVE_WINDOW").first()?;
    x.app(window)
}

pub fn running_apps() -> Vec<AppInfo> {
    let Some(x) = X11::connect() else {
        return Vec::new();
    };
    let own = std::process::id() as i32;
    let mut apps: Vec<AppInfo> = x
        .windows_property(x.root, "_NET_CLIENT_LIST")
        .into_iter()
        .filter_map(|w| x.app(w))
        .filter(|a| a.pid != own)
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.id == b.id);
    apps
}

pub fn activate_app(pid: i32) -> bool {
    let Some(x) = X11::connect() else {
        return false;
    };
    let Some(active) = x.atom("_NET_ACTIVE_WINDOW") else {
        return false;
    };
    let Some(window) = x
        .windows_property(x.root, "_NET_CLIENT_LIST")
        .into_iter()
        .find(|w| x.pid(*w) == Some(pid))
    else {
        return false;
    };
    let event = ClientMessageEvent::new(32, window, active, [1, 0, 0, 0, 0]);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    x.conn.send_event(false, x.root, mask, event).is_ok() && x.conn.flush().is_ok()
}

pub fn camera_permission() -> Permission {
    Permission::NotNeeded
}

pub fn accessibility_permission(_prompt: bool) -> Permission {
    Permission::NotNeeded
}

/// Pixel scrolling is not available: the caller falls back to wheel steps.
pub fn scroll_pixels(_dy: i32) -> Result<(), String> {
    Err("unsupported".into())
}

/// Where the pointer is, in pixels (X11 only).
pub fn pointer_location() -> Option<(f64, f64)> {
    let x = X11::connect()?;
    let reply = x.conn.query_pointer(x.root).ok()?.reply().ok()?;
    Some((f64::from(reply.root_x), f64::from(reply.root_y)))
}

pub fn screen_locked() -> bool {
    false
}

/// Not supported on Linux (no accessibility queries yet).
pub fn web_page_url(_pid: i32) -> Option<String> {
    None
}

/// Not supported on Linux (no accessibility queries yet).
pub fn web_page_top(_pid: i32, _x: f64, _y: f64) -> Option<f64> {
    None
}

pub fn scrolled_to_end(_pid: i32, _x: f64, _y: f64) -> Option<bool> {
    None
}

pub fn prepare_app(_pid: i32) {}

pub fn element_at(_pid: i32, _x: f64, _y: f64) -> Option<ElementInfo> {
    None
}

pub fn press_element(_pid: i32, _target: &ElementDescriptor) -> Result<Rect, PressError> {
    Err(PressError::Unsupported)
}
