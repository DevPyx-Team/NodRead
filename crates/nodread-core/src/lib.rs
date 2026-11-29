//! Core engine of NodRead.
//!
//! This crate is independent from the user interface. It hosts the camera
//! capture, face landmark inference, head-pose estimation, signal filtering
//! and gesture recognition. Keeping it UI-free makes it easy to unit
//! test and to drive from the command-line examples in `examples/`.

pub mod filter;
pub mod gestures;
pub mod pose;
pub mod vision;

/// Version of the core crate, as declared in `Cargo.toml`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
