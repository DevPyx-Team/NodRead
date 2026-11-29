//! Turns head angles into reading actions.
//!
//! - [`calibration`]: a guided ten-second sequence that measures the neutral
//!   position and the size and direction of the user's own movements, so the
//!   rest of the system does not depend on the camera placement.
//! - [`engine`]: the gesture rules (scrolling, page turns, automatic next
//!   page), ported from the reference web prototype, plus hands-free
//!   recentring (sideways tilt).
//!
//! - [`presets`]: the simple choices of the settings (Gentle / Normal /
//!   Responsive...) turned into thresholds.
//!
//! Both are pure state machines driven by timestamps: they never read the
//! clock themselves, which makes them easy to test with simulated sequences.

pub mod calibration;
pub mod engine;
pub mod presets;
mod recenter;

pub use calibration::{
    Calibration, CalibrationError, CalibrationPhase, CalibrationSession, CalibrationStep,
};
pub use engine::{
    Activity, GestureEngine, GestureOutput, GestureSettings, HoldKind, HoldProgress, PageAction,
    RelativePose,
};
pub use presets::{Amplitude, DEFAULT_SMOOTHING, Sensitivity, apply_presets, filter_params};
