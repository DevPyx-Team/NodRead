//! From camera frames to head angles.
//!
//! Pipeline, per frame:
//! 1. [`detector`]: finds the face (only when it is not already tracked);
//! 2. [`landmarker`]: places 478 landmarks on a crop around the face;
//! 3. [`geometry`]: fits a reference 3D face to those landmarks to get the
//!    head rotation;
//! 4. [`tracker`] chains the steps and reuses the landmarks to position the
//!    next crop, so the detector rarely runs.

pub mod camera;
mod canonical;
mod detector;
mod frame;
mod geometry;
mod landmarker;
mod model;
mod tracker;

pub use camera::{Camera, CameraConfig, CameraInfo, list_cameras, request_permission};
pub use frame::{Frame, OwnedFrame};
pub use tracker::{FaceTracker, Observation, TrackerConfig};

/// Errors raised by the vision pipeline.
#[derive(Debug, thiserror::Error)]
pub enum VisionError {
    #[error("inference failed: {0}")]
    Inference(#[from] ort::Error),
    #[error("unexpected model output: {0}")]
    ModelOutput(&'static str),
    #[error("camera error: {0}")]
    Camera(String),
    #[error("camera access was denied")]
    CameraPermissionDenied,
}

impl From<nokhwa::NokhwaError> for VisionError {
    fn from(error: nokhwa::NokhwaError) -> Self {
        Self::Camera(error.to_string())
    }
}

pub type Result<T, E = VisionError> = std::result::Result<T, E>;
