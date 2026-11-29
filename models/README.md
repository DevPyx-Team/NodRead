# Models

NodRead uses two neural networks from Google's
[MediaPipe Face Landmarker](https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker),
converted from TensorFlow Lite to ONNX so they can run on
[ONNX Runtime](https://onnxruntime.ai). Both are embedded in the application
binary at compile time.

| File | Role | Input | Output |
| --- | --- | --- | --- |
| `face_detector.onnx` | Finds the face in the whole image (BlazeFace, short range) | 1x128x128x3, RGB in [-1, 1] | 896 boxes with 6 keypoints, 896 scores |
| `face_landmarks_detector.onnx` | Places 478 points on a crop around the face | 1x256x256x3, RGB in [0, 1] | 478 (x, y, z) points, face presence score |

The reference 3D face and the landmark weights used for head-pose estimation
come from the same MediaPipe package and live in
`crates/nodread-core/src/vision/canonical.rs`.

## Origin

Source: `face_landmarker.task`, float16, version 1, from
<https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task>

| File | SHA-256 |
| --- | --- |
| `face_landmarker.task` | `64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff` |
| `face_detector.onnx` | `e061ebbbc9e84b5731527eed26dfab480c61b22f9a10d68b2059094932fe4383` |
| `face_landmarks_detector.onnx` | `39714bb2b6edaa23d35e81553cd75e50b56689dcd51a57e11bfd658d3f2b89dc` |

To reproduce or update the files, see `scripts/convert_models.py`. The
conversion uses [tf2onnx](https://github.com/onnx/tensorflow-onnx) (opset 17)
and then fixes the batch dimension to 1. Converted outputs match the original
TensorFlow Lite models to within 0.0003 on identical inputs.

## Licence

The models and the face geometry data are Copyright Google LLC and are
distributed under the Apache License 2.0 (see `LICENSE-APACHE-2.0` in this
folder). The conversion to ONNX is the only modification. The rest of NodRead
is under the MIT License.
