//! The interface (TypeScript, `src/types.ts`) reads these types as JSON.
//! These tests pin the JSON shape so a change on one side is noticed.

use nodread_core::gestures::{
    Calibration, CalibrationError, CalibrationPhase, CalibrationStep, GestureEngine,
    GestureSettings, RelativePose,
};
use serde_json::{Value, json};

fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn settings_round_trip_in_camel_case() {
    let json = to_json(&GestureSettings::default());
    assert_eq!(json["startDeg"], json!(8.0));
    assert_eq!(json["holdMs"], json!(800));
    assert_eq!(json["previousEnabled"], json!(true));
    // Missing fields fall back to the defaults (older saved profiles).
    let partial: GestureSettings = serde_json::from_value(json!({ "turnDeg": 12.0 })).unwrap();
    assert_eq!(partial.turn_deg, 12.0);
    assert_eq!(partial.start_deg, 8.0);
}

#[test]
fn gesture_output_shapes() {
    let mut engine = GestureEngine::new(GestureSettings::default());
    engine.set_active(true);
    let pose = Some(RelativePose {
        pitch: 20.0,
        yaw: 0.0,
        roll: 0.0,
    });
    let mut out = engine.update(0.0, pose, false);
    for i in 1..30 {
        out = engine.update(f64::from(i) / 30.0, pose, false);
    }
    let json = to_json(&out);
    assert_eq!(json["activity"], json!({ "scrolling": { "down": true } }));
    assert!(json["scrollSpeed"].as_f64().unwrap() > 0.0);
    assert_eq!(json["hold"], Value::Null);

    // After the 250 ms fade-out that follows a scroll.
    engine.update(2.0, Some(RelativePose::default()), false);
    let idle = to_json(&engine.update(2.5, Some(RelativePose::default()), false));
    assert_eq!(idle["activity"], json!("idle"));
    let lost = to_json(&engine.update(2.1, None, false));
    assert_eq!(lost["activity"], json!("noFace"));

    // Half a second into a turn: still holding (the page turns at 0.8 s).
    for i in 0..15 {
        out = engine.update(
            3.0 + f64::from(i) / 30.0,
            Some(RelativePose {
                pitch: 0.0,
                yaw: 25.0,
                roll: 0.0,
            }),
            false,
        );
    }
    let json = to_json(&out);
    assert_eq!(json["activity"], json!({ "turning": { "action": "next" } }));
    assert_eq!(json["hold"]["kind"], json!("next"));
}

#[test]
fn calibration_phase_shapes() {
    let prepare = CalibrationPhase::Prepare {
        step: CalibrationStep::Down,
        remaining: 1.0,
    };
    assert_eq!(
        to_json(&prepare),
        json!({ "phase": "prepare", "step": "down", "remaining": 1.0 })
    );

    let c = Calibration {
        pitch0: 1.0,
        yaw0: 2.0,
        roll0: 0.0,
        pitch_sign: -1.0,
        yaw_sign: 1.0,
        pitch_amplitude: 10.0,
        yaw_amplitude: 20.0,
    };
    let done = to_json(&CalibrationPhase::Done { result: Ok(c) });
    assert_eq!(done["phase"], json!("done"));
    assert_eq!(done["result"]["Ok"]["pitchAmplitude"], json!(10.0));

    let failed = to_json(&CalibrationPhase::Done {
        result: Err(CalibrationError::NoFace {
            step: CalibrationStep::Right,
        }),
    });
    assert_eq!(
        failed["result"]["Err"],
        json!({ "kind": "noFace", "step": "right" })
    );
}
