//! Gesture rules, ported from NodRead's first, browser-based prototype.
//!
//! - **Scrolling**: tilt beyond `start_deg` for `dwell_ms`, then scroll at a
//!   speed growing with the tilt until `full_speed_deg`, with a 400 ms ramp.
//!   Once started, it continues down to 75 % of `start_deg` (hysteresis) and
//!   fades out over 250 ms. Optionally, raising the head scrolls back up.
//! - **No scrolling during a turn** (|yaw| above 60 % of the turn threshold).
//! - **Page turns**: turn beyond `turn_deg` and hold for `hold_ms`. The head
//!   must come back near the centre (|yaw| below 40 %) before another turn.
//! - **Automatic next page** (off by default): at the bottom of the page, head
//!   still down for `end_hold_ms`.
//! - **Face lost**: everything stops at once.
//! - **Recentring** (see [`super::recenter`]): head tilted sideways and
//!   held, then upright again.

use serde::{Deserialize, Serialize};

use super::recenter::{Tilt, TiltRecenter};

/// Ramp-up time of the scrolling speed, in seconds.
const RAMP_SECONDS: f64 = 0.4;
/// Scrolling is suppressed above this fraction of the turn threshold.
const TURN_SUPPRESSES_SCROLL: f32 = 0.6;
/// The turn gesture re-arms below this fraction of the turn threshold.
const TURN_REARM: f32 = 0.4;
/// Pause in scrolling after an automatic page turn, in seconds.
const PAUSE_AFTER_AUTO_NEXT: f64 = 1.5;
/// Minimum speed, as a fraction of the maximum, once scrolling starts.
const MIN_SPEED_FRACTION: f32 = 0.15;
/// Hysteresis: a scroll under way only stops once the tilt falls below this
/// fraction of the start threshold, so small wobbles around the threshold do
/// not cut it.
const SCROLL_RELEASE: f32 = 0.75;
/// When a scroll ends (head raised), the speed fades out over this time
/// instead of stopping dead. Losing the face still stops at once.
const FADE_SECONDS: f64 = 0.25;

/// User settings. Defaults match the prototype.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GestureSettings {
    /// Tilting the head scrolls (off: only page turns, e.g. in an app that
    /// scrolls by itself or shows one page at a time).
    pub scroll_enabled: bool,
    /// Tilt (degrees) at which scrolling starts.
    pub start_deg: f32,
    /// Tilt (degrees) at which scrolling reaches full speed.
    pub full_speed_deg: f32,
    /// Full scrolling speed, in pixels per second.
    pub speed_px_s: f32,
    /// How long the tilt must be held before scrolling starts.
    pub dwell_ms: u32,
    /// Raising the head scrolls back up.
    pub scroll_up: bool,
    /// Head down scrolls up and head up scrolls down.
    pub invert: bool,
    /// Turn (degrees) needed for a page turn.
    pub turn_deg: f32,
    /// How long the turn must be held.
    pub hold_ms: u32,
    /// Turning right goes to the next page.
    pub next_enabled: bool,
    /// Turning left goes to the previous page.
    pub previous_enabled: bool,
    /// Keeping the head down at the bottom of the page goes to the next page.
    pub auto_next: bool,
    /// How long the head must stay down at the bottom of the page.
    pub end_hold_ms: u32,
    /// Tilting the head sideways and holding recentres.
    pub tilt_recenter: bool,
    /// Sideways tilt (degrees) needed to recentre.
    pub tilt_deg: f32,
    /// How long the sideways tilt must be held.
    pub tilt_hold_ms: u32,
}

impl Default for GestureSettings {
    fn default() -> Self {
        Self {
            scroll_enabled: true,
            start_deg: 8.0,
            full_speed_deg: 18.0,
            speed_px_s: 900.0,
            dwell_ms: 300,
            scroll_up: true,
            invert: false,
            turn_deg: 18.0,
            hold_ms: 800,
            next_enabled: true,
            previous_enabled: true,
            auto_next: false,
            end_hold_ms: 1500,
            tilt_recenter: true,
            tilt_deg: 15.0,
            tilt_hold_ms: 1000,
        }
    }
}

/// Head angles relative to the calibrated neutral position, smoothed and
/// oriented: positive pitch is head down, positive yaw is head turned right.
/// Roll (sideways tilt) is only used to recentre; its sign does not matter.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct RelativePose {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageAction {
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Activity {
    /// Face visible, nothing happening.
    Idle,
    /// No face: everything is stopped.
    NoFace,
    /// Scrolling down (`true`) or up (`false`).
    Scrolling { down: bool },
    /// A page-turn gesture is being held.
    Turning { action: PageAction },
    /// Recentring with a sideways tilt (see `hold` for its progress; without
    /// progress, the head should now straighten up).
    Recentering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HoldKind {
    Next,
    Previous,
    AutoNext,
    Recenter,
}

/// Progress of a gesture that triggers when held long enough.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct HoldProgress {
    pub kind: HoldKind,
    /// 0 to 1.
    pub progress: f32,
}

/// Result of one update.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GestureOutput {
    /// Scrolling speed in pixels per second; positive scrolls down.
    pub scroll_speed: f32,
    pub activity: Activity,
    pub hold: Option<HoldProgress>,
    /// A page turn triggered by this update.
    pub action: Option<PageAction>,
    /// Move the neutral position by this much (relative angles). The caller
    /// applies it to the calibration (see `Calibration::shift`).
    pub neutral_shift: Option<RelativePose>,
    /// The user deliberately recentred (tilt gesture) during this update.
    pub recentered: bool,
}

impl GestureOutput {
    fn stopped(activity: Activity) -> Self {
        Self {
            scroll_speed: 0.0,
            activity,
            hold: None,
            action: None,
            neutral_shift: None,
            recentered: false,
        }
    }
}

/// The gesture state machine. Call [`Self::update`] for every frame.
#[derive(Debug, Clone)]
pub struct GestureEngine {
    settings: GestureSettings,
    active: bool,
    scroll_dir: i8,
    scroll_since: f64,
    turn_dir: i8,
    turn_since: f64,
    turn_latched: bool,
    end_since: Option<f64>,
    tilt: TiltRecenter,
    /// Speed of the last scrolling frame, and the fade-out in progress.
    last_speed: f32,
    fade: Option<(f64, f32)>,
}

impl GestureEngine {
    pub fn new(settings: GestureSettings) -> Self {
        Self {
            settings,
            active: false,
            scroll_dir: 0,
            scroll_since: 0.0,
            turn_dir: 0,
            turn_since: 0.0,
            turn_latched: false,
            end_since: None,
            tilt: TiltRecenter::new(),
            last_speed: 0.0,
            fade: None,
        }
    }

    pub fn settings(&self) -> GestureSettings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: GestureSettings) {
        self.settings = settings;
    }

    /// Whether gestures produce actions. When inactive, the state is still
    /// tracked but nothing scrolls and no page turns.
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Advances the state machine.
    ///
    /// - `now`: time in seconds (any origin, increasing);
    /// - `pose`: relative angles, or `None` when no face is visible;
    /// - `at_page_end`: whether the content is scrolled to the bottom
    ///   (only used by the automatic next page).
    pub fn update(
        &mut self,
        now: f64,
        pose: Option<RelativePose>,
        at_page_end: bool,
    ) -> GestureOutput {
        let Some(pose) = pose else {
            self.scroll_dir = 0;
            self.turn_dir = 0;
            self.end_since = None;
            self.tilt.reset();
            self.last_speed = 0.0;
            self.fade = None;
            return GestureOutput::stopped(Activity::NoFace);
        };
        let s = self.settings;
        let mut out = GestureOutput::stopped(Activity::Idle);

        // 0. Sideways tilt to recentre. While it is under way, the other
        // gestures are paused (tilting the head also moves pitch and yaw).
        let tilt = if self.active && s.tilt_recenter {
            self.tilt.update(now, pose.roll, &s)
        } else {
            self.tilt.reset();
            Tilt::None
        };
        let tilting = tilt != Tilt::None;

        // 1. Scrolling: tilt beyond the threshold, held for the dwell time.
        let keep = s.start_deg * SCROLL_RELEASE;
        let mut dir: i8 = 0;
        if pose.pitch > s.start_deg || (self.scroll_dir == 1 && pose.pitch > keep) {
            dir = 1;
        } else if s.scroll_up
            && (pose.pitch < -s.start_deg || (self.scroll_dir == -1 && pose.pitch < -keep))
        {
            dir = -1;
        }
        if !s.scroll_enabled || pose.yaw.abs() > s.turn_deg * TURN_SUPPRESSES_SCROLL || tilting {
            dir = 0;
        }
        if dir != self.scroll_dir {
            self.scroll_dir = dir;
            self.scroll_since = now;
        }
        let dwell = f64::from(s.dwell_ms) / 1000.0;
        let held = now - self.scroll_since;
        let mut auto_next_running = false;
        if self.active && dir != 0 && held >= dwell {
            let span = (s.full_speed_deg - s.start_deg).max(0.5);
            let k = ((pose.pitch.abs() - s.start_deg) / span).clamp(0.0, 1.0);
            let ramp = ((held - dwell) / RAMP_SECONDS).min(1.0) as f32;
            let sign = if s.invert { -dir } else { dir };
            out.scroll_speed = f32::from(sign)
                * s.speed_px_s
                * (MIN_SPEED_FRACTION + (1.0 - MIN_SPEED_FRACTION) * k)
                * ramp;
            out.activity = Activity::Scrolling { down: sign > 0 };

            // 2. Bottom of the page, head still down: automatic next page.
            if s.auto_next && sign > 0 && at_page_end {
                auto_next_running = true;
                let since = *self.end_since.get_or_insert(now);
                let progress = ((now - since) / (f64::from(s.end_hold_ms) / 1000.0)) as f32;
                out.hold = Some(HoldProgress {
                    kind: HoldKind::AutoNext,
                    progress: progress.min(1.0),
                });
                if progress >= 1.0 {
                    self.end_since = None;
                    out.hold = None;
                    out.action = Some(PageAction::Next);
                    self.scroll_since = now + PAUSE_AFTER_AUTO_NEXT;
                    // The new page starts still: no fade-out carried over.
                    out.scroll_speed = 0.0;
                    self.last_speed = 0.0;
                    self.fade = None;
                }
            }
        }
        if !auto_next_running {
            self.end_since = None;
        }

        // Fade-out when a scroll ends naturally.
        if out.scroll_speed != 0.0 {
            self.last_speed = out.scroll_speed;
            self.fade = None;
        } else if !self.active {
            self.last_speed = 0.0;
            self.fade = None;
        } else {
            if self.last_speed != 0.0 {
                self.fade = Some((now, self.last_speed));
                self.last_speed = 0.0;
            }
            if let Some((since, from)) = self.fade {
                let left = 1.0 - ((now - since) / FADE_SECONDS) as f32;
                if left > 0.0 {
                    out.scroll_speed = from * left;
                    out.activity = Activity::Scrolling { down: from > 0.0 };
                } else {
                    self.fade = None;
                }
            }
        }

        // 3. Head turn held: next or previous page.
        let mut turn: i8 = 0;
        if s.next_enabled && pose.yaw > s.turn_deg {
            turn = 1;
        } else if s.previous_enabled && pose.yaw < -s.turn_deg {
            turn = -1;
        }
        if tilting {
            turn = 0;
        }
        if pose.yaw.abs() < s.turn_deg * TURN_REARM {
            self.turn_latched = false;
        }
        if turn != self.turn_dir {
            self.turn_dir = turn;
            self.turn_since = now;
        }
        if self.active && turn != 0 && !self.turn_latched {
            let action = if turn > 0 {
                PageAction::Next
            } else {
                PageAction::Previous
            };
            let progress = ((now - self.turn_since) / (f64::from(s.hold_ms) / 1000.0)) as f32;
            out.activity = Activity::Turning { action };
            if out.hold.is_none() {
                out.hold = Some(HoldProgress {
                    kind: if turn > 0 {
                        HoldKind::Next
                    } else {
                        HoldKind::Previous
                    },
                    progress: progress.min(1.0),
                });
            }
            if progress >= 1.0 {
                self.turn_latched = true;
                out.hold = None;
                out.action = Some(action);
            }
        }

        // 4. Recentring.
        match tilt {
            Tilt::None => {}
            Tilt::Holding(progress) => {
                out.activity = Activity::Recentering;
                out.hold = Some(HoldProgress {
                    kind: HoldKind::Recenter,
                    progress,
                });
            }
            Tilt::WaitingUpright => out.activity = Activity::Recentering,
            Tilt::Recenter => {
                out.activity = Activity::Recentering;
                out.neutral_shift = Some(pose);
                out.recentered = true;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    fn pose(pitch: f32, yaw: f32) -> Option<RelativePose> {
        Some(RelativePose {
            pitch,
            yaw,
            roll: 0.0,
        })
    }

    fn active_engine(settings: GestureSettings) -> GestureEngine {
        let mut engine = GestureEngine::new(settings);
        engine.set_active(true);
        engine
    }

    /// Feeds the same pose from `from` for `seconds`, returning every output.
    fn hold(
        engine: &mut GestureEngine,
        from: f64,
        seconds: f64,
        p: Option<RelativePose>,
        at_end: bool,
    ) -> Vec<(f64, GestureOutput)> {
        let mut out = Vec::new();
        let mut t = from;
        while t < from + seconds - 1e-9 {
            out.push((t, engine.update(t, p, at_end)));
            t += DT;
        }
        out
    }

    fn actions(outputs: &[(f64, GestureOutput)]) -> Vec<(f64, PageAction)> {
        outputs
            .iter()
            .filter_map(|(t, o)| o.action.map(|a| (*t, a)))
            .collect()
    }

    #[test]
    fn no_scrolling_when_turned_off() {
        let mut e = active_engine(GestureSettings {
            scroll_enabled: false,
            ..GestureSettings::default()
        });
        for (_, out) in hold(&mut e, 0.0, 2.0, pose(20.0, 0.0), false) {
            assert_eq!(out.scroll_speed, 0.0);
        }
    }

    #[test]
    fn small_tilt_does_not_scroll() {
        let mut e = active_engine(GestureSettings::default());
        let out = hold(&mut e, 0.0, 3.0, pose(7.5, 0.0), false);
        assert!(out.iter().all(|(_, o)| o.scroll_speed == 0.0));
        assert!(out.iter().all(|(_, o)| o.activity == Activity::Idle));
    }

    #[test]
    fn scrolling_waits_for_the_dwell_then_ramps_up() {
        let mut e = active_engine(GestureSettings::default());
        let out = hold(&mut e, 0.0, 1.5, pose(18.0, 0.0), false);
        for (t, o) in &out {
            if *t < 0.3 - 1e-9 {
                assert_eq!(o.scroll_speed, 0.0, "scrolled too early at {t}");
            }
        }
        // Halfway through the 400 ms ramp: half of full speed.
        let mid = out
            .iter()
            .find(|(t, _)| (*t - 0.5).abs() < DT / 2.0)
            .unwrap()
            .1;
        assert!(
            (mid.scroll_speed - 450.0).abs() < 40.0,
            "{}",
            mid.scroll_speed
        );
        // After the ramp, full speed (tilt at the full-speed threshold).
        let last = out.last().unwrap().1;
        assert!((last.scroll_speed - 900.0).abs() < 1e-3);
        assert_eq!(last.activity, Activity::Scrolling { down: true });
    }

    #[test]
    fn speed_grows_with_the_tilt() {
        let mut e = active_engine(GestureSettings::default());
        // Just past the start threshold: 15 % of full speed.
        let slow = hold(&mut e, 0.0, 2.0, pose(8.01, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert!((slow.scroll_speed - 0.15 * 900.0).abs() < 2.0);
        // Halfway between 8 and 18 degrees.
        let mid = hold(&mut e, 2.0, 2.0, pose(13.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert!((mid.scroll_speed - (0.15 + 0.85 * 0.5) * 900.0).abs() < 1.0);
        // Beyond full speed it stays at full speed.
        let max = hold(&mut e, 4.0, 2.0, pose(35.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert!((max.scroll_speed - 900.0).abs() < 1e-3);
    }

    #[test]
    fn raising_the_head_scrolls_up_only_when_enabled() {
        let mut e = active_engine(GestureSettings::default());
        let up = hold(&mut e, 0.0, 2.0, pose(-18.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert!(up.scroll_speed < 0.0);
        assert_eq!(up.activity, Activity::Scrolling { down: false });

        let mut e = active_engine(GestureSettings {
            scroll_up: false,
            ..GestureSettings::default()
        });
        let none = hold(&mut e, 0.0, 2.0, pose(-18.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert_eq!(none.scroll_speed, 0.0);
    }

    #[test]
    fn invert_swaps_directions() {
        let mut e = active_engine(GestureSettings {
            invert: true,
            ..GestureSettings::default()
        });
        let out = hold(&mut e, 0.0, 2.0, pose(18.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        assert!(out.scroll_speed < 0.0);
    }

    #[test]
    fn turning_suppresses_scrolling() {
        let mut e = active_engine(GestureSettings::default());
        // 11 degrees of turn is above 60 % of 18: no scrolling.
        let out = hold(&mut e, 0.0, 2.0, pose(18.0, 11.0), false);
        assert!(out.iter().all(|(_, o)| o.scroll_speed == 0.0));
    }

    #[test]
    fn held_turn_triggers_one_page_turn() {
        let mut e = active_engine(GestureSettings::default());
        let out = hold(&mut e, 0.0, 3.0, pose(0.0, 20.0), false);
        let fired = actions(&out);
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(fired[0].1, PageAction::Next);
        assert!(
            (fired[0].0 - 0.8).abs() < DT + 1e-9,
            "fired at {}",
            fired[0].0
        );
        // Progress is reported while holding.
        let before = out
            .iter()
            .find(|(t, _)| (*t - 0.4).abs() < DT / 2.0)
            .unwrap()
            .1;
        let hold = before.hold.unwrap();
        assert_eq!(hold.kind, HoldKind::Next);
        assert!((hold.progress - 0.5).abs() < 0.05);
    }

    #[test]
    fn short_turn_does_nothing() {
        let mut e = active_engine(GestureSettings::default());
        let mut out = hold(&mut e, 0.0, 0.6, pose(0.0, 20.0), false);
        out.extend(hold(&mut e, 0.6, 1.0, pose(0.0, 0.0), false));
        assert!(actions(&out).is_empty());
    }

    #[test]
    fn head_must_return_to_centre_before_another_turn() {
        let mut e = active_engine(GestureSettings::default());
        let mut out = hold(&mut e, 0.0, 1.0, pose(0.0, 20.0), false);
        // Back to 10 degrees: not centred enough (40 % of 18 = 7.2).
        out.extend(hold(&mut e, 1.0, 0.5, pose(0.0, 10.0), false));
        out.extend(hold(&mut e, 1.5, 1.0, pose(0.0, 20.0), false));
        assert_eq!(actions(&out).len(), 1);
        // Back to the centre, then a new turn: second page turn.
        out.extend(hold(&mut e, 2.5, 0.3, pose(0.0, 2.0), false));
        out.extend(hold(&mut e, 2.8, 1.0, pose(0.0, 20.0), false));
        assert_eq!(actions(&out).len(), 2);
    }

    #[test]
    fn turning_left_goes_back_only_when_enabled() {
        let mut e = active_engine(GestureSettings::default());
        let out = hold(&mut e, 0.0, 1.5, pose(0.0, -20.0), false);
        assert_eq!(
            actions(&out).iter().map(|a| a.1).collect::<Vec<_>>(),
            vec![PageAction::Previous]
        );

        let mut e = active_engine(GestureSettings {
            previous_enabled: false,
            ..GestureSettings::default()
        });
        assert!(actions(&hold(&mut e, 0.0, 1.5, pose(0.0, -20.0), false)).is_empty());
    }

    #[test]
    fn losing_the_face_stops_everything_and_resets_timers() {
        let mut e = active_engine(GestureSettings::default());
        hold(&mut e, 0.0, 0.6, pose(0.0, 20.0), false);
        let lost = e.update(0.6, None, false);
        assert_eq!(lost, GestureOutput::stopped(Activity::NoFace));
        // The turn timer restarts: 0.6 s more is not enough.
        let out = hold(&mut e, 0.7, 0.6, pose(0.0, 20.0), false);
        assert!(actions(&out).is_empty());

        hold(&mut e, 2.0, 1.0, pose(0.0, 0.0), false);
        hold(&mut e, 3.0, 2.0, pose(18.0, 0.0), false);
        assert_eq!(e.update(5.0, None, false).scroll_speed, 0.0);
    }

    #[test]
    fn inactive_engine_never_acts() {
        let mut e = GestureEngine::new(GestureSettings::default());
        let mut out = hold(&mut e, 0.0, 2.0, pose(18.0, 0.0), false);
        out.extend(hold(&mut e, 2.0, 2.0, pose(0.0, 20.0), false));
        assert!(
            out.iter()
                .all(|(_, o)| o.scroll_speed == 0.0 && o.action.is_none())
        );
    }

    #[test]
    fn auto_next_at_the_bottom_of_the_page() {
        let mut e = active_engine(GestureSettings {
            auto_next: true,
            ..GestureSettings::default()
        });
        // Scrolling, not yet at the end.
        let mut out = hold(&mut e, 0.0, 1.0, pose(18.0, 0.0), false);
        assert!(actions(&out).is_empty());
        // At the end, head still down for 1.5 s: next page.
        out = hold(&mut e, 1.0, 2.0, pose(18.0, 0.0), true);
        let fired = actions(&out);
        assert_eq!(fired.len(), 1);
        assert!(
            (fired[0].0 - 2.5).abs() < DT + 1e-9,
            "fired at {}",
            fired[0].0
        );
        // Scrolling pauses for 1.5 s (plus the dwell) after the page turn.
        let after: Vec<_> = out.iter().filter(|(t, _)| *t > fired[0].0 + 0.05).collect();
        assert!(after.iter().all(|(_, o)| o.scroll_speed == 0.0));
    }

    #[test]
    fn auto_next_is_off_by_default() {
        let mut e = active_engine(GestureSettings::default());
        let out = hold(&mut e, 0.0, 4.0, pose(18.0, 0.0), true);
        assert!(actions(&out).is_empty());
    }

    fn tilted(pitch: f32, yaw: f32, roll: f32) -> Option<RelativePose> {
        Some(RelativePose { pitch, yaw, roll })
    }

    #[test]
    fn sideways_tilt_recentres_on_the_upright_position() {
        let mut e = active_engine(GestureSettings::default());
        // Tilted 20 degrees for 1.2 s, while looking slightly down.
        let out = hold(&mut e, 0.0, 1.2, tilted(9.0, 0.0, 20.0), false);
        assert!(
            out.iter().all(|(_, o)| o.scroll_speed == 0.0),
            "scrolled while tilting"
        );
        assert!(
            out.iter()
                .any(|(_, o)| o.hold.map(|h| h.kind) == Some(HoldKind::Recenter))
        );
        // Upright again in a new resting position.
        let out = hold(&mut e, 1.2, 1.0, tilted(4.0, -3.0, 1.0), false);
        let shifts: Vec<_> = out.iter().filter(|(_, o)| o.recentered).collect();
        assert_eq!(shifts.len(), 1);
        assert_eq!(shifts[0].1.neutral_shift, tilted(4.0, -3.0, 1.0));
    }

    #[test]
    fn tilt_recentre_is_off_when_gestures_are_paused_or_disabled() {
        let mut e = GestureEngine::new(GestureSettings::default());
        let mut out = hold(&mut e, 0.0, 1.2, tilted(0.0, 0.0, 20.0), false);
        out.extend(hold(&mut e, 1.2, 1.0, tilted(0.0, 0.0, 0.0), false));
        assert!(
            out.iter()
                .all(|(_, o)| !o.recentered && o.neutral_shift.is_none())
        );

        let mut e = active_engine(GestureSettings {
            tilt_recenter: false,
            ..GestureSettings::default()
        });
        let mut out = hold(&mut e, 0.0, 1.2, tilted(0.0, 0.0, 20.0), false);
        out.extend(hold(&mut e, 1.2, 1.0, tilted(0.0, 0.0, 0.0), false));
        assert!(out.iter().all(|(_, o)| !o.recentered));
    }

    #[test]
    fn hysteresis_keeps_scrolling_slightly_below_the_threshold() {
        let mut e = active_engine(GestureSettings::default());
        hold(&mut e, 0.0, 1.5, pose(10.0, 0.0), false);
        // 6.5 degrees: below the 8 degree start, above 75 % of it (6).
        let out = hold(&mut e, 1.5, 1.0, pose(6.5, 0.0), false);
        assert!(out.iter().all(|(_, o)| o.scroll_speed > 0.0));
        // Never starts from rest at 6.5 degrees.
        let mut fresh = active_engine(GestureSettings::default());
        let out = hold(&mut fresh, 0.0, 2.0, pose(6.5, 0.0), false);
        assert!(out.iter().all(|(_, o)| o.scroll_speed == 0.0));
    }

    #[test]
    fn scrolling_fades_out_instead_of_stopping_dead() {
        let mut e = active_engine(GestureSettings::default());
        let before = hold(&mut e, 0.0, 1.5, pose(18.0, 0.0), false)
            .last()
            .unwrap()
            .1;
        let out = hold(&mut e, 1.5, 0.5, pose(0.0, 0.0), false);
        let speeds: Vec<f32> = out.iter().map(|(_, o)| o.scroll_speed).collect();
        assert!(speeds[0] > 0.0 && speeds[0] <= before.scroll_speed);
        assert!(speeds.windows(2).all(|w| w[1] <= w[0]), "{speeds:?}");
        assert_eq!(*speeds.last().unwrap(), 0.0);
        let zero_at = out.iter().find(|(_, o)| o.scroll_speed == 0.0).unwrap().0;
        assert!(zero_at - 1.5 <= 0.25 + DT, "faded for {}", zero_at - 1.5);
    }

    #[test]
    fn losing_the_face_still_stops_at_once() {
        let mut e = active_engine(GestureSettings::default());
        hold(&mut e, 0.0, 1.5, pose(18.0, 0.0), false);
        assert_eq!(e.update(1.5, None, false).scroll_speed, 0.0);
        // And no fade resumes when the face comes back near the neutral.
        assert_eq!(e.update(1.55, pose(0.0, 0.0), false).scroll_speed, 0.0);
    }

    /// Deterministic noise in [-1, 1].
    fn noise(i: u32) -> f32 {
        let x = (i.wrapping_mul(2654435761) >> 8) as f32 / (u32::MAX >> 8) as f32;
        x * 2.0 - 1.0
    }

    #[test]
    fn a_wobbling_head_near_the_threshold_keeps_scrolling() {
        // Head held just above the start threshold (8 degrees) with +/- 1.5
        // degrees of wobble, crossing the threshold many times.
        let mut e = active_engine(GestureSettings::default());
        hold(&mut e, 0.0, 1.0, pose(10.0, 0.0), false);
        let mut stops = 0;
        for i in 0..150 {
            let t = 1.0 + f64::from(i) * DT;
            let p = 8.0 + 1.5 * noise(i);
            if e.update(t, pose(p, 0.0), false).scroll_speed == 0.0 {
                stops += 1;
            }
        }
        assert_eq!(stops, 0, "scrolling cut out {stops} times in 5 s");
    }

    #[test]
    fn raising_the_head_still_stops_promptly_despite_wobble() {
        let mut e = active_engine(GestureSettings::default());
        hold(&mut e, 0.0, 1.0, pose(12.0, 0.0), false);
        // Back near the neutral position, with the same wobble.
        let mut stopped_at = None;
        for i in 0..30 {
            let t = 1.0 + f64::from(i) * DT;
            let p = 1.0 + 1.5 * noise(i);
            if e.update(t, pose(p, 0.0), false).scroll_speed == 0.0 && stopped_at.is_none() {
                stopped_at = Some(t - 1.0);
            }
        }
        let after = stopped_at.expect("never stopped");
        assert!(after <= 0.3, "stopped after {after:.2} s");
    }
}
