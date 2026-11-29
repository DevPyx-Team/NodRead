//! Chains detection, landmarks and geometry, frame after frame.

use serde::Serialize;

use super::Result;
use super::detector::FaceDetector;
use super::frame::{Frame, Region};
use super::geometry::{self, DEFAULT_VERTICAL_FOV_DEG};
use super::landmarker::FaceLandmarker;
use crate::pose::{HeadAngles, angles_from_rotation};

#[derive(Debug, Clone, Copy)]
pub struct TrackerConfig {
    /// Below this landmark presence score, the face is considered lost.
    pub min_presence: f32,
    /// Camera vertical field of view, used to correct off-centre faces.
    pub vertical_fov_deg: f32,
    /// Inference threads per model. One is enough at 15-30 frames/s.
    pub threads: usize,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        Self {
            min_presence: 0.5,
            vertical_fov_deg: DEFAULT_VERTICAL_FOV_DEG,
            threads: 1,
        }
    }
}

/// What the tracker saw in one frame.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    /// Unfiltered head angles.
    pub angles: HeadAngles,
    /// Confidence that a face is present, 0 to 1.
    pub presence: f32,
    /// Whether the face detector had to run for this frame.
    pub detected: bool,
    /// All landmarks in frame pixels (x, y, z).
    #[serde(skip)]
    pub landmarks: Vec<[f32; 3]>,
}

pub struct FaceTracker {
    config: TrackerConfig,
    detector: FaceDetector,
    landmarker: FaceLandmarker,
    region: Option<Region>,
}

impl FaceTracker {
    /// Loads both models. Takes a few hundred milliseconds.
    pub fn new(config: TrackerConfig) -> Result<Self> {
        Ok(Self {
            config,
            detector: FaceDetector::new(config.threads)?,
            landmarker: FaceLandmarker::new(config.threads)?,
            region: None,
        })
    }

    /// Forgets the tracked face; the next frame runs the detector.
    pub fn reset(&mut self) {
        self.region = None;
    }

    /// Processes one frame. Returns `None` when no face is visible.
    pub fn process(&mut self, frame: &Frame) -> Result<Option<Observation>> {
        // Try the region predicted from the previous frame first; if the face
        // moved out of it, fall back to a full detection on the same frame.
        if let Some(region) = self.region
            && let Some(obs) = self.observe(frame, &region, false)?
        {
            return Ok(Some(obs));
        }
        self.region = None;
        let Some(detection) = self.detector.detect(frame)? else {
            return Ok(None);
        };
        self.observe(frame, &detection.region(), true)
    }

    fn observe(
        &mut self,
        frame: &Frame,
        region: &Region,
        detected: bool,
    ) -> Result<Option<Observation>> {
        let landmarks = self.landmarker.run(frame, region)?;
        if landmarks.presence < self.config.min_presence {
            self.region = None;
            return Ok(None);
        }
        let size = [frame.width as f32, frame.height as f32];
        let Some(rotation) =
            geometry::head_rotation(&landmarks.points, size, self.config.vertical_fov_deg)
        else {
            self.region = None;
            return Ok(None);
        };
        self.region = Some(landmarks.next_region());
        Ok(Some(Observation {
            angles: angles_from_rotation(&rotation),
            presence: landmarks.presence,
            detected,
            landmarks: landmarks.points,
        }))
    }
}
