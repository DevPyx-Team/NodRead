//! Measures, with the real camera, how steady the head angles are while the
//! head stays still: raw angles, angles filtered as in the app, and the
//! whole number the app displays. Nothing is recorded.
//!
//! Usage: cargo run --release -p nodread-core --example live_stability [seconds]

use std::time::{Duration, Instant};

use nodread_core::filter::OneEuroFilter;
use nodread_core::gestures::{DEFAULT_SMOOTHING, filter_params};
use nodread_core::vision::{Camera, CameraConfig, FaceTracker, TrackerConfig, request_permission};

fn stats(values: &[f32]) -> (f32, f32, f32) {
    let n = values.len().max(1) as f32;
    let mean = values.iter().sum::<f32>() / n;
    let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    let span = values.iter().cloned().fold(f32::MIN, f32::max)
        - values.iter().cloned().fold(f32::MAX, f32::min);
    (mean, std, span)
}

/// Frame-to-frame jitter: spread of the differences between consecutive
/// values. Unlike the overall spread, slow real movements barely affect it.
fn jitter(values: &[f32]) -> f32 {
    let diffs: Vec<f32> = values.windows(2).map(|w| w[1] - w[0]).collect();
    stats(&diffs).1
}

/// Same rule as the interface (src/lib/smooth.ts): the shown whole number
/// only changes when the value moves by more than 0.7 degree.
fn displayed_changes(values: &[f32]) -> usize {
    let mut shown: Option<f32> = None;
    let mut changes = 0;
    for &v in values {
        match shown {
            Some(s) if (v - s).abs() <= 0.7 => {}
            Some(_) => {
                changes += 1;
                shown = Some(v.round());
            }
            None => shown = Some(v.round()),
        }
    }
    changes
}

fn main() {
    let seconds: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    assert!(request_permission(), "camera access denied");
    let mut tracker = FaceTracker::new(TrackerConfig::default()).expect("models load");
    let mut camera = Camera::open(CameraConfig::default()).expect("camera opens");
    println!("Camera: {} ({})", camera.name(), camera.mode());
    println!("Keep your head still, facing the screen, for {seconds} s...");

    let params = filter_params(DEFAULT_SMOOTHING);
    let (mut fp, mut fy) = (OneEuroFilter::new(params), OneEuroFilter::new(params));
    let (mut raw_p, mut raw_y, mut out_p, mut out_y) = (vec![], vec![], vec![], vec![]);
    let mut times: Vec<f64> = vec![];
    let start = Instant::now();
    let mut lost = 0;
    while start.elapsed() < Duration::from_secs(seconds) {
        let frame = camera.next_frame().expect("frame");
        let t = start.elapsed().as_secs_f64();
        match tracker.process(&frame.as_frame()).expect("inference") {
            Some(obs) => {
                // The first second lets the tracker settle.
                let p = fp.filter(obs.angles.pitch_deg, t);
                let y = fy.filter(obs.angles.yaw_deg, t);
                if t > 1.0 {
                    times.push(t);
                    raw_p.push(obs.angles.pitch_deg);
                    raw_y.push(obs.angles.yaw_deg);
                    out_p.push(p);
                    out_y.push(y);
                }
            }
            None => lost += 1,
        }
    }

    // Optional: NODREAD_CSV=path writes "t,raw pitch,filtered pitch,raw yaw,filtered yaw"
    // (numbers only) to replay them through the interface's display code.
    if let Ok(path) = std::env::var("NODREAD_CSV") {
        let lines: Vec<String> = (0..raw_p.len())
            .map(|i| {
                format!(
                    "{},{},{},{},{}",
                    times[i], raw_p[i], out_p[i], raw_y[i], out_y[i]
                )
            })
            .collect();
        std::fs::write(&path, lines.join("\n")).expect("csv written");
    }

    println!("\nFrames with a face: {} (no face: {lost})", raw_p.len());
    for (name, raw, out) in [("Tilt", &raw_p, &out_p), ("Turn", &raw_y, &out_y)] {
        let (rm, rs, rspan) = stats(raw);
        let (fm, fs, fspan) = stats(out);
        println!(
            "{name}: raw ±{rs:.2}° (span {rspan:.2}°) → filtered ±{fs:.2}° (span {fspan:.2}°), \
             mean {rm:.1}° vs {fm:.1}°, displayed number changed {} times",
            displayed_changes(out)
        );
        println!(
            "      frame-to-frame jitter: raw {:.3}° → filtered {:.3}°",
            jitter(raw),
            jitter(out)
        );
    }
}
