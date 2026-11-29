//! One Euro filter: smooths a noisy signal while keeping latency low.
//!
//! When the head is still, the filter cuts high frequencies hard and removes
//! jitter. When the head moves quickly, the cutoff rises with the speed so the
//! output follows without lag. Reference: Casiez, Roussel and Vogel, CHI 2012.

use std::f32::consts::TAU;

/// Tuning of a [`OneEuroFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OneEuroParams {
    /// Cutoff frequency (Hz) when the signal is still. Lower means smoother.
    pub min_cutoff: f32,
    /// How much the cutoff rises with speed. Higher means less lag.
    pub beta: f32,
    /// Cutoff frequency (Hz) used to smooth the speed estimate itself.
    pub derivative_cutoff: f32,
}

impl Default for OneEuroParams {
    /// Values tuned for head angles in degrees sampled at 15 to 30 Hz:
    /// steady when the head is still, close to no lag as soon as it moves.
    fn default() -> Self {
        Self {
            min_cutoff: 1.0,
            beta: 0.4,
            derivative_cutoff: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct State {
    value: f32,
    derivative: f32,
    timestamp: f64,
}

/// Filters one scalar signal. Use one instance per signal (pitch, yaw...).
#[derive(Debug, Clone)]
pub struct OneEuroFilter {
    params: OneEuroParams,
    state: Option<State>,
}

impl OneEuroFilter {
    pub fn new(params: OneEuroParams) -> Self {
        Self {
            params,
            state: None,
        }
    }

    pub fn params(&self) -> OneEuroParams {
        self.params
    }

    pub fn set_params(&mut self, params: OneEuroParams) {
        self.params = params;
    }

    /// Forgets the history, for example after the face was lost.
    pub fn reset(&mut self) {
        self.state = None;
    }

    /// Feeds a new sample taken at `timestamp` (seconds, increasing) and
    /// returns the filtered value.
    pub fn filter(&mut self, value: f32, timestamp: f64) -> f32 {
        let Some(prev) = self.state else {
            self.state = Some(State {
                value,
                derivative: 0.0,
                timestamp,
            });
            return value;
        };

        let dt = (timestamp - prev.timestamp) as f32;
        if dt <= 0.0 {
            return prev.value;
        }

        let raw_derivative = (value - prev.value) / dt;
        let derivative = lerp(
            prev.derivative,
            raw_derivative,
            alpha(self.params.derivative_cutoff, dt),
        );
        let cutoff = self.params.min_cutoff + self.params.beta * derivative.abs();
        let filtered = lerp(prev.value, value, alpha(cutoff, dt));

        self.state = Some(State {
            value: filtered,
            derivative,
            timestamp,
        });
        filtered
    }
}

/// Smoothing factor of a first-order low-pass filter.
fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (TAU * cutoff);
    1.0 / (1.0 + tau / dt)
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    #[test]
    fn first_sample_passes_through() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        assert_eq!(f.filter(12.5, 0.0), 12.5);
    }

    #[test]
    fn constant_signal_stays_constant() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        for i in 0..100 {
            let out = f.filter(3.0, i as f64 * DT);
            assert!((out - 3.0).abs() < 1e-5);
        }
    }

    #[test]
    fn jitter_is_reduced() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        let mut max_out: f32 = 0.0;
        for i in 0..300 {
            // +/- 0.5 degree alternating noise around zero.
            let noisy = if i % 2 == 0 { 0.5 } else { -0.5 };
            let out = f.filter(noisy, i as f64 * DT);
            if i > 30 {
                max_out = max_out.max(out.abs());
            }
        }
        assert!(max_out < 0.2, "residual jitter {max_out}");
    }

    #[test]
    fn step_is_followed_quickly() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        f.filter(0.0, 0.0);
        let mut out = 0.0;
        // Half a second after a 15 degree head movement.
        for i in 1..=15 {
            out = f.filter(15.0, i as f64 * DT);
        }
        assert!(out > 14.0, "output only reached {out}");
    }

    #[test]
    fn reset_forgets_history() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        f.filter(10.0, 0.0);
        f.reset();
        assert_eq!(f.filter(-4.0, 1.0), -4.0);
    }

    #[test]
    fn repeated_timestamp_returns_previous_value() {
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        f.filter(1.0, 0.0);
        assert_eq!(f.filter(50.0, 0.0), 1.0);
    }

    #[test]
    fn real_movements_show_up_quickly() {
        // A deliberate 10 degree head movement must reach 90 % within
        // 200 ms: smoothing removes jitter, not reality.
        let mut f = OneEuroFilter::new(OneEuroParams::default());
        f.filter(0.0, 0.0);
        let mut reached = None;
        for i in 1..=30 {
            let t = i as f64 * DT;
            if f.filter(10.0, t) >= 9.0 {
                reached = Some(t);
                break;
            }
        }
        let t = reached.expect("never reached 90 %");
        assert!(t <= 0.2, "took {t:.3} s");
    }
}
