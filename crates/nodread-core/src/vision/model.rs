//! Loading the ONNX models embedded in the binary.

use std::sync::{Mutex, OnceLock};

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::{AutoDevicePolicy, GraphOptimizationLevel};

use super::Result;

/// Models are embedded at compile time so the app has no file to locate at
/// runtime. See `models/README.md` for their origin and licence.
pub(crate) const FACE_DETECTOR: &[u8] = include_bytes!("../../../../models/face_detector.onnx");
pub(crate) const FACE_LANDMARKS: &[u8] =
    include_bytes!("../../../../models/face_landmarks_detector.onnx");

/// ONNX Runtime allows a single environment per process: create it once and
/// keep it for the lifetime of the program.
fn environment() -> Result<&'static Environment> {
    static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
    static INIT: Mutex<()> = Mutex::new(());
    if let Some(env) = ENVIRONMENT.get() {
        return Ok(env);
    }
    let _guard = INIT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(env) = ENVIRONMENT.get() {
        return Ok(env);
    }
    let env = ort::init().with_name("nodread").build()?;
    Ok(ENVIRONMENT.get_or_init(|| env))
}

/// Creates an inference session tuned for low CPU usage: a fixed number of
/// threads and no busy-waiting between runs.
///
/// Execution stays on the CPU. By default `ort` sends work to Core ML on
/// macOS, but these models use an operator (PRelu) that Core ML cannot run,
/// so the graph gets split into dozens of pieces bouncing between the CPU and
/// the Neural Engine: measured 2.5 times slower than the CPU alone.
pub(crate) fn load(model: &[u8], threads: usize) -> Result<Session> {
    let session = Session::builder(environment()?)?
        .with_auto_device(AutoDevicePolicy::PreferCPU)
        .map_err(ort::Error::from)?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(ort::Error::from)?
        .with_intra_threads(threads.max(1))
        .map_err(ort::Error::from)?
        .with_inter_threads(1)
        .map_err(ort::Error::from)?
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(ort::Error::from)?
        .commit_from_memory(model)?;
    Ok(session)
}

pub(crate) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x.clamp(-100.0, 100.0)).exp())
}
