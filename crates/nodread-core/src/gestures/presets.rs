//! The simple choices shown in the settings (Gentle / Normal / Responsive,
//! Small / Medium / Large, smoothing) and how they turn into thresholds.
//!
//! Thresholds are expressed relative to the user's own calibrated movements,
//! so "Normal" means the same effort for everyone, whatever their camera.

use serde::{Deserialize, Serialize};

use super::calibration::Calibration;
use super::engine::GestureSettings;
use crate::filter::OneEuroParams;

/// How much the head must tilt before the page scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sensitivity {
    /// More tilt needed: fewer accidental scrolls.
    Gentle,
    #[default]
    Normal,
    /// Less tilt needed.
    Responsive,
    /// Thresholds set by hand in the advanced settings.
    Custom,
}

impl Sensitivity {
    /// Start and full-speed thresholds, as fractions of the calibrated tilt.
    fn fractions(self) -> Option<(f32, f32)> {
        match self {
            Self::Gentle => Some((0.55, 1.2)),
            Self::Normal => Some((0.45, 1.0)),
            Self::Responsive => Some((0.35, 0.8)),
            Self::Custom => None,
        }
    }
}

/// How far the head must turn to change page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Amplitude {
    Small,
    #[default]
    Medium,
    Large,
    /// Threshold set by hand.
    Custom,
}

impl Amplitude {
    /// Turn threshold, as a fraction of the calibrated turn.
    fn fraction(self) -> Option<f32> {
        match self {
            Self::Small => Some(0.5),
            Self::Medium => Some(0.7),
            Self::Large => Some(0.9),
            Self::Custom => None,
        }
    }
}

const MIN_START_DEG: f32 = 2.0;
const MIN_TURN_DEG: f32 = 5.0;

fn round_half(v: f32) -> f32 {
    (v * 2.0).round() / 2.0
}

/// Gesture settings with the thresholds implied by the presets. Without a
/// calibration, or with `Custom` presets, `base` is returned unchanged.
pub fn apply_presets(
    base: GestureSettings,
    calibration: Option<&Calibration>,
    sensitivity: Sensitivity,
    amplitude: Amplitude,
) -> GestureSettings {
    let Some(c) = calibration else { return base };
    let mut s = base;
    if let Some((start, full)) = sensitivity.fractions() {
        s.start_deg = round_half(c.pitch_amplitude * start).max(MIN_START_DEG);
        s.full_speed_deg = round_half(c.pitch_amplitude * full).max(s.start_deg + 2.0);
    }
    if let Some(turn) = amplitude.fraction() {
        s.turn_deg = (c.yaw_amplitude * turn).round().max(MIN_TURN_DEG);
    }
    s
}

/// Default smoothing, matching [`OneEuroParams::default`].
pub const DEFAULT_SMOOTHING: f32 = 0.6;

/// Filter parameters for a smoothing level from 0 (raw) to 0.95 (very
/// smooth). Only the cut-off at rest changes: fast movements stay responsive.
pub fn filter_params(smoothing: f32) -> OneEuroParams {
    let s = smoothing.clamp(0.0, 0.95);
    OneEuroParams {
        min_cutoff: (2.5 * (1.0 - s)).max(0.1),
        ..OneEuroParams::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calibration(pitch: f32, yaw: f32) -> Calibration {
        Calibration {
            pitch0: 0.0,
            yaw0: 0.0,
            roll0: 0.0,
            pitch_sign: 1.0,
            yaw_sign: 1.0,
            pitch_amplitude: pitch,
            yaw_amplitude: yaw,
        }
    }

    #[test]
    fn normal_matches_the_prototype_suggestions() {
        let c = calibration(15.0, 22.0);
        let s = apply_presets(
            GestureSettings::default(),
            Some(&c),
            Sensitivity::Normal,
            Amplitude::Medium,
        );
        let suggested = c.suggested_settings(GestureSettings::default());
        assert_eq!(s.start_deg, suggested.start_deg);
        assert_eq!(s.full_speed_deg, suggested.full_speed_deg);
        assert_eq!(s.turn_deg, suggested.turn_deg);
    }

    #[test]
    fn presets_are_ordered() {
        let c = calibration(16.0, 24.0);
        let base = GestureSettings::default();
        let gentle = apply_presets(base, Some(&c), Sensitivity::Gentle, Amplitude::Large);
        let normal = apply_presets(base, Some(&c), Sensitivity::Normal, Amplitude::Medium);
        let quick = apply_presets(base, Some(&c), Sensitivity::Responsive, Amplitude::Small);
        assert!(gentle.start_deg > normal.start_deg && normal.start_deg > quick.start_deg);
        assert!(gentle.turn_deg > normal.turn_deg && normal.turn_deg > quick.turn_deg);
    }

    #[test]
    fn custom_and_uncalibrated_keep_manual_values() {
        let base = GestureSettings {
            start_deg: 11.0,
            turn_deg: 30.0,
            ..GestureSettings::default()
        };
        let c = calibration(15.0, 22.0);
        let s = apply_presets(base, Some(&c), Sensitivity::Custom, Amplitude::Custom);
        assert_eq!((s.start_deg, s.turn_deg), (11.0, 30.0));
        let s = apply_presets(base, None, Sensitivity::Gentle, Amplitude::Large);
        assert_eq!(s, base);
    }

    #[test]
    fn tiny_calibrations_keep_usable_minimums() {
        let c = calibration(3.0, 4.0);
        let s = apply_presets(
            GestureSettings::default(),
            Some(&c),
            Sensitivity::Responsive,
            Amplitude::Small,
        );
        assert_eq!(s.start_deg, MIN_START_DEG);
        assert!(s.full_speed_deg >= s.start_deg + 2.0);
        assert_eq!(s.turn_deg, MIN_TURN_DEG);
    }

    #[test]
    fn default_smoothing_is_the_default_filter() {
        let p = filter_params(DEFAULT_SMOOTHING);
        assert!((p.min_cutoff - OneEuroParams::default().min_cutoff).abs() < 1e-5);
        assert_eq!(p.beta, OneEuroParams::default().beta);
        assert!(filter_params(0.9).min_cutoff < filter_params(0.2).min_cutoff);
        assert!(filter_params(5.0).min_cutoff > 0.0);
    }
}
