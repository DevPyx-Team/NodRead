//! Windows: Win32 for applications, scrolling and the lock screen, UI
//! Automation to find and press buttons.
//!
//! Calling the Win32 API requires `unsafe`; each block states why it is
//! sound. This is the only place where NodRead talks to Windows directly.
#![allow(unsafe_code)]

use std::path::Path;
use std::time::{Duration, Instant};

use uiautomation::core::{UIAutomation, UIElement};
use uiautomation::patterns::{UIInvokePattern, UIScrollPattern};
use uiautomation::types::{Handle, Point};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetCursorPos, GetForegroundWindow, GetWindow, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
};
use windows::core::{BOOL, PWSTR};

use super::{AppInfo, ElementDescriptor, ElementInfo, Permission, PressError, Rect};

// ------------------------------------------------------------------ apps

fn process_path(pid: u32) -> Option<String> {
    // SAFETY: plain Win32 calls; the handle is closed before returning.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        Some(String::from_utf16_lossy(&buffer[..len as usize]))
    }
}

fn window_app(hwnd: HWND) -> Option<AppInfo> {
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let path = process_path(pid)?;
    let stem = Path::new(&path).file_stem()?.to_string_lossy().to_string();
    let mut name = stem.clone();
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    Some(AppInfo {
        id: stem.to_lowercase(),
        name,
        pid: pid as i32,
    })
}

/// The application that owns the foreground window.
pub fn frontmost_app() -> Option<AppInfo> {
    // SAFETY: no arguments; may return a null handle.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    window_app(hwnd)
}

unsafe extern "system" fn collect_window(hwnd: HWND, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the `Vec<HWND>` passed by `running_apps`.
    let windows = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    let titled = unsafe { GetWindowTextLengthW(hwnd) } > 0;
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
    if visible && titled && !owned {
        windows.push(hwnd);
    }
    true.into()
}

/// Applications with a visible top-level window, NodRead excluded.
pub fn running_apps() -> Vec<AppInfo> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call, while `windows` lives.
    let _ = unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut windows as *mut _ as isize),
        )
    };
    let own = std::process::id() as i32;
    let mut apps: Vec<AppInfo> = windows
        .into_iter()
        .filter_map(window_app)
        .filter(|a| a.pid != own)
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.id == b.id);
    apps
}

/// Brings the first window of `pid` to the front.
pub fn activate_app(pid: i32) -> bool {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: as in `running_apps`.
    let _ = unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut windows as *mut _ as isize),
        )
    };
    windows.into_iter().any(|hwnd| {
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
        owner as i32 == pid && unsafe { SetForegroundWindow(hwnd).as_bool() }
    })
}

// ------------------------------------------------------------ permissions

/// Windows asks for camera access itself; nothing to check beforehand.
pub fn camera_permission() -> Permission {
    Permission::NotNeeded
}

/// Controlling other apps needs no permission on Windows.
pub fn accessibility_permission(_prompt: bool) -> Permission {
    Permission::NotNeeded
}

// ------------------------------------------------------------ scrolling

/// Scrolls the window under the pointer by about `dy` pixels (positive:
/// down). One wheel notch (120 units) is roughly 100 pixels.
pub fn scroll_pixels(dy: i32) -> Result<(), String> {
    if dy == 0 {
        return Ok(());
    }
    let delta = -(dy as f64 * 1.2).round() as i32;
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                ..Default::default()
            },
        },
    };
    // SAFETY: one well-formed INPUT structure.
    let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    if sent == 1 {
        Ok(())
    } else {
        Err("SendInput failed".into())
    }
}

/// Where the pointer is, in physical pixels.
pub fn pointer_location() -> Option<(f64, f64)> {
    let mut point = POINT::default();
    // SAFETY: `point` is a valid out pointer.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some((f64::from(point.x), f64::from(point.y)))
}

// ------------------------------------------------------------ screen lock

/// The input desktop cannot be opened while the lock screen is shown.
pub fn screen_locked() -> bool {
    // SAFETY: the desktop handle is closed right away.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

// --------------------------------------------------------- accessibility

fn descriptor(element: &UIElement) -> ElementDescriptor {
    let name = element.get_name().unwrap_or_default();
    ElementDescriptor {
        role: element
            .get_control_type()
            .map(|t| format!("{t:?}"))
            .unwrap_or_default(),
        title: name.clone(),
        description: element.get_classname().unwrap_or_default(),
        identifier: element.get_automation_id().unwrap_or_default(),
        dom_id: String::new(),
        label: name,
        dom_classes: String::new(),
    }
}

fn frame(element: &UIElement) -> Option<Rect> {
    let r = element.get_bounding_rectangle().ok()?;
    Some(Rect {
        x: f64::from(r.get_left()),
        y: f64::from(r.get_top()),
        width: f64::from(r.get_width()),
        height: f64::from(r.get_height()),
    })
}

fn invokable(element: &UIElement) -> bool {
    element.get_pattern::<UIInvokePattern>().is_ok()
}

/// The element of `pid` under the screen point (`x`, `y`), in physical
/// pixels. The caller makes sure its own windows let the pointer through.
pub fn element_at(pid: i32, x: f64, y: f64) -> Option<ElementInfo> {
    let automation = UIAutomation::new().ok()?;
    let mut element = automation
        .element_from_point(Point::new(x as i32, y as i32))
        .ok()?;
    if element.get_process_id().ok()? as i32 != pid {
        return None;
    }
    let walker = automation.get_control_view_walker().ok()?;
    for _ in 0..6 {
        if invokable(&element) {
            break;
        }
        match walker.get_parent(&element) {
            Ok(parent) => element = parent,
            Err(_) => break,
        }
    }
    Some(ElementInfo {
        descriptor: descriptor(&element),
        frame: frame(&element)?,
    })
}

/// Not read on Windows yet: browsers keep one profile for every site.
pub fn web_page_url(_pid: i32) -> Option<String> {
    None
}

/// Web pages are handled through UI Automation's scroll pattern
/// ([`scrolled_to_end`]), which browsers support on Windows.
pub fn web_page_top(_pid: i32, _x: f64, _y: f64) -> Option<f64> {
    None
}

/// Whether the scrollable element under the screen point (`x`, `y`) is
/// scrolled to the bottom. `None` when it cannot be told.
pub fn scrolled_to_end(pid: i32, x: f64, y: f64) -> Option<bool> {
    let automation = UIAutomation::new().ok()?;
    let mut element = automation
        .element_from_point(Point::new(x as i32, y as i32))
        .ok()?;
    if element.get_process_id().ok()? as i32 != pid {
        return None;
    }
    let walker = automation.get_control_view_walker().ok()?;
    for _ in 0..12 {
        if let Ok(pattern) = element.get_pattern::<UIScrollPattern>()
            && pattern.is_vertically_scrollable().unwrap_or(false)
        {
            return pattern
                .get_vertical_scroll_percent()
                .ok()
                .map(|p| p >= 99.5);
        }
        element = walker.get_parent(&element).ok()?;
    }
    None
}

/// UI Automation needs no preparation.
pub fn prepare_app(_pid: i32) {}

/// Finds the element matching `target` in the foreground window and invokes it.
pub fn press_element(pid: i32, target: &ElementDescriptor) -> Result<Rect, PressError> {
    let automation = UIAutomation::new().map_err(|_| PressError::NotFound)?;
    // SAFETY: no arguments.
    let hwnd = unsafe { GetForegroundWindow() };
    let root = automation
        .element_from_handle(Handle::from(hwnd.0 as isize))
        .map_err(|_| PressError::NotFound)?;
    if root.get_process_id().map_or(true, |p| p as i32 != pid) {
        return Err(PressError::NotFound);
    }
    let walker = automation
        .get_control_view_walker()
        .map_err(|_| PressError::NotFound)?;

    const MAX_NODES: usize = 20_000;
    const MAX_TIME: Duration = Duration::from_millis(1500);
    let started = Instant::now();
    let mut queue = std::collections::VecDeque::from([root]);
    let mut visited = 0;
    let mut best: Option<(u32, UIElement)> = None;
    while let Some(element) = queue.pop_front() {
        visited += 1;
        if visited > MAX_NODES || started.elapsed() > MAX_TIME {
            break;
        }
        let score = target.score(&descriptor(&element));
        if score >= ElementDescriptor::MIN_MATCH && best.as_ref().is_none_or(|(s, _)| score > *s) {
            let strong = score >= 100;
            best = Some((score, element.clone()));
            if strong {
                break;
            }
        }
        let mut child = walker.get_first_child(&element).ok();
        while let Some(c) = child {
            child = walker.get_next_sibling(&c).ok();
            queue.push_back(c);
        }
    }

    let (_, element) = best.ok_or(PressError::NotFound)?;
    let rect = frame(&element).unwrap_or_default();
    match element.get_pattern::<UIInvokePattern>() {
        Ok(pattern) if pattern.invoke().is_ok() => Ok(rect),
        _ => Err(PressError::NotPressable(rect)),
    }
}
