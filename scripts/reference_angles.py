#!/usr/bin/env python3
"""Computes reference head angles with Google's MediaPipe on test images.

The Rust test `crates/nodread-core/tests/reference_images.rs` checks that
NodRead finds the same angles as MediaPipe itself. This script regenerates the
test images and prints the reference values to copy into that test.

Requirements (Python 3.10 to 3.12):
    python3 -m venv .venv
    .venv/bin/pip install mediapipe scikit-image pillow

Usage:
    .venv/bin/python scripts/reference_angles.py path/to/face_landmarker.task

The task file can be downloaded from
https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path

import mediapipe as mp
import numpy as np
from PIL import Image
from skimage import data

FIXTURES = Path(__file__).resolve().parent.parent / "crates" / "nodread-core" / "tests" / "fixtures"


def variants() -> dict[str, Image.Image]:
    """The "Astronaut" photo (NASA, public domain) and a webcam-like framing."""
    photo = Image.fromarray(data.astronaut())
    webcam = Image.new("RGB", (640, 480), (40, 40, 40))
    webcam.paste(photo.resize((420, 420)), (160, 40))
    return {"astronaut.png": photo, "astronaut_640x480.png": webcam}


def angles(matrix: np.ndarray) -> tuple[float, float, float]:
    """Same formulas as the prototype, on the column-major matrix."""
    m = matrix.T.flatten()
    pitch = math.degrees(math.atan2(m[6], m[10]))
    yaw = math.degrees(math.asin(max(-1.0, min(1.0, -m[2]))))
    roll = math.degrees(math.atan2(m[1], m[0]))
    return pitch, yaw, roll


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("task", type=Path, help="path to face_landmarker.task")
    args = parser.parse_args()

    options = mp.tasks.vision.FaceLandmarkerOptions(
        base_options=mp.tasks.BaseOptions(model_asset_path=str(args.task)),
        output_facial_transformation_matrixes=True,
        num_faces=1,
    )
    landmarker = mp.tasks.vision.FaceLandmarker.create_from_options(options)
    FIXTURES.mkdir(parents=True, exist_ok=True)
    for name, image in variants().items():
        image.save(FIXTURES / name)
        result = landmarker.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=np.asarray(image)))
        pitch, yaw, roll = angles(np.asarray(result.facial_transformation_matrixes[0]))
        print(f"{name}: pitch {pitch:.2f}, yaw {yaw:.2f}, roll {roll:.2f}")


if __name__ == "__main__":
    main()
