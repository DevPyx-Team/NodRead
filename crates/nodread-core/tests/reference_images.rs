//! Runs the full vision pipeline on still images and compares the head
//! angles with those computed by Google's MediaPipe FaceLandmarker on the
//! same images (`scripts/reference_angles.py`).
//!
//! Test image: "Astronaut" (Eileen Collins), NASA, public domain, as shipped
//! with scikit-image.

use nodread_core::vision::{FaceTracker, Frame, TrackerConfig};

/// MediaPipe's own results move by about 2 degrees between variants of the
/// same photo, so a tighter bound would test noise.
const TOLERANCE_DEG: f32 = 2.5;

struct Case {
    file: &'static str,
    pitch: f32,
    yaw: f32,
    roll: f32,
}

const CASES: [Case; 2] = [
    Case {
        file: "astronaut.png",
        pitch: 14.91,
        yaw: 0.65,
        roll: -3.49,
    },
    Case {
        file: "astronaut_640x480.png",
        pitch: 13.81,
        yaw: -0.55,
        roll: -2.40,
    },
];

fn load(file: &str) -> image::RgbImage {
    let path = format!("{}/tests/fixtures/{file}", env!("CARGO_MANIFEST_DIR"));
    image::open(&path).expect("fixture image").to_rgb8()
}

#[test]
fn angles_match_mediapipe() {
    let mut tracker = FaceTracker::new(TrackerConfig::default()).unwrap();
    for case in &CASES {
        let img = load(case.file);
        let frame = Frame {
            width: img.width(),
            height: img.height(),
            data: img.as_raw(),
        };
        tracker.reset();
        let first = tracker.process(&frame).unwrap().expect("face detected");
        assert!(first.detected);

        // Following frames reuse the region predicted from the landmarks;
        // the estimate settles after a couple of frames.
        let mut steady = Vec::new();
        for _ in 0..8 {
            let obs = tracker.process(&frame).unwrap().expect("face tracked");
            assert!(!obs.detected);
            assert!(obs.presence > 0.9, "presence {}", obs.presence);
            assert_eq!(obs.landmarks.len(), 478);
            steady.push(obs.angles);
        }
        let steady = &steady[3..];

        for a in std::iter::once(&first.angles).chain(steady) {
            println!(
                "{}: pitch {:.2} (ref {:.2}), yaw {:.2} (ref {:.2}), roll {:.2} (ref {:.2})",
                case.file, a.pitch_deg, case.pitch, a.yaw_deg, case.yaw, a.roll_deg, case.roll
            );
            assert!(
                (a.pitch_deg - case.pitch).abs() < TOLERANCE_DEG,
                "{}: pitch",
                case.file
            );
            assert!(
                (a.yaw_deg - case.yaw).abs() < TOLERANCE_DEG,
                "{}: yaw",
                case.file
            );
            assert!(
                (a.roll_deg - case.roll).abs() < TOLERANCE_DEG,
                "{}: roll",
                case.file
            );
        }

        // Once settled, the same image gives the same angles to a fraction of a degree.
        let spread = |f: fn(&nodread_core::pose::HeadAngles) -> f32| {
            let values = steady.iter().map(f);
            values.clone().fold(f32::MIN, f32::max) - values.fold(f32::MAX, f32::min)
        };
        assert!(spread(|a| a.pitch_deg) < 0.3, "{}: pitch jitter", case.file);
        assert!(spread(|a| a.yaw_deg) < 0.3, "{}: yaw jitter", case.file);
    }
}

#[test]
fn blank_image_has_no_face() {
    let mut tracker = FaceTracker::new(TrackerConfig::default()).unwrap();
    let data = vec![128u8; 640 * 480 * 3];
    let frame = Frame {
        width: 640,
        height: 480,
        data: &data,
    };
    assert!(tracker.process(&frame).unwrap().is_none());
}

#[test]
fn mirrored_image_flips_yaw_and_roll() {
    let mut tracker = FaceTracker::new(TrackerConfig::default()).unwrap();
    let img = load("astronaut.png");
    let mirrored = image::imageops::flip_horizontal(&img);
    let run = |tracker: &mut FaceTracker, img: &image::RgbImage| {
        let frame = Frame {
            width: img.width(),
            height: img.height(),
            data: img.as_raw(),
        };
        tracker.reset();
        tracker.process(&frame).unwrap().expect("face").angles
    };
    let a = run(&mut tracker, &img);
    let b = run(&mut tracker, &mirrored);
    assert!((a.pitch_deg - b.pitch_deg).abs() < 1.5);
    assert!((a.roll_deg + b.roll_deg).abs() < 1.5);
    assert!((a.yaw_deg + b.yaw_deg).abs() < 2.5);
}
