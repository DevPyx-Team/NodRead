//! Everything the user can configure, saved as JSON in the application's
//! configuration folder (`settings.json`).
//!
//! Every field has a default, so files written by older versions load fine
//! and unknown fields are ignored.

use std::path::PathBuf;

use nodread_core::gestures::{
    Amplitude, Calibration, DEFAULT_SMOOTHING, GestureSettings, Sensitivity, apply_presets,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::platform::ElementDescriptor;

const FILE_NAME: &str = "settings.json";
/// Written by NodRead 0.1 before `settings.json` existed.
const LEGACY_FILE_NAME: &str = "profile.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Master switch: when off, the camera is off and nothing happens.
    pub enabled: bool,
    /// The first-launch steps were completed or skipped.
    pub onboarding_done: bool,
    pub calibration: Option<Calibration>,
    /// Thresholds used when `sensitivity`/`amplitude` are `Custom`, and all
    /// other gesture options.
    pub gestures: GestureSettings,
    pub sensitivity: Sensitivity,
    pub amplitude: Amplitude,
    /// 0 (raw) to 0.95 (very smooth).
    pub smoothing: f32,
    pub camera: CameraSettings,
    pub display: DisplaySettings,
    pub privacy: PrivacySettings,
    pub shortcuts: Shortcuts,
    /// What "next page" and "previous page" do in apps without a profile.
    pub default_bindings: Bindings,
    /// Tilting the head scrolls in apps without a profile.
    pub default_scroll: bool,
    pub apps: Vec<AppProfile>,
    /// What closing the settings window does.
    pub close_action: CloseAction,
}

/// What closing the settings window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseAction {
    /// NodRead keeps running in the menu bar (notification area).
    #[default]
    Background,
    /// NodRead quits.
    Quit,
    /// The window asks each time.
    Ask,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            onboarding_done: false,
            calibration: None,
            gestures: GestureSettings::default(),
            sensitivity: Sensitivity::Normal,
            amplitude: Amplitude::Medium,
            smoothing: DEFAULT_SMOOTHING,
            camera: CameraSettings::default(),
            display: DisplaySettings::default(),
            privacy: PrivacySettings::default(),
            shortcuts: Shortcuts::default(),
            default_bindings: Bindings::default(),
            default_scroll: true,
            apps: Vec::new(),
            close_action: CloseAction::Background,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CameraSettings {
    pub index: u32,
    /// 15 ("power saving") or 30 ("smooth") frames per second.
    pub fps: u32,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self { index: 0, fps: 15 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Interface language; `System` follows the system language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    System,
    Fr,
    En,
}

impl Language {
    /// Whether the interface is in French (otherwise in English).
    pub fn is_french(self) -> bool {
        match self {
            Self::Fr => true,
            Self::En => false,
            Self::System => {
                sys_locale::get_locale().is_none_or(|l| !l.to_lowercase().starts_with("en"))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    #[default]
    Normal,
    Large,
    ExtraLarge,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DisplaySettings {
    pub theme: Theme,
    pub language: Language,
    /// On-screen elements while reading.
    pub indicator: bool,
    pub scroll_bar: bool,
    /// The head turn bar (next / previous page).
    pub turn_bar: bool,
    pub camera_preview: bool,
    pub text_size: TextSize,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    /// A short sound at each page turn.
    pub sounds: bool,
    pub layout: Layout,
    /// Every on-screen element hidden at once (shortcut), whatever the
    /// switches above say.
    pub elements_hidden: bool,
    /// Elements removed with × on screen (layout keys): the shortcut brings
    /// them back. Turning one off in the settings is not undone this way.
    pub dismissed: Vec<String>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: Language::System,
            indicator: true,
            scroll_bar: true,
            turn_bar: true,
            camera_preview: false,
            text_size: TextSize::Normal,
            high_contrast: false,
            reduce_motion: false,
            sounds: false,
            layout: Layout::default(),
            elements_hidden: false,
            dismissed: Vec::new(),
        }
    }
}

impl DisplaySettings {
    /// Hides every on-screen element, or shows them again. Showing brings
    /// back the elements removed with × and, if none would be left, the
    /// indicator and the edge bars.
    pub fn toggle_elements(&mut self) {
        let any_shown = self.indicator || self.scroll_bar || self.turn_bar || self.camera_preview;
        if !self.elements_hidden && any_shown {
            self.elements_hidden = true;
            return;
        }
        self.elements_hidden = false;
        for key in std::mem::take(&mut self.dismissed) {
            match key.as_str() {
                "indicator" => self.indicator = true,
                "scrollBar" => self.scroll_bar = true,
                "turnBar" => self.turn_bar = true,
                "cameraPreview" => self.camera_preview = true,
                _ => {}
            }
        }
        if !(self.indicator || self.scroll_bar || self.turn_bar || self.camera_preview) {
            self.indicator = true;
            self.scroll_bar = true;
            self.turn_bar = true;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ElementSize {
    S,
    #[default]
    M,
    L,
}

/// Where an on-screen element sits: its centre, as fractions of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub size: ElementSize,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            size: ElementSize::M,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    pub indicator: Placement,
    pub scroll_bar: Placement,
    pub turn_bar: Placement,
    pub camera_preview: Placement,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            indicator: Placement {
                x: 0.88,
                y: 0.92,
                size: ElementSize::M,
            },
            scroll_bar: Placement {
                x: 0.995,
                y: 0.5,
                size: ElementSize::M,
            },
            turn_bar: Placement {
                x: 0.5,
                y: 0.99,
                size: ElementSize::M,
            },
            camera_preview: Placement {
                x: 0.1,
                y: 0.12,
                size: ElementSize::M,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrivacySettings {
    /// Analyse fewer images when nobody is in front of the screen.
    pub pause_when_absent: bool,
    /// Turn the camera off while the screen is locked.
    pub stop_on_lock: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            pause_when_absent: true,
            stop_on_lock: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shortcuts {
    /// Active in every app (otherwise only when NodRead is in front).
    pub global: bool,
    pub toggle: String,
    pub recenter: String,
    pub pick: String,
    /// Hides every on-screen element, or shows them again.
    #[serde(alias = "layout")]
    pub hide_elements: String,
    pub recalibrate: String,
    pub settings: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        // ⌥⌘ on macOS; Ctrl+Alt elsewhere, where Win/Super combinations
        // are mostly taken by the system.
        let m = if cfg!(target_os = "macos") {
            "Alt+Super"
        } else {
            "Control+Alt"
        };
        let settings = if cfg!(target_os = "macos") {
            "Super+Comma".to_string()
        } else {
            format!("{m}+Comma")
        };
        Self {
            global: true,
            toggle: format!("{m}+P"),
            recenter: format!("{m}+R"),
            pick: format!("{m}+N"),
            // Not ⌥⌘D: macOS uses it to hide the Dock.
            hide_elements: format!("{m}+E"),
            recalibrate: format!("{m}+C"),
            settings,
        }
    }
}

/// What a page-turn gesture does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Binding {
    /// Nothing.
    None,
    /// Press a key combination (`ArrowRight`, `Shift+Space`...).
    Keys { keys: String },
    /// Press a button designated on screen, found again even if it moved.
    Button { element: ElementDescriptor },
    /// Click at a fixed screen position (in the platform's coordinates).
    Position { x: f64, y: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bindings {
    pub next: Binding,
    pub previous: Binding,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            next: Binding::Keys {
                keys: "ArrowRight".into(),
            },
            previous: Binding::Keys {
                keys: "ArrowLeft".into(),
            },
        }
    }
}

/// Behaviour in one reading app, or one website (id `site:host`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppProfile {
    /// Bundle identifier, executable name or window class; `site:host`
    /// for a website (see [`crate::sites`]).
    pub id: String,
    pub name: String,
    /// When off, NodRead does nothing while this app is in front.
    pub enabled: bool,
    pub bindings: Bindings,
    /// Tilting the head scrolls (off: only page turns).
    pub scroll: bool,
    /// `None`: the scrolling sensitivity of the main settings.
    pub sensitivity: Option<Sensitivity>,
}

impl Default for AppProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            enabled: true,
            bindings: Bindings::default(),
            scroll: true,
            sensitivity: None,
        }
    }
}

impl Settings {
    /// The profile of an app, if the user added one.
    pub fn app(&self, id: &str) -> Option<&AppProfile> {
        self.apps.iter().find(|a| a.id == id)
    }

    /// The profile that applies: the site's shown in a browser if it has
    /// one, otherwise the app's id (whose profile may not exist: defaults).
    pub fn profile_key(&self, app_id: Option<&str>, site: Option<&str>) -> Option<String> {
        site.map(crate::sites::profile_id)
            .filter(|id| self.app(id).is_some())
            .or_else(|| app_id.map(str::to_string))
    }

    /// Bindings in effect for an app (its profile, or the defaults).
    pub fn bindings_for(&self, id: Option<&str>) -> &Bindings {
        id.and_then(|id| self.app(id))
            .map_or(&self.default_bindings, |a| &a.bindings)
    }

    /// Gesture thresholds in effect for an app, presets applied.
    pub fn gestures_for(&self, id: Option<&str>) -> GestureSettings {
        let profile = id.and_then(|id| self.app(id));
        let sensitivity = profile
            .and_then(|a| a.sensitivity)
            .unwrap_or(self.sensitivity);
        let mut gestures = apply_presets(
            self.gestures,
            self.calibration.as_ref(),
            sensitivity,
            self.amplitude,
        );
        gestures.scroll_enabled = profile.map_or(self.default_scroll, |a| a.scroll);
        gestures
    }

    /// Keeps every value in a usable range (files can be edited by hand).
    pub fn sanitize(&mut self) {
        // ⌥⌘D, the former default, also hid the macOS Dock.
        if cfg!(target_os = "macos") && self.shortcuts.hide_elements == "Alt+Super+D" {
            self.shortcuts.hide_elements = Shortcuts::default().hide_elements;
        }
        let g = &mut self.gestures;
        g.start_deg = g.start_deg.clamp(1.0, 40.0);
        g.full_speed_deg = g.full_speed_deg.clamp(g.start_deg + 0.5, 60.0);
        g.speed_px_s = g.speed_px_s.clamp(50.0, 5000.0);
        g.dwell_ms = g.dwell_ms.min(3000);
        g.turn_deg = g.turn_deg.clamp(3.0, 60.0);
        g.hold_ms = g.hold_ms.clamp(100, 5000);
        g.end_hold_ms = g.end_hold_ms.clamp(200, 10_000);
        g.tilt_deg = g.tilt_deg.clamp(5.0, 45.0);
        g.tilt_hold_ms = g.tilt_hold_ms.clamp(200, 5000);
        self.smoothing = self.smoothing.clamp(0.0, 0.95);
        if !matches!(self.camera.fps, 15 | 30) {
            self.camera.fps = 15;
        }
        for p in [
            &mut self.display.layout.indicator,
            &mut self.display.layout.scroll_bar,
            &mut self.display.layout.turn_bar,
            &mut self.display.layout.camera_preview,
        ] {
            p.x = p.x.clamp(0.0, 1.0);
            p.y = p.y.clamp(0.0, 1.0);
        }
        self.apps.retain(|a| !a.id.is_empty());
    }

    /// Applies a partial update (JSON object merged into the current
    /// settings; arrays are replaced as a whole).
    pub fn patched(&self, patch: &Value) -> Result<Self, String> {
        let mut current = serde_json::to_value(self).map_err(|e| e.to_string())?;
        merge(&mut current, patch);
        let mut next: Settings = serde_json::from_value(current).map_err(|e| e.to_string())?;
        next.sanitize();
        Ok(next)
    }
}

fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (key, value) in p {
                merge(t.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (t, p) => *t = p.clone(),
    }
}

/// Where the settings live. Development builds (`npm run app`) keep theirs
/// apart, so they never mix with an installed NodRead's.
fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_config_dir().ok()?;
    Some(if cfg!(debug_assertions) {
        dir.join("dev")
    } else {
        dir
    })
}

/// Reads the saved settings; a missing or unreadable file gives the defaults
/// (and the calibration of NodRead 0.1, if any).
pub fn load(app: &AppHandle) -> Settings {
    let Some(dir) = config_dir(app) else {
        return Settings::default();
    };
    let mut settings = std::fs::read_to_string(dir.join(FILE_NAME))
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .or_else(|| load_legacy(&dir.join(LEGACY_FILE_NAME)))
        .unwrap_or_default();
    settings.sanitize();
    settings
}

fn load_legacy(path: &std::path::Path) -> Option<Settings> {
    #[derive(Deserialize)]
    struct Legacy {
        calibration: Option<Calibration>,
        #[serde(default)]
        settings: GestureSettings,
    }
    let legacy: Legacy = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Some(Settings {
        onboarding_done: legacy.calibration.is_some(),
        calibration: legacy.calibration,
        gestures: legacy.settings,
        ..Settings::default()
    })
}

/// Writes the settings atomically (temporary file, then rename).
pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let dir = config_dir(app).ok_or("no configuration folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(FILE_NAME)).map_err(|e| e.to_string())
}

/// Deletes every file NodRead wrote: settings (and legacy profile), and the
/// web engine data of its windows.
pub fn erase(app: &AppHandle) {
    if let Some(dir) = config_dir(app) {
        let _ = std::fs::remove_dir_all(dir);
    }
    // What the interface's web engine kept (the language, caches).
    let paths = app.path();
    for dir in [paths.app_cache_dir(), paths.app_local_data_dir()]
        .into_iter()
        .flatten()
    {
        let _ = std::fs::remove_dir_all(dir);
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = paths.home_dir() {
        let identifier = &app.config().identifier;
        let _ = std::fs::remove_dir_all(home.join("Library/WebKit").join(identifier));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_file_gives_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn a_site_profile_applies_in_the_browser_and_scrolling_can_be_off() {
        let mut s = Settings {
            default_scroll: false,
            ..Settings::default()
        };
        s.apps.push(AppProfile {
            id: "site:reader.example".into(),
            name: "reader.example".into(),
            ..AppProfile::default()
        });
        let chrome = Some("com.google.Chrome");
        // The site has a profile: it applies, with scrolling on.
        let key = s.profile_key(chrome, Some("reader.example"));
        assert_eq!(key.as_deref(), Some("site:reader.example"));
        assert!(s.gestures_for(key.as_deref()).scroll_enabled);
        // Another site: the browser's (here default) behaviour, scrolling off.
        let key = s.profile_key(chrome, Some("other.example"));
        assert_eq!(key.as_deref(), chrome);
        assert!(!s.gestures_for(key.as_deref()).scroll_enabled);
    }

    #[test]
    fn the_shortcut_brings_back_dismissed_elements() {
        let mut d = DisplaySettings {
            turn_bar: false,
            dismissed: vec!["turnBar".into()],
            ..DisplaySettings::default()
        };
        d.toggle_elements();
        assert!(d.elements_hidden);
        d.toggle_elements();
        assert!(!d.elements_hidden && d.turn_bar && d.dismissed.is_empty());
        assert!(
            !d.camera_preview,
            "an element turned off in the settings stays off"
        );
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_dock_shortcut_is_replaced() {
        let mut s: Settings =
            serde_json::from_value(json!({ "shortcuts": { "hideElements": "Alt+Super+D" } }))
                .unwrap();
        s.sanitize();
        assert_eq!(s.shortcuts.hide_elements, "Alt+Super+E");
    }

    #[test]
    fn the_former_layout_shortcut_now_hides_the_elements() {
        let s: Settings =
            serde_json::from_value(json!({ "shortcuts": { "layout": "Alt+Super+L" } })).unwrap();
        assert_eq!(s.shortcuts.hide_elements, "Alt+Super+L");
        assert!(!s.display.elements_hidden);
    }

    #[test]
    fn patch_merges_nested_objects() {
        let s = Settings::default();
        let next = s
            .patched(&json!({ "display": { "theme": "dark" }, "gestures": { "holdMs": 1200 } }))
            .unwrap();
        assert_eq!(next.display.theme, Theme::Dark);
        assert!(next.display.indicator, "untouched fields keep their value");
        assert_eq!(next.gestures.hold_ms, 1200);
        assert_eq!(next.gestures.start_deg, s.gestures.start_deg);
    }

    #[test]
    fn patch_rejects_wrong_types_and_clamps_values() {
        let s = Settings::default();
        assert!(s.patched(&json!({ "enabled": "yes" })).is_err());
        let next = s
            .patched(&json!({ "smoothing": 4.0, "camera": { "fps": 7 } }))
            .unwrap();
        assert_eq!(next.smoothing, 0.95);
        assert_eq!(next.camera.fps, 15);
    }

    #[test]
    fn bindings_round_trip() {
        let binding = Binding::Button {
            element: ElementDescriptor {
                role: "AXLink".into(),
                label: "Chapitre suivant".into(),
                ..ElementDescriptor::default()
            },
        };
        let json = serde_json::to_value(&binding).unwrap();
        assert_eq!(json["kind"], "button");
        assert_eq!(json["element"]["label"], "Chapitre suivant");
        let back: Binding = serde_json::from_value(json).unwrap();
        assert_eq!(back, binding);
    }

    #[test]
    fn app_profiles_override_bindings_and_sensitivity() {
        let mut s = Settings {
            calibration: Some(Calibration {
                pitch0: 0.0,
                yaw0: 0.0,
                roll0: 0.0,
                pitch_sign: 1.0,
                yaw_sign: 1.0,
                pitch_amplitude: 16.0,
                yaw_amplitude: 20.0,
            }),
            ..Settings::default()
        };
        s.apps.push(AppProfile {
            id: "com.apple.Preview".into(),
            name: "Aperçu".into(),
            bindings: Bindings {
                next: Binding::Keys {
                    keys: "PageDown".into(),
                },
                previous: Binding::None,
            },
            sensitivity: Some(Sensitivity::Gentle),
            ..AppProfile::default()
        });
        assert_eq!(
            s.bindings_for(Some("com.apple.Preview")).next,
            Binding::Keys {
                keys: "PageDown".into()
            }
        );
        assert_eq!(s.bindings_for(Some("other")), &s.default_bindings);
        assert!(
            s.gestures_for(Some("com.apple.Preview")).start_deg
                > s.gestures_for(Some("other")).start_deg
        );
    }
}
