//! Head orientation extracted from a face transformation matrix.

use nalgebra::Matrix3;
use serde::{Deserialize, Serialize};

/// Orientation of the head, in degrees.
///
/// Signs depend on the camera; the calibration step measures them so the
/// rest of the pipeline never has to assume a convention.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadAngles {
    /// Up/down tilt.
    pub pitch_deg: f32,
    /// Left/right rotation.
    pub yaw_deg: f32,
    /// Sideways tilt (ear towards shoulder). Not used by gestures.
    pub roll_deg: f32,
}

/// Computes the angles from a 4x4 transformation matrix stored in
/// column-major order (the layout used by MediaPipe and WebGL).
///
/// Same formulas as the reference prototype:
/// `pitch = atan2(m[6], m[10])` and `yaw = asin(-m[2])`.
pub fn angles_from_matrix(m: &[f32; 16]) -> HeadAngles {
    let pitch = m[6].atan2(m[10]);
    let yaw = (-m[2]).clamp(-1.0, 1.0).asin();
    let roll = m[1].atan2(m[0]);
    HeadAngles {
        pitch_deg: pitch.to_degrees(),
        yaw_deg: yaw.to_degrees(),
        roll_deg: roll.to_degrees(),
    }
}

/// Same as [`angles_from_matrix`] for a 3x3 rotation matrix.
pub fn angles_from_rotation(r: &Matrix3<f32>) -> HeadAngles {
    let mut m = [0.0; 16];
    for col in 0..3 {
        for row in 0..3 {
            m[col * 4 + row] = r[(row, col)];
        }
    }
    m[15] = 1.0;
    angles_from_matrix(&m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Rotation3, Vector3};

    const EPSILON: f32 = 1e-4;

    fn identity() -> [f32; 16] {
        [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ]
    }

    /// Rotation around the X axis (head tilting), column-major.
    fn rotation_x(deg: f32) -> [f32; 16] {
        let (s, c) = deg.to_radians().sin_cos();
        [
            1.0, 0.0, 0.0, 0.0, //
            0.0, c, s, 0.0, //
            0.0, -s, c, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ]
    }

    /// Rotation around the Y axis (head turning), column-major.
    fn rotation_y(deg: f32) -> [f32; 16] {
        let (s, c) = deg.to_radians().sin_cos();
        [
            c, 0.0, -s, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            s, 0.0, c, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ]
    }

    #[test]
    fn identity_matrix_gives_neutral_pose() {
        let angles = angles_from_matrix(&identity());
        assert!(angles.pitch_deg.abs() < EPSILON);
        assert!(angles.yaw_deg.abs() < EPSILON);
        assert!(angles.roll_deg.abs() < EPSILON);
    }

    #[test]
    fn tilt_is_reported_as_pitch() {
        let angles = angles_from_matrix(&rotation_x(20.0));
        assert!((angles.pitch_deg - 20.0).abs() < EPSILON);
        assert!(angles.yaw_deg.abs() < EPSILON);
    }

    #[test]
    fn turn_is_reported_as_yaw() {
        let angles = angles_from_matrix(&rotation_y(-30.0));
        assert!(angles.pitch_deg.abs() < EPSILON);
        assert!((angles.yaw_deg + 30.0).abs() < EPSILON);
    }

    #[test]
    fn out_of_range_values_do_not_produce_nan() {
        let mut m = identity();
        m[2] = -1.000_01; // tiny numerical overshoot from the model
        let angles = angles_from_matrix(&m);
        assert!(angles.yaw_deg.is_finite());
    }

    #[test]
    fn rotation_matrix_matches_column_major_layout() {
        // Turn applied after the tilt: both angles are recovered exactly.
        let r = Rotation3::from_axis_angle(&Vector3::y_axis(), -7f32.to_radians())
            * Rotation3::from_axis_angle(&Vector3::x_axis(), 12f32.to_radians());
        let angles = angles_from_rotation(r.matrix());
        assert!((angles.yaw_deg + 7.0).abs() < 1e-3);
        assert!((angles.pitch_deg - 12.0).abs() < 1e-3);
    }
}
