//! Face landmarks with MediaPipe's face mesh model (478 points).

use ort::session::Session;
use ort::value::TensorRef;

use super::frame::{Frame, Region};
use super::model::{self, sigmoid};
use super::{Result, VisionError};

const INPUT_SIZE: usize = 256;
pub(crate) const NUM_LANDMARKS: usize = 478;

/// Outer corners of the eyes, used to keep the crop upright.
const RIGHT_EYE_OUTER: usize = 33;
const LEFT_EYE_OUTER: usize = 263;

pub(crate) struct Landmarks {
    /// Probability that the crop contains a face.
    pub presence: f32,
    /// Points in frame pixels; z is depth in the same scale as x
    /// (smaller is closer to the camera).
    pub points: Vec<[f32; 3]>,
}

impl Landmarks {
    /// Region for the next frame: the landmarks' extent (measured along the
    /// eye line) enlarged 1.5 times.
    pub fn next_region(&self) -> Region {
        let re = self.points[RIGHT_EYE_OUTER];
        let le = self.points[LEFT_EYE_OUTER];
        let angle = (le[1] - re[1]).atan2(le[0] - re[0]);
        let (s, c) = angle.sin_cos();
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &self.points {
            // Coordinates in the rotated frame.
            let u = p[0] * c + p[1] * s;
            let v = -p[0] * s + p[1] * c;
            min = [min[0].min(u), min[1].min(v)];
            max = [max[0].max(u), max[1].max(v)];
        }
        let (cu, cv) = ((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0);
        Region {
            center: [cu * c - cv * s, cu * s + cv * c],
            size: (max[0] - min[0]).max(max[1] - min[1]) * 1.5,
            angle,
        }
    }
}

pub(crate) struct FaceLandmarker {
    session: Session,
    input: Vec<f32>,
}

impl FaceLandmarker {
    pub fn new(threads: usize) -> Result<Self> {
        Ok(Self {
            session: model::load(model::FACE_LANDMARKS, threads)?,
            input: vec![0.0; INPUT_SIZE * INPUT_SIZE * 3],
        })
    }

    pub fn run(&mut self, frame: &Frame, region: &Region) -> Result<Landmarks> {
        region.extract(frame, INPUT_SIZE, 1.0 / 255.0, 0.0, &mut self.input);

        let input =
            TensorRef::from_array_view(([1usize, INPUT_SIZE, INPUT_SIZE, 3], &*self.input))?;
        let outputs = self.session.run(ort::inputs![input])?;
        let (_, raw) = outputs[0].try_extract_tensor::<f32>()?;
        let (_, presence) = outputs[1].try_extract_tensor::<f32>()?;
        if raw.len() != NUM_LANDMARKS * 3 || presence.is_empty() {
            return Err(VisionError::ModelOutput("face landmark tensor sizes"));
        }

        let z_scale = region.size / INPUT_SIZE as f32;
        let (triples, _) = raw.as_chunks::<3>();
        let points = triples
            .iter()
            .map(|p| {
                let [x, y] = region.to_frame(p[0], p[1], INPUT_SIZE);
                [x, y, p[2] * z_scale]
            })
            .collect();
        Ok(Landmarks {
            presence: sigmoid(presence[0]),
            points,
        })
    }
}
