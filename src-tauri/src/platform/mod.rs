//! Operating-system services: which application is in front, scrolling,
//! accessibility (find and press a button in another app), screen lock.
//!
//! Each platform module exposes the same functions. Anything a platform
//! cannot do returns a neutral value (`None`, `false`, an error message) so
//! the rest of the app can fall back gracefully, for example to a keyboard
//! shortcut or a fixed position.

use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
pub use windows::*;

/// A running application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// Stable identifier: bundle identifier on macOS, executable name on
    /// Windows, window class on Linux.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// Process id (runtime only).
    pub pid: i32,
}

/// A rectangle in logical screen coordinates (origin at the top left of the
/// main screen, y down).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

/// What identifies a button so it can be found again later, even if the
/// page layout changed. Fields depend on what the platform exposes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ElementDescriptor {
    pub role: String,
    pub title: String,
    pub description: String,
    /// Developer identifier (AXIdentifier, AutomationId).
    pub identifier: String,
    /// Identifier of the web element (`id` attribute), when exposed.
    pub dom_id: String,
    /// Visible text of the element, or of its first text child.
    pub label: String,
    /// CSS classes of the web element (space-separated), when exposed.
    /// Survive a text change such as "Chapter 12" → "Chapter 13".
    pub dom_classes: String,
}

// Used to find buttons again, which Linux does not support yet.
#[cfg_attr(target_os = "linux", allow(dead_code))]
impl ElementDescriptor {
    /// How well `other` matches this descriptor, 0 meaning "not at all".
    /// A score of [`Self::MIN_MATCH`] or more is considered the same element.
    pub fn score(&self, other: &ElementDescriptor) -> u32 {
        let same = |a: &str, b: &str| !a.is_empty() && a.trim().eq_ignore_ascii_case(b.trim());
        let mut score = 0;
        if same(&self.dom_id, &other.dom_id) {
            score += 100;
        }
        if same(&self.identifier, &other.identifier) {
            score += 90;
        }
        if same(&self.label, &other.label) {
            score += 50;
        }
        if same(&self.title, &other.title) {
            score += 40;
        }
        if same(&self.description, &other.description) {
            score += 30;
        }
        if same(&self.dom_classes, &other.dom_classes) {
            score += 45;
        }
        if score > 0 && self.role == other.role {
            score += 10;
        }
        score
    }

    pub const MIN_MATCH: u32 = 50;
}

/// An element under the pointer, for the button picker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementInfo {
    pub descriptor: ElementDescriptor,
    pub frame: Rect,
}

/// Why a designated button could not be pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressError {
    /// No matching element in the front window (or no access to the app).
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    NotFound,
    /// Found, but it refuses the press action: click its centre instead.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    NotPressable(Rect),
    /// This platform cannot designate buttons.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Unsupported,
}

/// State of a permission the app needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Granted,
    Denied,
    /// Not asked yet.
    Unknown,
    /// This platform does not require it.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    NotNeeded,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor(label: &str, dom_id: &str) -> ElementDescriptor {
        ElementDescriptor {
            role: "AXButton".into(),
            label: label.into(),
            dom_id: dom_id.into(),
            ..ElementDescriptor::default()
        }
    }

    #[test]
    fn same_text_matches_case_insensitively() {
        let saved = descriptor("Chapitre suivant", "");
        let found = descriptor("  chapitre SUIVANT ", "");
        assert!(saved.score(&found) >= ElementDescriptor::MIN_MATCH);
    }

    #[test]
    fn dom_identifier_wins_over_changing_text() {
        let saved = descriptor("Chapter 12", "next-chapter");
        let found = descriptor("Chapter 13", "next-chapter");
        assert!(saved.score(&found) >= ElementDescriptor::MIN_MATCH);
    }

    #[test]
    fn css_classes_survive_a_changing_label() {
        let mut saved = descriptor("Chapitre 12 ›", "");
        saved.dom_classes = "btn next".into();
        let mut found = descriptor("Chapitre 13 ›", "");
        found.dom_classes = "btn next".into();
        assert!(saved.score(&found) >= ElementDescriptor::MIN_MATCH);
        let mut other = descriptor("‹ Chapitre 11", "");
        other.dom_classes = "btn prev".into();
        assert!(saved.score(&other) < ElementDescriptor::MIN_MATCH);
    }

    #[test]
    fn empty_fields_never_match() {
        let empty = ElementDescriptor::default();
        assert_eq!(empty.score(&ElementDescriptor::default()), 0);
        let other = descriptor("Précédent", "");
        assert!(descriptor("Suivant", "").score(&other) < ElementDescriptor::MIN_MATCH);
    }
}
