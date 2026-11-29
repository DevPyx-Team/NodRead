//! macOS: AppKit for applications, Core Graphics for scrolling, and the
//! Accessibility API (AXUIElement) to find and press buttons.
//!
//! Calling these C and Objective-C APIs requires `unsafe`; each block states
//! why it is sound. This is the only place where NodRead talks to macOS
//! directly.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::time::{Duration, Instant};

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFRelease, CFRetain, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::event::{CGEvent, CGEventTapLocation, ScrollEventUnit};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2::msg_send;
use objc2::runtime::AnyClass;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
    NSWorkspace,
};
use objc2_foundation::NSString;

use super::{AppInfo, ElementDescriptor, ElementInfo, Permission, PressError, Rect};

// ------------------------------------------------------------------ apps

fn app_info(app: &NSRunningApplication) -> Option<AppInfo> {
    let pid = app.processIdentifier();
    let name = app
        .localizedName()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let id = app
        .bundleIdentifier()
        .map(|b| b.to_string())
        .unwrap_or_else(|| name.clone());
    (!id.is_empty()).then_some(AppInfo { id, name, pid })
}

/// The application that has the keyboard focus.
pub fn frontmost_app() -> Option<AppInfo> {
    let workspace = NSWorkspace::sharedWorkspace();
    let app = workspace.frontmostApplication()?;
    app_info(&app)
}

/// Applications with a window in the Dock, NodRead excluded.
pub fn running_apps() -> Vec<AppInfo> {
    let own = std::process::id() as i32;
    let workspace = NSWorkspace::sharedWorkspace();
    let mut apps: Vec<AppInfo> = workspace
        .runningApplications()
        .iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter_map(|app| app_info(&app))
        .filter(|app| app.pid != own)
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.id == b.id);
    apps
}

/// Brings an application to the front.
pub fn activate_app(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::empty()))
}

// ------------------------------------------------------------ permissions

/// Camera access as decided by the user in the system settings.
pub fn camera_permission() -> Permission {
    let Some(class) = AnyClass::get(c"AVCaptureDevice") else {
        return Permission::Unknown;
    };
    let media_type = NSString::from_str("vide"); // AVMediaTypeVideo
    // SAFETY: documented class method taking an NSString, returning an NSInteger.
    let status: isize = unsafe { msg_send![class, authorizationStatusForMediaType: &*media_type] };
    match status {
        3 => Permission::Granted,
        1 | 2 => Permission::Denied,
        _ => Permission::Unknown,
    }
}

/// Whether NodRead may control other apps. With `prompt`, macOS shows its
/// permission dialog (once) if not yet granted.
pub fn accessibility_permission(prompt: bool) -> Permission {
    let key = CFString::from_static_string("AXTrustedCheckOptionPrompt");
    let options =
        CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::from(prompt).as_CFType())]);
    // SAFETY: the dictionary outlives the call.
    let trusted = unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) };
    if trusted {
        Permission::Granted
    } else {
        Permission::Denied
    }
}

/// Lets a window float above full-screen apps and follow the user across
/// Spaces (`ns_window` is an `NSWindow*`). Must be called on the main thread.
pub fn float_over_fullscreen(ns_window: *mut c_void) {
    if ns_window.is_null() {
        return;
    }
    // NSWindowCollectionBehaviorCanJoinAllSpaces | FullScreenAuxiliary | Stationary.
    let behavior: usize = (1 << 0) | (1 << 8) | (1 << 4);
    // NSStatusWindowLevel: above regular and floating windows.
    let level: isize = 25;
    let window = ns_window.cast::<objc2::runtime::AnyObject>();
    // SAFETY: Tauri hands us a valid NSWindow; both setters take plain integers.
    unsafe {
        let _: () = msg_send![window, setCollectionBehavior: behavior];
        let _: () = msg_send![window, setLevel: level];
    }
}

// ------------------------------------------------------------ scrolling

/// Scrolls the window under the pointer by `dy` pixels (positive: down).
pub fn scroll_pixels(dy: i32) -> Result<(), String> {
    if dy == 0 {
        return Ok(());
    }
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|()| "no event source".to_string())?;
    // A positive wheel value moves the content down (scrolls up).
    let event = CGEvent::new_scroll_event(source, ScrollEventUnit::PIXEL, 1, -dy, 0, 0)
        .map_err(|()| "cannot create scroll event".to_string())?;
    event.post(CGEventTapLocation::HID);
    Ok(())
}

/// Where the pointer is, in screen points (origin top left).
pub fn pointer_location() -> Option<(f64, f64)> {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()?;
    let event = CGEvent::new(source).ok()?;
    let p = event.location();
    Some((p.x, p.y))
}

// ------------------------------------------------------------ screen lock

/// Whether the session's screen is locked.
pub fn screen_locked() -> bool {
    // SAFETY: returns a +1 dictionary (or null) that we take ownership of.
    let dict = unsafe { CGSessionCopyCurrentDictionary() };
    if dict.is_null() {
        return false;
    }
    let dict: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_create_rule(dict) };
    dict.find(CFString::from_static_string("CGSSessionScreenIsLocked"))
        .and_then(|v| v.downcast::<CFBoolean>())
        .is_some_and(bool::from)
}

// --------------------------------------------------------- accessibility

type AXUIElementRef = CFTypeRef;
type AXError = i32;
const AX_SUCCESS: AXError = 0;
const AX_VALUE_CG_POINT: u32 = 1;
const AX_VALUE_CG_SIZE: u32 = 2;
const AX_VALUE_CG_RECT: u32 = 3;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyElementAtPosition(
        app: AXUIElementRef,
        x: f32,
        y: f32,
        element: *mut AXUIElementRef,
    ) -> AXError;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    fn AXUIElementCopyActionNames(element: AXUIElementRef, names: *mut CFArrayRef) -> AXError;
    fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> AXError;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> AXError;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        parameter: CFTypeRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

/// An owned AXUIElement (released on drop).
struct Element(AXUIElementRef);

// SAFETY: AXUIElement references are CoreFoundation objects, usable from any thread.
unsafe impl Send for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: we own one reference.
        unsafe { CFRelease(self.0) };
    }
}

impl Clone for Element {
    fn clone(&self) -> Self {
        // SAFETY: valid reference; the clone owns a new one.
        unsafe { CFRetain(self.0) };
        Self(self.0)
    }
}

impl Element {
    fn application(pid: i32) -> Option<Self> {
        // SAFETY: returns a +1 reference or null.
        let app = unsafe { AXUIElementCreateApplication(pid) };
        if app.is_null() {
            return None;
        }
        let app = Self(app);
        // Bound every call: an unresponsive app must not freeze NodRead.
        unsafe { AXUIElementSetMessagingTimeout(app.0, 0.5) };
        // Browsers and Electron apps only expose web content when asked:
        // Chrome and Safari listen to AXEnhancedUserInterface, Electron to
        // AXManualAccessibility (the same flags screen readers set).
        for flag in ["AXEnhancedUserInterface", "AXManualAccessibility"] {
            let flag = CFString::from_static_string(flag);
            // SAFETY: valid element, attribute name and CFBoolean value.
            unsafe {
                AXUIElementSetAttributeValue(
                    app.0,
                    flag.as_concrete_TypeRef(),
                    CFBoolean::true_value().as_CFTypeRef(),
                )
            };
        }
        Some(app)
    }

    fn attribute(&self, name: &'static str) -> Option<CFType> {
        let name = CFString::from_static_string(name);
        let mut value: CFTypeRef = std::ptr::null();
        // SAFETY: on success `value` holds a +1 reference we take over.
        let err = unsafe {
            AXUIElementCopyAttributeValue(self.0, name.as_concrete_TypeRef(), &mut value)
        };
        (err == AX_SUCCESS && !value.is_null())
            .then(|| unsafe { CFType::wrap_under_create_rule(value) })
    }

    fn parameterized(&self, name: &'static str, parameter: &CFType) -> Option<CFType> {
        let name = CFString::from_static_string(name);
        let mut value: CFTypeRef = std::ptr::null();
        // SAFETY: on success `value` holds a +1 reference we take over.
        let err = unsafe {
            AXUIElementCopyParameterizedAttributeValue(
                self.0,
                name.as_concrete_TypeRef(),
                parameter.as_CFTypeRef(),
                &mut value,
            )
        };
        (err == AX_SUCCESS && !value.is_null())
            .then(|| unsafe { CFType::wrap_under_create_rule(value) })
    }

    fn string(&self, name: &'static str) -> String {
        self.attribute(name)
            .and_then(|v| v.downcast::<CFString>())
            .map(|s| s.to_string())
            .unwrap_or_default()
    }

    fn element(&self, name: &'static str) -> Option<Element> {
        let value = self.attribute(name)?;
        let raw = value.as_CFTypeRef();
        // SAFETY: AX attributes holding an element return an AXUIElement.
        unsafe { CFRetain(raw) };
        Some(Element(raw))
    }

    fn children(&self) -> Vec<Element> {
        let Some(value) = self.attribute("AXChildren") else {
            return Vec::new();
        };
        let Some(array) = value.downcast::<CFArray>() else {
            return Vec::new();
        };
        array
            .iter()
            .map(|item| {
                let raw = *item as CFTypeRef;
                // SAFETY: the array holds AXUIElements; keep our own reference.
                unsafe { CFRetain(raw) };
                Element(raw)
            })
            .collect()
    }

    fn actions(&self) -> Vec<String> {
        let mut names: CFArrayRef = std::ptr::null();
        // SAFETY: on success we own the returned array.
        let err = unsafe { AXUIElementCopyActionNames(self.0, &mut names) };
        if err != AX_SUCCESS || names.is_null() {
            return Vec::new();
        }
        let array: CFArray<CFString> = unsafe { CFArray::wrap_under_create_rule(names) };
        array.iter().map(|s| s.to_string()).collect()
    }

    fn frame(&self) -> Option<Rect> {
        let mut point = [0f64; 2];
        let mut size = [0f64; 2];
        let pos = self.attribute("AXPosition")?;
        let dim = self.attribute("AXSize")?;
        // SAFETY: AXPosition/AXSize are AXValues wrapping a CGPoint/CGSize.
        let ok = unsafe {
            AXValueGetValue(
                pos.as_CFTypeRef(),
                AX_VALUE_CG_POINT,
                point.as_mut_ptr().cast(),
            ) && AXValueGetValue(
                dim.as_CFTypeRef(),
                AX_VALUE_CG_SIZE,
                size.as_mut_ptr().cast(),
            )
        };
        ok.then_some(Rect {
            x: point[0],
            y: point[1],
            width: size[0],
            height: size[1],
        })
    }

    fn press(&self) -> bool {
        let action = CFString::from_static_string("AXPress");
        // SAFETY: valid element and action name.
        unsafe { AXUIElementPerformAction(self.0, action.as_concrete_TypeRef()) == AX_SUCCESS }
    }

    /// Visible text: title, description, value, or the first text child.
    fn label(&self, depth: usize) -> String {
        for name in ["AXTitle", "AXDescription", "AXValue"] {
            let text = self.string(name);
            if !text.trim().is_empty() {
                return text.trim().to_string();
            }
        }
        if depth == 0 {
            return String::new();
        }
        self.children()
            .iter()
            .take(8)
            .map(|c| c.label(depth - 1))
            .find(|t| !t.is_empty())
            .unwrap_or_default()
    }

    /// CSS classes of a web element, space-separated.
    fn classes(&self) -> String {
        self.attribute("AXDOMClassList")
            .and_then(|v| v.downcast::<CFArray>())
            .map(|array| {
                array
                    .iter()
                    .filter_map(|item| {
                        // SAFETY: the class list holds CFStrings.
                        let item = unsafe { CFType::wrap_under_get_rule(*item as CFTypeRef) };
                        item.downcast::<CFString>().map(|s| s.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    }

    /// Text is looked up to this depth, the same when designating a button
    /// and when searching for it again.
    const LABEL_DEPTH: usize = 3;

    fn descriptor(&self) -> ElementDescriptor {
        ElementDescriptor {
            role: self.string("AXRole"),
            title: self.string("AXTitle"),
            description: self.string("AXDescription"),
            identifier: self.string("AXIdentifier"),
            dom_id: self.string("AXDOMIdentifier"),
            label: self.label(Self::LABEL_DEPTH),
            dom_classes: self.classes(),
        }
    }

    /// The nearest element (itself or an ancestor) that can be pressed.
    /// The innermost descendant whose frame contains the point. Browsers
    /// answer a hit test with the whole page until their own hit testing is
    /// ready, so the answer is refined by walking down the tree.
    fn deepest_at(self, x: f64, y: f64) -> Element {
        let contains = |e: &Element| {
            e.frame()
                .is_some_and(|f| x >= f.x && x <= f.x + f.width && y >= f.y && y <= f.y + f.height)
        };
        let mut current = self;
        for _ in 0..40 {
            // Last match wins: later children are drawn on top.
            match current.children().into_iter().rfind(contains) {
                Some(child) => current = child,
                None => break,
            }
        }
        current
    }

    fn pressable(self) -> Element {
        let mut current = self.clone();
        for _ in 0..6 {
            if current.actions().iter().any(|a| a == "AXPress") {
                return current;
            }
            match current.element("AXParent") {
                Some(parent) => current = parent,
                None => break,
            }
        }
        self
    }
}

/// The pressable element of `pid` under the screen point (`x`, `y`).
pub fn element_at(pid: i32, x: f64, y: f64) -> Option<ElementInfo> {
    let app = Element::application(pid)?;
    let mut raw: AXUIElementRef = std::ptr::null();
    // SAFETY: on success `raw` holds a +1 reference.
    let err = unsafe { AXUIElementCopyElementAtPosition(app.0, x as f32, y as f32, &mut raw) };
    if err != AX_SUCCESS || raw.is_null() {
        return None;
    }
    let element = Element(raw).deepest_at(x, y).pressable();
    Some(ElementInfo {
        descriptor: element.descriptor(),
        frame: element.frame()?,
    })
}

/// Whether the scrollable area of `pid` under the screen point (`x`, `y`) is
/// scrolled to the bottom. `None` when it cannot be told (no scroll bar).
pub fn scrolled_to_end(pid: i32, x: f64, y: f64) -> Option<bool> {
    let app = Element::application(pid)?;
    let mut raw: AXUIElementRef = std::ptr::null();
    // SAFETY: on success `raw` holds a +1 reference.
    let err = unsafe { AXUIElementCopyElementAtPosition(app.0, x as f32, y as f32, &mut raw) };
    if err != AX_SUCCESS || raw.is_null() {
        return None;
    }
    let mut current = Element(raw);
    for _ in 0..12 {
        if current.string("AXRole") == "AXScrollArea" {
            let bar = current.element("AXVerticalScrollBar")?;
            let value = bar
                .attribute("AXValue")?
                .downcast::<core_foundation::number::CFNumber>()?;
            return value.to_f64().map(|v| v >= 0.995);
        }
        current = current.element("AXParent")?;
    }
    None
}

/// The web page shown in `pid`'s main window, if any.
fn web_area(pid: i32) -> Option<Element> {
    let app = Element::application(pid)?;
    let window = app
        .element("AXMainWindow")
        .or_else(|| app.element("AXFocusedWindow"))?;
    let mut queue = std::collections::VecDeque::from([window]);
    let mut visited = 0;
    while let Some(element) = queue.pop_front() {
        visited += 1;
        if visited > 400 {
            return None;
        }
        if element.string("AXRole") == "AXWebArea" {
            return Some(element);
        }
        queue.extend(element.children());
    }
    None
}

/// The address of the web page in `pid`'s main window (front tab), if any.
pub fn web_page_url(pid: i32) -> Option<String> {
    let url = web_area(pid)?
        .attribute("AXURL")?
        .downcast::<core_foundation::url::CFURL>()?;
    Some(url.get_string().to_string())
}

/// Where the top of the web page in `pid`'s main window is (screen units),
/// while the pointer (`x`, `y`) is over it; it moves up as the page scrolls
/// down. Browsers give the true bounds of the page's text even beyond the
/// visible area, whereas element frames are cut to it. `None` without a
/// web page, or while the top is still on screen (nothing to measure yet).
pub fn web_page_top(pid: i32, x: f64, y: f64) -> Option<f64> {
    let web = web_area(pid)?;
    let view = web.frame()?;
    if x < view.x || x > view.x + view.width || y < view.y || y > view.y + view.height {
        return None;
    }
    let start = web.attribute("AXStartTextMarker")?;
    let end = web.attribute("AXEndTextMarker")?;
    let markers = CFArray::from_CFTypes(&[start, end]);
    let range = web.parameterized(
        "AXTextMarkerRangeForUnorderedTextMarkers",
        &markers.as_CFType(),
    )?;
    let bounds = web.parameterized("AXBoundsForTextMarkerRange", &range)?;
    let mut rect = [0f64; 4];
    // SAFETY: the bounds are an AXValue wrapping a CGRect.
    let ok = unsafe {
        AXValueGetValue(
            bounds.as_CFTypeRef(),
            AX_VALUE_CG_RECT,
            rect.as_mut_ptr().cast(),
        )
    };
    let top = rect[1];
    (ok && top < view.y - 1.0).then_some(top)
}

/// Forgets what the user allowed or refused NodRead (`service`: "Accessibility",
/// "Camera" or "All"), for the app `bundle_id`. Unsigned builds get a new
/// identity at every build: macOS then keeps an old "NodRead" entry in
/// System Settings that no longer matches the app and cannot be switched on.
pub fn reset_permission(service: &str, bundle_id: &str) {
    let _ = std::process::Command::new("tccutil")
        .args(["reset", service, bundle_id])
        .status();
}

/// Moves a file or an app bundle to the Trash, as the Finder would, without
/// asking the Finder (that needs an Automation permission macOS may refuse
/// silently).
pub fn move_to_trash(path: &std::path::Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let path = NSString::from_str(&path.to_string_lossy());
    let url = NSURL::fileURLWithPath(&path);
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| e.localizedDescription().to_string())
}

/// Asks an app to expose its content to the accessibility API ahead of
/// time: browsers build that tree asynchronously, about a second after
/// being asked, so doing it when the app comes to the front means the
/// first page turn finds the button.
pub fn prepare_app(pid: i32) {
    let _ = Element::application(pid);
}

/// Finds the element matching `target` in the front window of `pid` and
/// presses it, retrying for about a second while a browser is still
/// building its accessibility tree. Returns its frame (for visual feedback).
pub fn press_element(pid: i32, target: &ElementDescriptor) -> Result<Rect, PressError> {
    let mut result = find_and_press(pid, target);
    for _ in 0..4 {
        if result != Err(PressError::NotFound) {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
        result = find_and_press(pid, target);
    }
    result
}

fn find_and_press(pid: i32, target: &ElementDescriptor) -> Result<Rect, PressError> {
    let app = Element::application(pid).ok_or(PressError::NotFound)?;
    let window = app
        .element("AXFocusedWindow")
        .or_else(|| app.element("AXMainWindow"))
        .ok_or(PressError::NotFound)?;

    // Breadth-first search, bounded in size and time.
    const MAX_NODES: usize = 20_000;
    const MAX_TIME: Duration = Duration::from_millis(1500);
    let started = Instant::now();
    let mut queue = std::collections::VecDeque::from([window]);
    let mut visited = 0;
    let mut best: Option<(u32, Element)> = None;
    while let Some(element) = queue.pop_front() {
        visited += 1;
        if visited > MAX_NODES || started.elapsed() > MAX_TIME {
            break;
        }
        let role = element.string("AXRole");
        if role == "AXMenuBar" {
            continue;
        }
        // Only elements of the designated kind are worth reading in full.
        let score = if role == target.role {
            target.score(&element.descriptor())
        } else {
            target.score(&ElementDescriptor {
                role,
                identifier: element.string("AXIdentifier"),
                dom_id: element.string("AXDOMIdentifier"),
                ..ElementDescriptor::default()
            })
        };
        if score >= ElementDescriptor::MIN_MATCH && best.as_ref().is_none_or(|(s, _)| score > *s) {
            let strong = score >= 100;
            best = Some((score, element.clone()));
            if strong {
                break;
            }
        }
        queue.extend(element.children());
    }

    let (_, element) = best.ok_or(PressError::NotFound)?;
    let element = element.pressable();
    let frame = element.frame().unwrap_or_default();
    if element.press() {
        Ok(frame)
    } else {
        Err(PressError::NotPressable(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every query once: they must answer without crashing, even
    /// without the accessibility permission (as on a CI machine).
    #[test]
    fn queries_answer_without_permissions() {
        let front = frontmost_app();
        let apps = running_apps();
        let _ = camera_permission();
        let _ = accessibility_permission(false);
        let _ = screen_locked();
        if let Some(front) = &front {
            assert!(!front.id.is_empty());
            let _ = element_at(front.pid, 10.0, 10.0);
        }
        assert!(apps.iter().all(|a| a.pid != std::process::id() as i32));
        println!("front: {front:?}\napps: {}", apps.len());
    }
}
