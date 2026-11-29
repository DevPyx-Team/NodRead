//! Face detection with MediaPipe's short-range BlazeFace model.
//!
//! The model looks at a 128x128 version of the whole frame and scores 896
//! fixed "anchors" (candidate positions). Decoding follows the parameters of
//! MediaPipe's `face_detection_short_range` graph.

use ort::session::Session;
use ort::value::TensorRef;

use super::frame::{Frame, Region};
use super::model::{self, sigmoid};
use super::{Result, VisionError};

const INPUT_SIZE: usize = 128;
const NUM_ANCHORS: usize = 896;
const NUM_VALUES: usize = 16;
const MIN_SCORE: f32 = 0.5;
const MIN_SUPPRESSION_IOU: f32 = 0.3;

/// A detected face, in frame pixels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Detection {
    pub score: f32,
    /// Bounding box: centre and size.
    pub center: [f32; 2],
    pub size: [f32; 2],
    /// Right eye, left eye, nose tip, mouth, right ear, left ear
    /// ("right" is the person's right, so the left of the image).
    pub keypoints: [[f32; 2]; 6],
}

impl Detection {
    fn iou(&self, other: &Detection) -> f32 {
        let (a0, a1) = corners(self);
        let (b0, b1) = corners(other);
        let w = (a1[0].min(b1[0]) - a0[0].max(b0[0])).max(0.0);
        let h = (a1[1].min(b1[1]) - a0[1].max(b0[1])).max(0.0);
        let inter = w * h;
        let union = self.size[0] * self.size[1] + other.size[0] * other.size[1] - inter;
        if union > 0.0 { inter / union } else { 0.0 }
    }

    /// Region to crop for the landmark model: the box enlarged 1.5 times,
    /// squared, and rotated so the eyes are horizontal.
    pub fn region(&self) -> Region {
        let [re, le] = [self.keypoints[0], self.keypoints[1]];
        Region {
            center: self.center,
            size: self.size[0].max(self.size[1]) * 1.5,
            angle: (le[1] - re[1]).atan2(le[0] - re[0]),
        }
    }
}

fn corners(d: &Detection) -> ([f32; 2], [f32; 2]) {
    let half = [d.size[0] / 2.0, d.size[1] / 2.0];
    (
        [d.center[0] - half[0], d.center[1] - half[1]],
        [d.center[0] + half[0], d.center[1] + half[1]],
    )
}

pub(crate) struct FaceDetector {
    session: Session,
    anchors: Vec<[f32; 2]>,
    input: Vec<f32>,
}

impl FaceDetector {
    pub fn new(threads: usize) -> Result<Self> {
        Ok(Self {
            session: model::load(model::FACE_DETECTOR, threads)?,
            anchors: anchors(),
            input: vec![0.0; INPUT_SIZE * INPUT_SIZE * 3],
        })
    }

    /// Returns the most confident face, if any.
    pub fn detect(&mut self, frame: &Frame) -> Result<Option<Detection>> {
        // Letterbox: the whole frame, centred in a square, padded with black.
        let side = frame.width.max(frame.height) as f32;
        let region = Region {
            center: [frame.width as f32 / 2.0, frame.height as f32 / 2.0],
            size: side,
            angle: 0.0,
        };
        region.extract(frame, INPUT_SIZE, 2.0 / 255.0, -1.0, &mut self.input);

        let input =
            TensorRef::from_array_view(([1usize, INPUT_SIZE, INPUT_SIZE, 3], &*self.input))?;
        let outputs = self.session.run(ort::inputs![input])?;
        let (_, boxes) = outputs[0].try_extract_tensor::<f32>()?;
        let (_, scores) = outputs[1].try_extract_tensor::<f32>()?;
        if boxes.len() != NUM_ANCHORS * NUM_VALUES || scores.len() != NUM_ANCHORS {
            return Err(VisionError::ModelOutput("face detector tensor sizes"));
        }

        // Model coordinates are in 128-pixel units relative to each anchor.
        let to_frame = |nx: f32, ny: f32| {
            [
                region.center[0] + (nx - 0.5) * side,
                region.center[1] + (ny - 0.5) * side,
            ]
        };
        let mut candidates: Vec<Detection> = Vec::new();
        for (i, anchor) in self.anchors.iter().enumerate() {
            let score = sigmoid(scores[i]);
            if score < MIN_SCORE {
                continue;
            }
            let raw = &boxes[i * NUM_VALUES..(i + 1) * NUM_VALUES];
            let s = INPUT_SIZE as f32;
            let center = to_frame(raw[0] / s + anchor[0], raw[1] / s + anchor[1]);
            let size = [raw[2] / s * side, raw[3] / s * side];
            let mut keypoints = [[0.0; 2]; 6];
            for (k, kp) in keypoints.iter_mut().enumerate() {
                *kp = to_frame(
                    raw[4 + 2 * k] / s + anchor[0],
                    raw[5 + 2 * k] / s + anchor[1],
                );
            }
            candidates.push(Detection {
                score,
                center,
                size,
                keypoints,
            });
        }
        Ok(best_weighted(&candidates))
    }
}

/// Keeps the best candidate, averaged with the candidates overlapping it
/// (weighted by score), like MediaPipe's weighted non-maximum suppression.
fn best_weighted(candidates: &[Detection]) -> Option<Detection> {
    let best = *candidates
        .iter()
        .max_by(|a, b| a.score.total_cmp(&b.score))?;
    let mut total = 0.0;
    let mut merged = Detection {
        score: best.score,
        center: [0.0; 2],
        size: [0.0; 2],
        keypoints: [[0.0; 2]; 6],
    };
    for c in candidates
        .iter()
        .filter(|c| c.iou(&best) > MIN_SUPPRESSION_IOU)
    {
        let w = c.score;
        total += w;
        for j in 0..2 {
            merged.center[j] += w * c.center[j];
            merged.size[j] += w * c.size[j];
        }
        for (m, k) in merged.keypoints.iter_mut().zip(&c.keypoints) {
            m[0] += w * k[0];
            m[1] += w * k[1];
        }
    }
    for j in 0..2 {
        merged.center[j] /= total;
        merged.size[j] /= total;
    }
    for m in &mut merged.keypoints {
        m[0] /= total;
        m[1] /= total;
    }
    Some(merged)
}

/// Anchor centres (normalised 0..1) of the short-range model: a 16x16 grid
/// with 2 anchors per cell, then an 8x8 grid with 6 anchors per cell.
fn anchors() -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(NUM_ANCHORS);
    for (grid, per_cell) in [(16, 2), (8, 6)] {
        for y in 0..grid {
            for x in 0..grid {
                let center = [
                    (x as f32 + 0.5) / grid as f32,
                    (y as f32 + 0.5) / grid as f32,
                ];
                out.extend(std::iter::repeat_n(center, per_cell));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_layout_matches_model() {
        let a = anchors();
        assert_eq!(a.len(), NUM_ANCHORS);
        assert_eq!(a[0], [0.5 / 16.0, 0.5 / 16.0]);
        assert_eq!(a[1], a[0]);
        assert_eq!(a[512], [0.5 / 8.0, 0.5 / 8.0]);
        assert_eq!(a[895], [7.5 / 8.0, 7.5 / 8.0]);
    }

    fn detection(score: f32, x: f32) -> Detection {
        Detection {
            score,
            center: [x, 50.0],
            size: [20.0, 20.0],
            keypoints: [[x, 50.0]; 6],
        }
    }

    #[test]
    fn overlapping_candidates_are_merged() {
        let merged = best_weighted(&[detection(0.9, 100.0), detection(0.6, 102.0)]).unwrap();
        assert!(merged.center[0] > 100.0 && merged.center[0] < 101.0);
        assert_eq!(merged.score, 0.9);
    }

    #[test]
    fn distant_candidates_are_ignored() {
        let merged = best_weighted(&[detection(0.9, 100.0), detection(0.8, 300.0)]).unwrap();
        assert_eq!(merged.center[0], 100.0);
    }

    #[test]
    fn no_candidate_means_no_face() {
        assert!(best_weighted(&[]).is_none());
    }
}
