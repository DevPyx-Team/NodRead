//! Head rotation from face landmarks.
//!
//! We look for the rotation that best aligns a reference 3D face (the
//! "canonical" face from MediaPipe, in centimetres) with the observed
//! landmarks: a weighted orthogonal Procrustes fit, solved in closed form with
//! an SVD. Only stable points take part (forehead, nose, eye corners,
//! cheekbones), so talking or smiling does not move the result.
//!
//! A webcam sits close to the face, so perspective matters: a face above the
//! image centre is seen from below. Like MediaPipe's geometry pipeline (which
//! this module ports), the landmarks are first "unprojected" into 3D camera
//! space with a pinhole camera model, estimating the face's depth from its
//! apparent size in two passes.

use nalgebra::{Matrix3, Vector3};

use super::canonical::BASIS;

/// Vertical field of view assumed for the webcam, as in MediaPipe.
pub(crate) const DEFAULT_VERTICAL_FOV_DEG: f32 = 63.0;

/// Number of face mesh points (the last 10 of the 478 landmarks are irises).
const MESH_POINTS: usize = 468;

/// Near plane of the virtual camera. Any value works; MediaPipe uses 1.
const NEAR: f32 = 1.0;

/// Estimates the head rotation in camera space (x right, y up, z towards the
/// viewer).
///
/// `points` are the landmarks in frame pixels (x right, y down, z depth in
/// the same scale as x, smaller is closer). Returns `None` for degenerate
/// input.
pub(crate) fn head_rotation(
    points: &[[f32; 3]],
    frame_size: [f32; 2],
    vertical_fov_deg: f32,
) -> Option<Matrix3<f32>> {
    if points.len() < MESH_POINTS {
        return None;
    }
    let [width, height] = frame_size;
    let height_at_near = 2.0 * NEAR * (vertical_fov_deg.to_radians() / 2.0).tan();
    let width_at_near = height_at_near * width / height;

    // Screen space: positions on the virtual camera's near plane, y up.
    let to_screen = |p: &[f32; 3]| {
        Vector3::new(
            (p[0] / width - 0.5) * width_at_near,
            (0.5 - p[1] / height) * height_at_near,
            p[2] / width * width_at_near,
        )
    };
    let depth_offset = points[..MESH_POINTS]
        .iter()
        .map(|p| to_screen(p).z)
        .sum::<f32>()
        / MESH_POINTS as f32;
    let screen: Vec<Vector3<f32>> = BASIS
        .iter()
        .map(|b| to_screen(&points[b.landmark]))
        .collect();

    // Pass 1: the depth is unknown; fit the flat landmarks to get a first
    // idea of the face's size, hence its distance.
    let flat: Vec<Vector3<f32>> = screen
        .iter()
        .map(|p| Vector3::new(p.x, p.y, -p.z))
        .collect();
    let first_scale = fit(&flat)?.scale;
    // Pass 2: unproject with that distance and refine.
    let second_scale = fit(&unproject(&screen, depth_offset, first_scale))?.scale;
    // Final: unproject with the refined distance and keep the rotation.
    let metric = unproject(&screen, depth_offset, first_scale * second_scale);
    let rotation = fit(&metric)?.rotation;
    rotation.iter().all(|v| v.is_finite()).then_some(rotation)
}

/// Moves screen-space points into 3D camera space, for a face whose scale
/// relative to the canonical face is `scale`.
fn unproject(screen: &[Vector3<f32>], depth_offset: f32, scale: f32) -> Vec<Vector3<f32>> {
    screen
        .iter()
        .map(|p| {
            let depth = (p.z - depth_offset + NEAR) / scale;
            Vector3::new(p.x * depth / NEAR, p.y * depth / NEAR, -depth)
        })
        .collect()
}

struct Fit {
    scale: f32,
    rotation: Matrix3<f32>,
}

/// Weighted Procrustes: finds `scale` and `rotation` so that
/// `scale * rotation * canonical + translation` best matches `observed`.
/// `observed[i]` corresponds to `BASIS[i]`.
fn fit(observed: &[Vector3<f32>]) -> Option<Fit> {
    let total: f32 = BASIS.iter().map(|b| b.weight).sum();
    let mean_ref: Vector3<f32> = BASIS
        .iter()
        .map(|b| Vector3::from(b.position) * (b.weight / total))
        .sum();

    let mut covariance = Matrix3::zeros();
    let mut spread = 0.0;
    for (b, o) in BASIS.iter().zip(observed) {
        let r = Vector3::from(b.position) - mean_ref;
        covariance += b.weight * o * r.transpose();
        spread += b.weight * r.norm_squared();
    }

    let svd = covariance.svd(true, true);
    let (u, v_t) = (svd.u?, svd.v_t?);
    // Guard against reflections: a rotation has determinant +1.
    let d = (u * v_t).determinant().signum();
    let rotation = u * Matrix3::from_diagonal(&Vector3::new(1.0, 1.0, d)) * v_t;

    let mut aligned = 0.0;
    for (b, o) in BASIS.iter().zip(observed) {
        let r = Vector3::from(b.position) - mean_ref;
        aligned += b.weight * (rotation * r).dot(o);
    }
    (spread > 0.0).then_some(Fit {
        scale: aligned / spread,
        rotation,
    })
}

#[cfg(test)]
mod tests {
    use nalgebra::Rotation3;

    use super::*;
    use crate::pose::angles_from_rotation;

    const FRAME: [f32; 2] = [640.0, 480.0];

    /// Renders the canonical face, rotated by `r` and placed at `position`
    /// (centimetres, camera looking towards -z), through a pinhole camera,
    /// the way the landmark model would report it.
    fn render(r: &Rotation3<f32>, position: Vector3<f32>) -> Vec<[f32; 3]> {
        let focal = (FRAME[1] / 2.0) / (DEFAULT_VERTICAL_FOV_DEG.to_radians() / 2.0).tan();
        let total: f32 = BASIS.iter().map(|b| b.weight).sum();
        let mean: Vector3<f32> = BASIS
            .iter()
            .map(|b| Vector3::from(b.position) * (b.weight / total))
            .sum();
        let mut points = vec![[0.0; 3]; 478];
        for b in &BASIS {
            let p = r * (Vector3::from(b.position) - mean) + position;
            let k = focal / -p.z;
            points[b.landmark] = [
                FRAME[0] / 2.0 + p.x * k,
                FRAME[1] / 2.0 - p.y * k,
                (position.z - p.z) * focal / -position.z,
            ];
        }
        points
    }

    /// Tilt first, then turn: `angles_from_rotation` recovers both exactly.
    fn rotation(pitch: f32, yaw: f32) -> Rotation3<f32> {
        Rotation3::from_axis_angle(&Vector3::y_axis(), yaw.to_radians())
            * Rotation3::from_axis_angle(&Vector3::x_axis(), pitch.to_radians())
    }

    fn estimate(points: &[[f32; 3]]) -> (f32, f32) {
        let r = head_rotation(points, FRAME, DEFAULT_VERTICAL_FOV_DEG).unwrap();
        let a = angles_from_rotation(&r);
        (a.pitch_deg, a.yaw_deg)
    }

    #[test]
    fn recovers_rotation_of_a_centred_face() {
        for (pitch, yaw) in [(0.0, 0.0), (15.0, 0.0), (0.0, -25.0), (-10.0, 20.0)] {
            let pts = render(&rotation(pitch, yaw), Vector3::new(0.0, 0.0, -50.0));
            let (p, y) = estimate(&pts);
            assert!((p - pitch).abs() < 0.5, "pitch {p} for {pitch}");
            assert!((y - yaw).abs() < 0.5, "yaw {y} for {yaw}");
        }
    }

    #[test]
    fn moving_the_head_without_turning_it_keeps_the_angles() {
        // 12 cm to the side and 8 cm up, 45 cm from the camera.
        let pts = render(&rotation(0.0, 0.0), Vector3::new(12.0, 8.0, -45.0));
        let (p, y) = estimate(&pts);
        assert!(p.abs() < 1.0, "pitch {p}");
        assert!(y.abs() < 1.0, "yaw {y}");
    }

    #[test]
    fn ignores_non_basis_landmarks() {
        let mut pts = render(&rotation(5.0, 5.0), Vector3::new(0.0, 0.0, -50.0));
        // Mouth landmarks move when talking; they must not matter.
        pts[13] = [9999.0, -9999.0, 0.0];
        pts[14] = [-9999.0, 9999.0, 0.0];
        let (_, y) = estimate(&pts);
        assert!((y - 5.0).abs() < 0.5, "yaw {y}");
    }

    #[test]
    fn too_few_points_is_rejected() {
        assert!(head_rotation(&[[0.0; 3]; 10], FRAME, DEFAULT_VERTICAL_FOV_DEG).is_none());
    }
}
