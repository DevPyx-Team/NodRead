//! Stability under realistic camera noise: the same photo, with fresh
//! sensor-like noise on every frame, fed through the full pipeline (face
//! tracker, then the One Euro filter used by the app). The filtered angles
//! must be steadier than the raw ones and stay centred on the same value
//! (no bias), so what is shown remains true to the head position.

use nodread_core::filter::OneEuroFilter;
use nodread_core::gestures::{DEFAULT_SMOOTHING, filter_params};
use nodread_core::vision::{FaceTracker, Frame, TrackerConfig};

/// Small deterministic generator (no extra dependency).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / (u32::MAX >> 1) as f32
    }
}

fn stats(values: &[f32]) -> (f32, f32, f32) {
    let n = values.len() as f32;
    let mean = values.iter().sum::<f32>() / n;
    let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    let span = values.iter().cloned().fold(f32::MIN, f32::max)
        - values.iter().cloned().fold(f32::MAX, f32::min);
    (mean, std, span)
}

#[test]
fn filtered_angles_are_steadier_and_unbiased_under_camera_noise() {
    let path = format!(
        "{}/tests/fixtures/astronaut_640x480.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let image = image::open(&path).unwrap().to_rgb8();
    let mut tracker = FaceTracker::new(TrackerConfig::default()).unwrap();
    let params = filter_params(DEFAULT_SMOOTHING);
    let (mut fp, mut fy) = (OneEuroFilter::new(params), OneEuroFilter::new(params));
    let mut rng = Lcg(42);

    let (mut raw_p, mut raw_y, mut out_p, mut out_y) = (vec![], vec![], vec![], vec![]);
    // Three seconds at 30 frames per second.
    for i in 0..90 {
        // Sensor noise of +/- 8 levels on every channel, different each frame.
        let noisy: Vec<u8> = image
            .as_raw()
            .iter()
            .map(|&v| (f32::from(v) + (rng.next() - 0.5) * 16.0).clamp(0.0, 255.0) as u8)
            .collect();
        let frame = Frame {
            width: image.width(),
            height: image.height(),
            data: &noisy,
        };
        let obs = tracker.process(&frame).unwrap().expect("face visible");
        let t = f64::from(i) / 30.0;
        // Skip the first frames: the tracker settles on its crop.
        if i >= 10 {
            raw_p.push(obs.angles.pitch_deg);
            raw_y.push(obs.angles.yaw_deg);
        }
        let p = fp.filter(obs.angles.pitch_deg, t);
        let y = fy.filter(obs.angles.yaw_deg, t);
        if i >= 10 {
            out_p.push(p);
            out_y.push(y);
        }
    }

    for (name, raw, out) in [("pitch", &raw_p, &out_p), ("yaw", &raw_y, &out_y)] {
        let (raw_mean, raw_std, raw_span) = stats(raw);
        let (out_mean, out_std, out_span) = stats(out);
        println!(
            "{name}: raw mean {raw_mean:.2} std {raw_std:.3} span {raw_span:.2} | \
             filtered mean {out_mean:.2} std {out_std:.3} span {out_span:.2}"
        );
        // Steadier...
        assert!(out_std < raw_std, "{name}: filter did not reduce jitter");
        // ...well under one degree, so readings do not wander...
        assert!(out_span < 1.0, "{name}: filtered span {out_span}");
        // ...and still centred on what the camera sees.
        assert!(
            (out_mean - raw_mean).abs() < 0.2,
            "{name}: bias {}",
            out_mean - raw_mean
        );
    }
}
