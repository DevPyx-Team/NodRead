//! Acting on the reading app: smooth scrolling and page turns.
//!
//! Both run on their own threads so the camera loop is never slowed down:
//! - the [`Scroller`] turns a speed (pixels per second) into small scroll
//!   events 60 times per second, which looks smooth even when the camera
//!   runs at 15 frames per second;
//! - the [`ActionWorker`] performs page turns (keys, button, click), which
//!   can take a moment when a button has to be searched for.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use enigo::{Axis, Button, Coordinate, Direction, Enigo, Keyboard, Mouse};
use nodread_core::gestures::PageAction;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::keys;
use crate::platform::{self, AppInfo, PressError};
use crate::settings::Binding;

/// Lazily created input simulator (creating it can trigger the macOS
/// accessibility prompt, so only do it when actually needed).
struct Input {
    enigo: Option<Enigo>,
}

impl Input {
    fn new() -> Self {
        Self { enigo: None }
    }

    fn get(&mut self) -> Result<&mut Enigo, String> {
        if self.enigo.is_none() {
            self.enigo = Some(Enigo::new(&enigo::Settings::default()).map_err(|e| e.to_string())?);
        }
        self.enigo.as_mut().ok_or_else(|| "no input".to_string())
    }

    fn keys(&mut self, text: &str) -> Result<(), String> {
        let combo = keys::parse(text).ok_or_else(|| format!("unknown keys: {text}"))?;
        let enigo = self.get()?;
        for m in &combo.modifiers {
            enigo.key(*m, Direction::Press).map_err(|e| e.to_string())?;
        }
        let result = enigo
            .key(combo.key, Direction::Click)
            .map_err(|e| e.to_string());
        for m in combo.modifiers.iter().rev() {
            let _ = enigo.key(*m, Direction::Release);
        }
        result
    }

    /// Clicks at a screen position, then puts the pointer back.
    fn click(&mut self, x: f64, y: f64) -> Result<(), String> {
        let enigo = self.get()?;
        let back = enigo.location().ok();
        enigo
            .move_mouse(x.round() as i32, y.round() as i32, Coordinate::Abs)
            .map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(20));
        let result = enigo
            .button(Button::Left, Direction::Click)
            .map_err(|e| e.to_string());
        if let Some((bx, by)) = back {
            std::thread::sleep(Duration::from_millis(20));
            let _ = enigo.move_mouse(bx, by, Coordinate::Abs);
        }
        result
    }

    /// Wheel steps, for platforms without pixel scrolling.
    fn wheel(&mut self, steps: i32) -> Result<(), String> {
        self.get()?
            .scroll(steps, Axis::Vertical)
            .map_err(|e| e.to_string())
    }
}

// ------------------------------------------------------------------ scroll

const TICK: Duration = Duration::from_millis(16);
const IDLE_TICK: Duration = Duration::from_millis(50);
/// On platforms scrolling by wheel steps, pixels per step.
const PIXELS_PER_STEP: f64 = 40.0;

/// Scrolls the window under the pointer at a given speed.
pub struct Scroller {
    speed_bits: Arc<AtomicU32>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Scroller {
    pub fn new() -> Self {
        let speed_bits = Arc::new(AtomicU32::new(0f32.to_bits()));
        let running = Arc::new(AtomicBool::new(true));
        let (speed, alive) = (speed_bits.clone(), running.clone());
        let thread = std::thread::Builder::new()
            .name("scroller".into())
            .spawn(move || scroll_loop(&speed, &alive))
            .ok();
        Self {
            speed_bits,
            running,
            thread,
        }
    }

    /// Pixels per second; positive scrolls down, 0 stops.
    pub fn set_speed(&self, speed: f32) {
        self.speed_bits.store(speed.to_bits(), Ordering::Relaxed);
    }

    /// The speed last set (pixels per second).
    pub fn speed(&self) -> f32 {
        f32::from_bits(self.speed_bits.load(Ordering::Relaxed))
    }
}

impl Drop for Scroller {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn scroll_loop(speed: &AtomicU32, running: &AtomicBool) {
    let mut input = Input::new();
    let mut pending = 0.0f64;
    let mut pixel_scrolling = true;
    let mut last = std::time::Instant::now();
    while running.load(Ordering::Relaxed) {
        let v = f64::from(f32::from_bits(speed.load(Ordering::Relaxed)));
        let now = std::time::Instant::now();
        let dt = (now - last).as_secs_f64().min(0.1);
        last = now;
        if v == 0.0 {
            pending = 0.0;
            std::thread::sleep(IDLE_TICK);
            continue;
        }
        pending += v * dt;
        if pixel_scrolling {
            let step = pending.trunc() as i32;
            if step != 0 {
                if platform::scroll_pixels(step).is_ok() {
                    pending -= f64::from(step);
                } else {
                    pixel_scrolling = false;
                }
            }
        }
        if !pixel_scrolling {
            let steps = (pending / PIXELS_PER_STEP).trunc() as i32;
            if steps != 0 {
                let _ = input.wheel(steps);
                pending -= f64::from(steps) * PIXELS_PER_STEP;
            }
        }
        std::thread::sleep(TICK);
    }
}

// --------------------------------------------------------- end of page

/// How long the page must stay still, while NodRead scrolls it down, to
/// count as its end.
const STALL: Duration = Duration::from_millis(600);

/// Tells the end of a web page from its top no longer moving while NodRead
/// scrolls it down (web browsers expose no scroll bar).
#[derive(Debug, Default)]
struct StallDetector {
    last: Option<f64>,
    still_since: Option<Instant>,
}

impl StallDetector {
    /// `top`: where the top of the page is (screen units), if measurable.
    fn update(&mut self, scrolling_down: bool, top: Option<f64>, now: Instant) -> bool {
        let (true, Some(top)) = (scrolling_down, top) else {
            *self = Self::default();
            return false;
        };
        match self.last {
            Some(last) if (top - last).abs() < 0.5 => {
                now.duration_since(*self.still_since.get_or_insert(now)) >= STALL
            }
            _ => {
                self.last = Some(top);
                self.still_since = None;
                false
            }
        }
    }
}

/// Tells whether the reading app is scrolled to the bottom, for the
/// automatic next page: from its scroll bar when it exposes one, otherwise,
/// for a web page, from the page no longer moving while NodRead scrolls it.
/// Accessibility queries can be slow, so they run on their own thread, a
/// few times per second and only while asked to.
pub struct EndWatcher {
    /// Process id of the app to watch, 0 to stay idle.
    pid: Arc<AtomicI32>,
    scrolling_down: Arc<AtomicBool>,
    at_end: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EndWatcher {
    pub fn new() -> Self {
        let pid = Arc::new(AtomicI32::new(0));
        let at_end = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        let scrolling_down = Arc::new(AtomicBool::new(false));
        let (p, d, e, r) = (
            pid.clone(),
            scrolling_down.clone(),
            at_end.clone(),
            running.clone(),
        );
        let thread = std::thread::Builder::new()
            .name("page-end".into())
            .spawn(move || {
                let mut stall = StallDetector::default();
                while r.load(Ordering::Relaxed) {
                    let target = p.load(Ordering::Relaxed);
                    let end = match (target, platform::pointer_location()) {
                        (0, _) | (_, None) => {
                            stall = StallDetector::default();
                            false
                        }
                        (pid, Some((x, y))) => {
                            platform::scrolled_to_end(pid, x, y).unwrap_or_else(|| {
                                let top = platform::web_page_top(pid, x, y);
                                stall.update(d.load(Ordering::Relaxed), top, Instant::now())
                            })
                        }
                    };
                    e.store(end, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(200));
                }
            })
            .ok();
        Self {
            pid,
            scrolling_down,
            at_end,
            running,
            thread,
        }
    }

    /// Watches `pid` (or nothing with `None`); `scrolling_down`: NodRead
    /// is scrolling it down right now.
    pub fn watch(&self, pid: Option<i32>, scrolling_down: bool) {
        let pid = pid.unwrap_or(0);
        self.scrolling_down.store(scrolling_down, Ordering::Relaxed);
        if self.pid.swap(pid, Ordering::Relaxed) != pid {
            self.at_end.store(false, Ordering::Relaxed);
        }
    }

    /// Last known answer for the watched app.
    pub fn at_end(&self) -> bool {
        self.at_end.load(Ordering::Relaxed)
    }
}

impl Drop for EndWatcher {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// ------------------------------------------------------------- page turns

/// A page turn to perform in `app` with `binding`.
pub struct PageTurn {
    pub action: PageAction,
    pub app: Option<AppInfo>,
    pub binding: Binding,
}

/// Reported to the interface after each page turn.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageTurnResult {
    pub action: PageAction,
    pub ok: bool,
    /// `notFound`, `unsupported`, `noBinding` or an error text.
    pub error: Option<String>,
}

pub struct ActionWorker {
    sender: Option<Sender<PageTurn>>,
    thread: Option<JoinHandle<()>>,
}

impl ActionWorker {
    pub fn new(app: AppHandle) -> Self {
        let (sender, receiver) = mpsc::channel::<PageTurn>();
        let thread = std::thread::Builder::new()
            .name("actions".into())
            .spawn(move || {
                let mut input = Input::new();
                for turn in receiver {
                    let result = perform(&mut input, &turn);
                    let _ = app.emit(
                        "page-turned",
                        PageTurnResult {
                            action: turn.action,
                            ok: result.is_ok(),
                            error: result.err(),
                        },
                    );
                }
            })
            .ok();
        Self {
            sender: Some(sender),
            thread,
        }
    }

    pub fn send(&self, turn: PageTurn) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(turn);
        }
    }
}

impl Drop for ActionWorker {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn perform(input: &mut Input, turn: &PageTurn) -> Result<(), String> {
    match &turn.binding {
        Binding::None => Err("noBinding".into()),
        Binding::Keys { keys } => input.keys(keys),
        Binding::Position { x, y } => input.click(*x, *y),
        Binding::Button { element } => {
            let pid = turn.app.as_ref().map_or(0, |a| a.pid);
            match platform::press_element(pid, element) {
                Ok(_) => Ok(()),
                Err(PressError::NotPressable(frame)) => {
                    let (x, y) = frame.center();
                    input.click(x, y)
                }
                Err(PressError::NotFound) => Err("notFound".into()),
                Err(PressError::Unsupported) => Err("unsupported".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_stops_moving_while_scrolled_is_at_its_end() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut s = StallDetector::default();
        // The page moves: not the end.
        assert!(!s.update(true, Some(-500.0), at(0)));
        assert!(!s.update(true, Some(-540.0), at(200)));
        // It stops moving: the end, once still for long enough.
        assert!(!s.update(true, Some(-580.0), at(400)));
        assert!(!s.update(true, Some(-580.0), at(600)));
        assert!(!s.update(true, Some(-580.0), at(800)));
        assert!(s.update(true, Some(-580.0), at(1200)));
    }

    #[test]
    fn a_still_page_is_not_at_its_end_without_scrolling() {
        let t0 = Instant::now();
        let mut s = StallDetector::default();
        for ms in (0..2000).step_by(200) {
            assert!(!s.update(false, Some(-580.0), t0 + Duration::from_millis(ms)));
        }
        // Nothing to measure (top still on screen, pointer elsewhere): not the end.
        for ms in (2000..4000).step_by(200) {
            assert!(!s.update(true, None, t0 + Duration::from_millis(ms)));
        }
    }
}
