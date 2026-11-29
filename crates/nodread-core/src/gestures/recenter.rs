//! Recentring without touching the computer: tilt the head sideways (ear
//! towards the shoulder) and hold; once the head is upright again and still,
//! that position becomes the new neutral. Roll is not used by any other
//! gesture, so this never conflicts with scrolling or turns.
//!
//! An automatic drift of the neutral was tried and removed: it slowly
//! cancelled a long, gentle scroll.

use super::engine::GestureSettings;

/// The tilt is abandoned if it falls below this fraction of the threshold.
const TILT_CANCEL: f32 = 0.6;
/// "Upright again" means a roll below this, in degrees.
const UPRIGHT_DEG: f32 = 5.0;
/// Time the head must stay upright before its position is taken, seconds.
const SETTLE_SECONDS: f64 = 0.4;
/// Give up if the head does not come back upright within this time.
const ARMED_TIMEOUT_SECONDS: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// Head tilted beyond the threshold since `since`.
    Holding {
        since: f64,
    },
    /// Hold completed; waiting for the head to be upright and still.
    Armed {
        armed_at: f64,
        upright_since: Option<f64>,
    },
}

/// What the tilt gesture is doing this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Tilt {
    None,
    /// Tilt being held, progress 0 to 1.
    Holding(f32),
    /// Hold done; the user should straighten up.
    WaitingUpright,
    /// Head upright and still: recentre now.
    Recenter,
}

#[derive(Debug, Clone)]
pub(crate) struct TiltRecenter {
    state: State,
}

impl TiltRecenter {
    pub fn new() -> Self {
        Self { state: State::Idle }
    }

    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    /// Whether a tilt gesture is under way.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.state != State::Idle
    }

    pub fn update(&mut self, now: f64, roll: f32, s: &GestureSettings) -> Tilt {
        let roll = roll.abs();
        match self.state {
            State::Idle => {
                if roll > s.tilt_deg {
                    self.state = State::Holding { since: now };
                    return Tilt::Holding(0.0);
                }
                Tilt::None
            }
            State::Holding { since } => {
                if roll < s.tilt_deg * TILT_CANCEL {
                    self.state = State::Idle;
                    return Tilt::None;
                }
                let progress = ((now - since) / (f64::from(s.tilt_hold_ms) / 1000.0)) as f32;
                if progress >= 1.0 {
                    self.state = State::Armed {
                        armed_at: now,
                        upright_since: None,
                    };
                    return Tilt::WaitingUpright;
                }
                Tilt::Holding(progress)
            }
            State::Armed {
                armed_at,
                upright_since,
            } => {
                if now - armed_at > ARMED_TIMEOUT_SECONDS {
                    self.state = State::Idle;
                    return Tilt::None;
                }
                if roll >= UPRIGHT_DEG {
                    self.state = State::Armed {
                        armed_at,
                        upright_since: None,
                    };
                    return Tilt::WaitingUpright;
                }
                let since = upright_since.unwrap_or(now);
                if now - since >= SETTLE_SECONDS {
                    self.state = State::Idle;
                    return Tilt::Recenter;
                }
                self.state = State::Armed {
                    armed_at,
                    upright_since: Some(since),
                };
                Tilt::WaitingUpright
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    fn run(t: &mut TiltRecenter, from: f64, seconds: f64, roll: f32) -> Vec<Tilt> {
        let s = GestureSettings::default();
        let mut out = Vec::new();
        let mut now = from;
        while now < from + seconds - 1e-9 {
            out.push(t.update(now, roll, &s));
            now += DT;
        }
        out
    }

    #[test]
    fn tilt_hold_then_upright_recentres_once() {
        let mut t = TiltRecenter::new();
        let held = run(&mut t, 0.0, 1.2, 20.0);
        assert!(matches!(held[15], Tilt::Holding(p) if (p - 0.5).abs() < 0.05));
        assert_eq!(*held.last().unwrap(), Tilt::WaitingUpright);
        let upright = run(&mut t, 1.2, 1.0, 1.0);
        let fired: Vec<_> = upright.iter().filter(|o| **o == Tilt::Recenter).collect();
        assert_eq!(fired.len(), 1);
        // Taken after the head has settled, not at the first upright frame.
        assert_eq!(upright[0], Tilt::WaitingUpright);
        assert!(!t.busy());
    }

    #[test]
    fn short_tilt_does_nothing() {
        let mut t = TiltRecenter::new();
        let mut out = run(&mut t, 0.0, 0.6, 20.0);
        out.extend(run(&mut t, 0.6, 1.0, 0.0));
        assert!(!out.contains(&Tilt::Recenter));
    }

    #[test]
    fn either_side_works() {
        let mut t = TiltRecenter::new();
        run(&mut t, 0.0, 1.2, -20.0);
        assert!(run(&mut t, 1.2, 1.0, 0.0).contains(&Tilt::Recenter));
    }

    #[test]
    fn armed_gesture_times_out() {
        let mut t = TiltRecenter::new();
        run(&mut t, 0.0, 1.2, 20.0);
        // Head stays tilted for too long: abandoned.
        run(&mut t, 1.2, 7.0, 20.0);
        // The timeout reset the state; it restarts holding, not recentring.
        let out = run(&mut t, 8.2, 0.3, 0.0);
        assert!(!out.contains(&Tilt::Recenter));
    }
}
