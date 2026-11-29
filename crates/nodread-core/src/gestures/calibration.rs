//! Guided calibration: neutral position, then head down, then head turned
//! right. Each position is held while samples are taken; the median of the
//! samples is kept.

use serde::{Deserialize, Serialize};

use super::engine::{GestureSettings, RelativePose};
use crate::pose::HeadAngles;

/// Below this amplitude (degrees) a calibration movement is rejected.
pub const MIN_AMPLITUDE_DEG: f32 = 3.0;
/// Time to get into position before samples are taken (3 x 0.7 s countdown).
pub const PREPARE_SECONDS: f64 = 2.1;
/// Time during which a position is held and sampled.
pub const HOLD_SECONDS: f64 = 1.5;

/// The measured reference of a user in front of their camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    /// Neutral reading position.
    pub pitch0: f32,
    pub yaw0: f32,
    /// Neutral sideways tilt (absent from profiles saved before it existed).
    #[serde(default)]
    pub roll0: f32,
    /// +1 or -1: makes "head down" positive whatever the camera convention.
    pub pitch_sign: f32,
    /// +1 or -1: makes "head turned right" positive.
    pub yaw_sign: f32,
    /// Size of the calibration movements, in degrees (always positive).
    pub pitch_amplitude: f32,
    pub yaw_amplitude: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum CalibrationError {
    #[error("no face was visible during the {step:?} step")]
    NoFace { step: CalibrationStep },
    #[error("movements too small: tilt {pitch:.1} degrees, turn {yaw:.1} degrees")]
    TooSmall { pitch: f32, yaw: f32 },
}

impl Calibration {
    /// Builds a calibration from the median angles of the three positions.
    pub fn from_positions(
        neutral: HeadAngles,
        down: HeadAngles,
        right: HeadAngles,
    ) -> Result<Self, CalibrationError> {
        let pitch = down.pitch_deg - neutral.pitch_deg;
        let yaw = right.yaw_deg - neutral.yaw_deg;
        if pitch.abs() < MIN_AMPLITUDE_DEG || yaw.abs() < MIN_AMPLITUDE_DEG {
            return Err(CalibrationError::TooSmall { pitch, yaw });
        }
        Ok(Self {
            pitch0: neutral.pitch_deg,
            yaw0: neutral.yaw_deg,
            roll0: neutral.roll_deg,
            pitch_sign: pitch.signum(),
            yaw_sign: yaw.signum(),
            pitch_amplitude: pitch.abs(),
            yaw_amplitude: yaw.abs(),
        })
    }

    /// Angles relative to the neutral position, oriented: positive means
    /// head down / turned right.
    pub fn relative(&self, angles: HeadAngles) -> RelativePose {
        RelativePose {
            pitch: (angles.pitch_deg - self.pitch0) * self.pitch_sign,
            yaw: (angles.yaw_deg - self.yaw0) * self.yaw_sign,
            roll: angles.roll_deg - self.roll0,
        }
    }

    /// Makes the current position the new neutral one.
    pub fn recenter(&mut self, angles: HeadAngles) {
        self.pitch0 = angles.pitch_deg;
        self.yaw0 = angles.yaw_deg;
        self.roll0 = angles.roll_deg;
    }

    /// Moves the neutral position so that relative angles decrease by
    /// `delta` (shifting by the current relative pose recentres exactly).
    pub fn shift(&mut self, delta: RelativePose) {
        self.pitch0 += delta.pitch * self.pitch_sign;
        self.yaw0 += delta.yaw * self.yaw_sign;
        self.roll0 += delta.roll;
    }

    /// Thresholds proposed from the user's own movements, applied on top of
    /// `base` (which keeps every other setting).
    pub fn suggested_settings(&self, base: GestureSettings) -> GestureSettings {
        let round_half = |v: f32| (v * 2.0).round() / 2.0;
        let start = round_half(self.pitch_amplitude * 0.45).max(2.0);
        GestureSettings {
            start_deg: start,
            full_speed_deg: round_half(self.pitch_amplitude).max(start + 2.0),
            turn_deg: (self.yaw_amplitude * 0.7).round().max(5.0),
            ..base
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CalibrationStep {
    /// Head in its normal reading position.
    Neutral,
    /// Head lowered, as for a slight "yes".
    Down,
    /// Head turned to the right.
    Right,
}

const STEPS: [CalibrationStep; 3] = [
    CalibrationStep::Neutral,
    CalibrationStep::Down,
    CalibrationStep::Right,
];

/// Where a running calibration stands, for the interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "phase")]
pub enum CalibrationPhase {
    /// Getting into position; samples start in `remaining` seconds.
    Prepare {
        step: CalibrationStep,
        remaining: f32,
    },
    /// Holding the position while samples are taken, `progress` 0 to 1.
    Hold {
        step: CalibrationStep,
        progress: f32,
    },
    /// Finished, successfully or not.
    Done {
        result: Result<Calibration, CalibrationError>,
    },
}

/// A calibration in progress. Feed it every frame with [`Self::update`].
#[derive(Debug, Clone)]
pub struct CalibrationSession {
    started: f64,
    samples: [Vec<HeadAngles>; 3],
    result: Option<Result<Calibration, CalibrationError>>,
}

impl CalibrationSession {
    /// Starts a calibration at time `now` (seconds).
    pub fn new(now: f64) -> Self {
        Self {
            started: now,
            samples: Default::default(),
            result: None,
        }
    }

    /// Total duration of a calibration, in seconds.
    pub fn duration() -> f64 {
        (PREPARE_SECONDS + HOLD_SECONDS) * STEPS.len() as f64
    }

    /// Records the angles seen at `now` (`None` when no face is visible)
    /// and returns the current phase.
    pub fn update(&mut self, now: f64, angles: Option<HeadAngles>) -> CalibrationPhase {
        if let Some(result) = self.result {
            return CalibrationPhase::Done { result };
        }
        let elapsed = (now - self.started).max(0.0);
        let per_step = PREPARE_SECONDS + HOLD_SECONDS;
        let index = (elapsed / per_step) as usize;
        if index >= STEPS.len() {
            let result = self.finish();
            self.result = Some(result);
            return CalibrationPhase::Done { result };
        }
        let step = STEPS[index];
        let within = elapsed - index as f64 * per_step;
        if within < PREPARE_SECONDS {
            return CalibrationPhase::Prepare {
                step,
                remaining: (PREPARE_SECONDS - within) as f32,
            };
        }
        if let Some(angles) = angles {
            self.samples[index].push(angles);
        }
        CalibrationPhase::Hold {
            step,
            progress: ((within - PREPARE_SECONDS) / HOLD_SECONDS) as f32,
        }
    }

    fn finish(&self) -> Result<Calibration, CalibrationError> {
        let mut medians = [HeadAngles::default(); 3];
        for (i, samples) in self.samples.iter().enumerate() {
            medians[i] = median(samples).ok_or(CalibrationError::NoFace { step: STEPS[i] })?;
        }
        Calibration::from_positions(medians[0], medians[1], medians[2])
    }
}

/// Median of each angle separately; robust to a few bad frames.
fn median(samples: &[HeadAngles]) -> Option<HeadAngles> {
    if samples.is_empty() {
        return None;
    }
    let pick = |f: fn(&HeadAngles) -> f32| {
        let mut values: Vec<f32> = samples.iter().map(f).collect();
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    Some(HeadAngles {
        pitch_deg: pick(|a| a.pitch_deg),
        yaw_deg: pick(|a| a.yaw_deg),
        roll_deg: pick(|a| a.roll_deg),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn angles(pitch: f32, yaw: f32) -> HeadAngles {
        HeadAngles {
            pitch_deg: pitch,
            yaw_deg: yaw,
            roll_deg: 0.0,
        }
    }

    /// Runs a full session at 30 frames/s; `pose(step)` gives the angles held.
    fn run(pose: impl Fn(CalibrationStep) -> Option<HeadAngles>) -> CalibrationPhase {
        let mut session = CalibrationSession::new(10.0);
        let mut t = 10.0;
        let mut step = CalibrationStep::Neutral;
        loop {
            let phase = session.update(t, pose(step));
            match &phase {
                CalibrationPhase::Prepare { step: s, .. }
                | CalibrationPhase::Hold { step: s, .. } => step = *s,
                CalibrationPhase::Done { .. } => return phase,
            }
            t += 1.0 / 30.0;
        }
    }

    #[test]
    fn measures_amplitudes_and_signs() {
        // A camera where looking down decreases pitch and turning right
        // decreases yaw: signs must come out negative.
        let phase = run(|step| {
            Some(match step {
                CalibrationStep::Neutral => angles(14.0, 2.0),
                CalibrationStep::Down => angles(2.0, 2.5),
                CalibrationStep::Right => angles(13.0, -18.0),
            })
        });
        let CalibrationPhase::Done { result: Ok(c) } = phase else {
            panic!("calibration failed: {phase:?}")
        };
        assert_eq!((c.pitch0, c.yaw0), (14.0, 2.0));
        assert_eq!((c.pitch_sign, c.yaw_sign), (-1.0, -1.0));
        assert_eq!((c.pitch_amplitude, c.yaw_amplitude), (12.0, 20.0));

        // Head down is now positive, head right too.
        let down = c.relative(angles(4.0, 2.0));
        assert!((down.pitch - 10.0).abs() < 1e-5 && down.yaw.abs() < 1e-5);
        let right = c.relative(angles(14.0, -8.0));
        assert!((right.yaw - 10.0).abs() < 1e-5);
    }

    #[test]
    fn median_ignores_outliers() {
        let mut session = CalibrationSession::new(0.0);
        let mut t = 0.0;
        let mut i = 0;
        while !matches!(session.update(t, None), CalibrationPhase::Done { .. }) {
            // 1 frame in 10 is a wild value.
            let wild = i % 10 == 0;
            let step = ((t / (PREPARE_SECONDS + HOLD_SECONDS)) as usize).min(2);
            let a = match (step, wild) {
                (_, true) => angles(80.0, -80.0),
                (0, _) => angles(0.0, 0.0),
                (1, _) => angles(10.0, 0.0),
                _ => angles(0.0, 15.0),
            };
            session.update(t, Some(a));
            t += 1.0 / 30.0;
            i += 1;
        }
        let CalibrationPhase::Done { result: Ok(c) } = session.update(t, None) else {
            panic!()
        };
        assert_eq!((c.pitch_amplitude, c.yaw_amplitude), (10.0, 15.0));
    }

    #[test]
    fn small_movements_are_rejected() {
        let phase = run(|step| {
            Some(match step {
                CalibrationStep::Neutral => angles(0.0, 0.0),
                CalibrationStep::Down => angles(2.0, 0.0),
                CalibrationStep::Right => angles(0.0, 12.0),
            })
        });
        assert!(matches!(
            phase,
            CalibrationPhase::Done {
                result: Err(CalibrationError::TooSmall { .. })
            }
        ));
    }

    #[test]
    fn missing_face_names_the_step() {
        let phase = run(|step| (step != CalibrationStep::Right).then(|| angles(0.0, 0.0)));
        assert_eq!(
            phase,
            CalibrationPhase::Done {
                result: Err(CalibrationError::NoFace {
                    step: CalibrationStep::Right
                })
            }
        );
    }

    #[test]
    fn phases_follow_the_timeline() {
        let mut s = CalibrationSession::new(0.0);
        assert!(matches!(
            s.update(0.5, None),
            CalibrationPhase::Prepare {
                step: CalibrationStep::Neutral,
                ..
            }
        ));
        assert!(matches!(
            s.update(2.5, None),
            CalibrationPhase::Hold {
                step: CalibrationStep::Neutral,
                ..
            }
        ));
        assert!(matches!(
            s.update(3.7, None),
            CalibrationPhase::Prepare {
                step: CalibrationStep::Down,
                ..
            }
        ));
        assert!(matches!(
            s.update(CalibrationSession::duration() - 0.1, None),
            CalibrationPhase::Hold {
                step: CalibrationStep::Right,
                ..
            }
        ));
    }

    #[test]
    fn suggested_thresholds_follow_the_prototype() {
        let c = Calibration {
            pitch0: 0.0,
            yaw0: 0.0,
            roll0: 0.0,
            pitch_sign: 1.0,
            yaw_sign: 1.0,
            pitch_amplitude: 15.0,
            yaw_amplitude: 22.0,
        };
        let s = c.suggested_settings(GestureSettings::default());
        assert_eq!(s.start_deg, 7.0); // 15 x 0.45 = 6.75, rounded to the half
        assert_eq!(s.full_speed_deg, 15.0);
        assert_eq!(s.turn_deg, 15.0); // 22 x 0.7 = 15.4

        let tiny = Calibration {
            pitch_amplitude: 3.0,
            yaw_amplitude: 4.0,
            ..c
        };
        let s = tiny.suggested_settings(GestureSettings::default());
        assert_eq!(s.start_deg, 2.0);
        assert_eq!(s.full_speed_deg, 4.0);
        assert_eq!(s.turn_deg, 5.0);
    }

    #[test]
    fn recenter_moves_the_neutral() {
        let mut c = Calibration {
            pitch0: 0.0,
            yaw0: 0.0,
            roll0: 0.0,
            pitch_sign: 1.0,
            yaw_sign: -1.0,
            pitch_amplitude: 10.0,
            yaw_amplitude: 10.0,
        };
        c.recenter(angles(5.0, 3.0));
        let r = c.relative(angles(5.0, 3.0));
        assert_eq!((r.pitch, r.yaw), (0.0, 0.0));
        assert_eq!(c.yaw_sign, -1.0);
    }

    #[test]
    fn shifting_by_the_relative_pose_recentres() {
        let mut c = Calibration {
            pitch0: 10.0,
            yaw0: -4.0,
            roll0: 2.0,
            pitch_sign: -1.0,
            yaw_sign: -1.0,
            pitch_amplitude: 10.0,
            yaw_amplitude: 10.0,
        };
        let head = HeadAngles {
            pitch_deg: 3.0,
            yaw_deg: 6.0,
            roll_deg: -1.0,
        };
        let rel = c.relative(head);
        c.shift(rel);
        let after = c.relative(head);
        assert!(after.pitch.abs() < 1e-5 && after.yaw.abs() < 1e-5 && after.roll.abs() < 1e-5);
    }

    #[test]
    fn old_profiles_without_roll_still_load() {
        let json = r#"{"pitch0":1,"yaw0":2,"pitchSign":1,"yawSign":1,"pitchAmplitude":9,"yawAmplitude":12}"#;
        let c: Calibration = serde_json::from_str(json).unwrap();
        assert_eq!(c.roll0, 0.0);
    }
}
