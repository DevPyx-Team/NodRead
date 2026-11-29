<p align="center">
  <img src="app-icon.svg" width="96" height="96" alt="NodRead logo">
</p>

<h1 align="center">NodRead</h1>

<p align="center">
  Hands-free reading for comics, webtoons and long documents.<br>
  Tilt your head to scroll, turn it to change page. A webcam is all you need.
</p>

<p align="center">
  <a href="LICENSE">MIT License</a> ·
  macOS · Windows · Linux
</p>

---

## Overview

NodRead is a free, open-source desktop application that lets you read without
touching your keyboard or mouse. It follows the orientation of your head through
a regular webcam and turns small, deliberate movements into reading actions in
the application you are using: a browser, a PDF viewer, a comic reader.

- **Tilt down** to scroll. The further you tilt, the faster it scrolls.
- **Tilt up** to scroll back (optional).
- **Turn right and hold** to go to the next page; **turn left and hold** for the
  previous one.
- **Lean your head sideways and hold**, then straighten up, to make your current
  position the new reference ("recentre") without touching the computer.

NodRead tracks **head pose, not gaze**. Webcam gaze tracking proved too
imprecise for reading (around 18 % vertical error in our tests), whereas head
orientation can be measured to about one degree.

## Features

- **Guided calibration** (ten seconds, three positions) that adapts every
  threshold to your own movements and to any camera placement.
- **Per-application and per-website profiles.** For each reading app, or each
  site open in a browser, choose what "next page" and "previous page" do:
  - press **a button designated on screen**, found again through the platform
    accessibility API even when the page layout or the button's text changes;
  - press **a key combination**;
  - click **a fixed position** on screen;
  - or nothing.

  Scrolling can also be turned off for apps that show one page at a time.
- **Automatic next page** (optional): keep your head down once at the bottom of
  the page.
- **Simple settings, advanced when needed**: sensitivity presets (gentle,
  normal, responsive), gesture size, speed, hold time; thresholds, delays and
  smoothing in the advanced settings.
- **Reading overlay**, shown only in the apps and sites you added: a compact
  indicator (scrolling, page turn in progress, face lost), a tilt bar and a
  turn bar whose thresholds can be dragged directly, and an optional camera
  preview (face points only). Every element can be moved at any time, resized
  or hidden, and one shortcut hides or shows them all.
- **Menu bar / tray** popover with the live head position and quick actions.
- **Keyboard shortcuts** for everything, system-wide or only while NodRead is in
  front, all configurable.
- **Accessibility**: full keyboard navigation, screen reader labels, light, dark
  and system themes, larger text, high contrast, reduced motion, subtle sounds.
- **Power saving**: 15 frames per second by default, fewer when nobody is in
  front of the screen, camera off while the screen is locked.
- **Interface in French and English**, following the system language or chosen
  in the settings.

## Privacy

All processing happens on your computer. Camera frames are analysed in memory
and immediately discarded: nothing is recorded, nothing is sent over the
network, and there is no telemetry. The settings window never shows the camera
image, only the detected face points. To apply per-website profiles, NodRead
reads the address of the front tab while a browser is in front; only the site
name is kept, in memory, and it is saved only if you add that site in Apps.
The source code is open so you can verify it.

## Platform support

| | macOS (Apple Silicon) | Windows 10/11 | Linux (X11, Ubuntu 24.04+) |
| --- | --- | --- | --- |
| Head tracking, gestures, overlay | Yes | Yes | Yes |
| Scrolling | Pixel-smooth | Smooth wheel | Wheel steps |
| Key combination, fixed position | Yes | Yes | Yes |
| Designated button | Yes (Accessibility API) | Yes (UI Automation) | Not yet (AT-SPI planned) |
| Per-app profiles | Yes, and per website in browsers | Yes | Yes on X11; default profile on Wayland |
| Automatic next page at the bottom | Apps exposing their scroll bar; web pages in Chrome | Apps exposing their scroll pattern | Test page only |
| Pause while the screen is locked | Yes | Yes | Not yet |

Intel Macs are not supported: ONNX Runtime has no prebuilt binary for them in
the `ort` crate. The automatic next page needs to know that the page is
scrolled to the bottom: NodRead asks the reading app through the accessibility
interface, which most native apps and browsers answer. Chrome on macOS exposes
no scroll bar; there, NodRead follows the true position of the page's text and
takes the bottom as reached when the page no longer moves while it scrolls it.

### Permissions

- **Camera**: asked on first use. On macOS, in development mode, the request
  is made on behalf of the terminal or editor that started the app.
- **Accessibility** (macOS): needed to scroll and press keys or buttons in other
  apps. NodRead opens the right page of System Settings during the first
  launch. Unsigned builds must be allowed again after each rebuild.

## How it works

```
webcam ─► face detection ─► face landmarks ─► head pose (pitch, yaw, roll)
                                                     │
                                             One Euro filter
                                                     │
                gesture engine (calibration, presets, dwell, hold, lock)
                                                     │
            app in front ─► profile ─► scroll / keys / accessibility press
```

| Layer | Technology |
| --- | --- |
| Camera capture | [`nokhwa`](https://crates.io/crates/nokhwa), 640x480, newest frame only |
| Inference | [ONNX Runtime](https://onnxruntime.ai) through [`ort`](https://crates.io/crates/ort), with MediaPipe face detection and face landmark models (see [models/](models/README.md)) |
| Head pose | Port of MediaPipe's face geometry pipeline: perspective unprojection and weighted Procrustes fit on 33 stable landmarks; One Euro filter |
| Gestures | Pure state machines with hysteresis and fade-out (`crates/nodread-core/src/gestures`) |
| System actions | Core Graphics and AXUIElement (macOS), SendInput and UI Automation (Windows), X11 (Linux), [`enigo`](https://crates.io/crates/enigo) for keys and clicks |
| Interface | [Tauri 2](https://tauri.app), TypeScript without framework, Vite |

Head angles match those of MediaPipe's own implementation to within 0.5
degree on the reference images. Under simulated sensor noise, filtering brings
the tilt jitter from 0.28 to 0.10 degree (standard deviation) without bias, a
deliberate 10 degree movement still shows within 200 ms, and scrolling holds
when the head wobbles around the start threshold (see
`crates/nodread-core/tests/stability.rs` and the engine tests). Tracking takes
about 5.5 ms per frame on one core of an Apple M4 Pro (8 % of a core at 15
frames per second); the face detector only runs when the face is lost.

## Building from source

### Prerequisites

| Tool | Version | Purpose |
| --- | --- | --- |
| [Rust](https://www.rust-lang.org/tools/install) | stable (1.90 or later) | Core engine and desktop shell |
| [Node.js](https://nodejs.org) | 22 or later | Web interface tooling |

Install Rust with `rustup`, the official installer:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

On Windows, download and run `rustup-init.exe` from
[rustup.rs](https://rustup.rs) instead.

Platform-specific requirements:

- **macOS**: Apple Silicon, macOS 11 or later, and Xcode Command Line Tools
  (`xcode-select --install`).
- **Windows**: Microsoft C++ Build Tools ("Desktop development with C++") and
  WebView2 (preinstalled on Windows 10 and 11).
- **Linux** (Ubuntu 24.04, Debian 13 or newer: ONNX Runtime needs the C++
  library of GCC 14):

  ```sh
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
    libv4l-dev libclang-dev libdbus-1-dev pkg-config
  ```

See the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for other
distributions.

### Run in development mode

```sh
git clone https://github.com/DevPyx-Team/NodRead.git
cd NodRead
npm install
npm run app
```

The first build compiles all Rust dependencies and downloads ONNX Runtime; it
takes a few minutes, later builds are incremental.

### Common commands

| Command | Description |
| --- | --- |
| `npm run app` | Start the desktop app with live reload |
| `npm run app:build` | Build optimised installers into `target/release/bundle/` (on macOS, run it as `CI=true npm run app:build` to skip the Finder styling of the disk image) |
| `npm run dev` | Serve the interface alone in a browser, with sample data |
| `npm run lint` | Type-check and check the formatting of the interface |
| `npm test` | Run the interface unit tests |
| `npm run format` | Format the interface code |
| `cargo test --workspace` | Run the Rust test suite |
| `cargo clippy --workspace --all-targets` | Lint the Rust code |
| `cargo fmt --all` | Format the Rust code |
| `npm run icons` | Regenerate application icons from `app-icon.svg` |
| `cargo run --release -p nodread-core --example bench -- <image>` | Measure tracking time per frame on a photo |
| `cargo run -p nodread-core --example dump_landmarks -- <image>` | Print the 478 landmarks found in a photo |
| `cargo run --release -p nodread-core --example live_stability` | Measure how steady the angles are with the real camera |

When the interface is opened in a browser (`npm run dev`), every page works with
sample data; add `?theme=light` or `?theme=dark` to the address to force a
theme, and `?lang=fr` or `?lang=en` to force a language.

## Project structure

```
.
├── crates/nodread-core/   Engine, independent from the interface
│   ├── src/vision/        Camera, face detection, landmarks, head pose
│   ├── src/gestures/      Calibration, gesture rules, presets, recentring
│   ├── examples/          Command-line tools (benchmark, landmark dump)
│   └── tests/             Accuracy tests against MediaPipe, JSON contract
├── src-tauri/             Desktop shell
│   └── src/
│       ├── tracking.rs    Camera → gestures → actions loop
│       ├── actions.rs     Smooth scrolling and page turns
│       ├── platform/      macOS, Windows and Linux specifics
│       ├── settings.rs    Saved settings and per-app profiles
│       ├── sites.rs       Per-website profiles in browsers
│       ├── ui.rs          Windows (settings, overlay, picker, tray, test)
│       └── commands.rs    What the interface can call
├── src/                   Interface (TypeScript), root of the Vite build
│   ├── *.html             One page per window
│   ├── settings/          Settings window and first launch
│   ├── overlay/           Reading overlay (elements movable at any time), calibration
│   ├── picker/            Designating a button or a position
│   ├── tray/              Menu bar popover
│   ├── test/              Test page
│   ├── components/, lib/  Shared building blocks, translations
│   └── styles/            Design tokens and styles
├── models/                ONNX models, their origin and licence
├── scripts/               Model conversion and reference data (Python)
└── third_party/           Patched copies of dependencies (see their NOTICE)
```

## Roadmap

- Designating buttons on Linux through AT-SPI.
- Automatic next page on Linux.
- Code signing and notarisation of the macOS and Windows installers.
- Per-screen layouts for multi-monitor setups.

## Contributing

Contributions are welcome. Please open an issue to discuss significant changes
before submitting a pull request, and make sure `npm run lint`, `npm test`,
`cargo fmt`, `cargo clippy` and `cargo test` pass.

## License

NodRead is released under the [MIT License](LICENSE). The face models in
`models/` are Copyright Google LLC and distributed under the Apache License 2.0;
see [models/README.md](models/README.md). `third_party/block` is a patched copy
of the MIT-licensed `block` crate; see its
[NOTICE](third_party/block/NOTICE.md).
