//! Measures the tracking time per frame on a still image.
//!
//! Usage: cargo run --release -p nodread-core --example bench -- photo.png [threads]

use std::time::Instant;

use nodread_core::vision::{FaceTracker, Frame, TrackerConfig};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: bench <image> [threads]");
    let threads = args.next().and_then(|t| t.parse().ok()).unwrap_or(1);

    let img = image::open(&path).expect("readable image").to_rgb8();
    let frame = Frame {
        width: img.width(),
        height: img.height(),
        data: img.as_raw(),
    };
    let config = TrackerConfig {
        threads,
        ..TrackerConfig::default()
    };
    let mut tracker = FaceTracker::new(config).expect("models load");

    let t = Instant::now();
    tracker.process(&frame).expect("inference");
    println!(
        "first frame (detector + landmarks): {:.1} ms",
        t.elapsed().as_secs_f64() * 1e3
    );

    let n = 200;
    let t = Instant::now();
    for _ in 0..n {
        tracker.process(&frame).expect("inference");
    }
    let per_frame = t.elapsed().as_secs_f64() * 1e3 / n as f64;
    println!("tracking: {per_frame:.2} ms per frame ({threads} thread(s))");
    for fps in [15.0, 30.0] {
        println!(
            "  at {fps} frames/s: {:.0} % of one CPU core",
            per_frame * fps / 10.0
        );
    }
}
