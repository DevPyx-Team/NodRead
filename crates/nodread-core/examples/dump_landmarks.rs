//! Prints the landmarks found in an image, one "x y z" line per point.
//! Usage: cargo run -p nodread-core --example dump_landmarks -- photo.png
use nodread_core::vision::{FaceTracker, Frame, TrackerConfig};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: dump_landmarks <image>");
    let img = image::open(&path).expect("readable image").to_rgb8();
    let frame = Frame {
        width: img.width(),
        height: img.height(),
        data: img.as_raw(),
    };
    let mut tracker = FaceTracker::new(TrackerConfig::default()).expect("models load");
    tracker.process(&frame).expect("inference");
    let obs = tracker.process(&frame).expect("inference").expect("a face");
    eprintln!("{:?}", obs.angles);
    for p in &obs.landmarks {
        println!("{} {} {}", p[0], p[1], p[2]);
    }
}
