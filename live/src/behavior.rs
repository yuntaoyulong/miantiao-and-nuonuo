//! Travel advances the gait by distance. After release the cats finish the
//! current stride, shorten their steps and plant their paws. Heading is
//! clockwise from east, in screen space.
#[path = "response.rs"]
mod response;
use crate::trails::{Gesture, Trail};
pub use response::Input;
use response::Reactions;
use std::f32::consts::FRAC_PI_4;
const STOP_MS: u64 = 180;
pub const LANDING: usize = 25;
const SAMPLE_GRACE: u64 = 40;
const RUN_OUT: u64 = 460;
const STEPS: [u64; 8] = [0, 72, 154, 248, 356, 479, 620, 780];
const PLANTED: u64 = 880;
const DINNER: [usize; 16] = [0, 1, 2, 3, 4, 3, 5, 6, 5, 3, 4, 5, 6, 7, 7, 7];
struct Pivot {
    origin: (f32, f32),
    began: u64,
    release: Option<u64>,
}
pub struct Behavior {
    last: Option<(f32, f32)>,
    last_move: u64,
    heading: u8,
    target: u8,
    phase: f32,
    speed: f32,
    running: bool,
    travel: f32,
    last_run: Option<u64>,
    turn_until: u64,
    filtered: (f32, f32),
    displayed: (f32, f32),
    pivot: Option<Pivot>,
    trail: Trail,
    pending: bool,
    gesture: Option<Gesture>,
    reaction: Reactions,
}
impl Behavior {
    pub fn new() -> Self {
        Self {
            last: None,
            last_move: 0,
            heading: 4,
            target: 4,
            phase: 0.,
            speed: 0.,
            running: false,
            travel: 0.,
            last_run: None,
            turn_until: 0,
            filtered: (0., 0.),
            displayed: (0., 0.),
            pivot: None,
            trail: Trail::new(),
            pending: false,
            gesture: None,
            reaction: Reactions::default(),
        }
    }

    /// The operating system moves the paw directly. Only the cats are held
    /// while they pivot, then cover the gap to the moving pointer in 72 ms.
    pub fn position(&self) -> (f32, f32) {
        self.displayed
    }

    fn follow(&mut self, now: u64, x: f32, y: f32) {
        self.displayed = (x, y);
        if let Some(pivot) = &mut self.pivot {
            // Cap the hold even when the pointer zigzags mid-turn.
            if self.heading == self.target || now - pivot.began >= 105 {
                pivot.release.get_or_insert(now);
            }
            let t = pivot.release.map_or(0., |t| (now - t) as f32 / 72.);
            if t >= 1. {
                self.pivot = None;
            } else {
                let weight = (1. - t).powi(2);
                self.displayed = (
                    x + (pivot.origin.0 - x) * weight,
                    y + (pivot.origin.1 - y) * weight,
                );
            }
        }
    }

    /// Calculate from the last moving sample. Repeated display callbacks at
    /// one timestamp must never advance the legs or push back the idle timer.
    fn finish_stride(&self, idle: u64) -> (usize, usize) {
        let face = self.heading as usize;
        let standing = (16, face);
        if self.speed == 0. || (self.travel < 16. && idle >= 85) {
            return standing;
        }
        if self.travel < 16. || idle < SAMPLE_GRACE {
            return (face + if self.running { 8 } else { 0 }, self.phase as usize);
        }
        let elapsed = idle - SAMPLE_GRACE;
        // A real swipe often ends with several slow samples. Preserve the
        // run through that short tail, but not through a deliberate walk.
        let quick = self.last_run.is_some_and(|t| self.last_move - t <= 220);
        let landing_ms = if quick {
            if elapsed < RUN_OUT {
                let t = elapsed as f32;
                // Integrate a linear drop from 28 to 12 frames/second.
                let phase = self.phase + t * (0.028 - 0.0000174 * t);
                return (face + 8, phase as usize % 8);
            }
            elapsed - RUN_OUT
        } else {
            elapsed + STEPS[4]
        };
        if landing_ms >= PLANTED {
            return standing;
        }
        let col = STEPS.partition_point(|&at| at <= landing_ms) - 1;
        (LANDING + face, col)
    }

    pub fn input(&mut self, now: u64, x: f32, y: f32, event: Input) {
        if event == Input::Wheel(0) {
            return;
        }
        self.reaction.input(now, (x, y), event);
        self.gesture = None;
        self.pending = false;
        self.trail = Trail::new();
        self.last_move = now;
        self.last = Some((x, y));
        self.displayed = (x, y);
        self.heading = self.target;
        self.speed = 0.;
        self.travel = 0.;
        self.last_run = None;
        self.running = false;
        self.turn_until = 0;
        self.pivot = None;
    }
    pub fn update(&mut self, now: u64, x: f32, y: f32) -> (usize, usize) {
        let Some((px, py)) = self.last else {
            self.last = Some((x, y));
            self.last_move = now;
            self.displayed = (x, y);
            return (16, self.heading as usize);
        };
        let (dx, dy) = (x - px, y - py);
        let distance = dx.hypot(dy);
        let elapsed = now.saturating_sub(self.last_move);
        if distance >= 0.9 {
            self.reaction.moved(now, (x, y));
            if elapsed >= STOP_MS {
                self.travel = 0.;
                self.last_run = None;
                self.running = false;
                self.pending = false;
                self.trail = Trail::new();
            }
            self.travel = (self.travel + distance).min(16.);
            self.gesture = None;
            if !self.reaction.held() {
                if !self.pending {
                    self.trail
                        .sample(now.saturating_sub(elapsed.min(16)), px, py);
                }
                self.pending = true;
                self.trail.sample(now, x, y);
            }
            self.last = Some((x, y));
            let first = elapsed > 90;
            let dt = elapsed.clamp(4, 42) as f32;
            let speed = (distance * 1000. / dt).min(4000.);
            self.speed = if first {
                speed
            } else {
                self.speed * 0.72 + speed * 0.28
            };
            self.running = if self.running {
                self.speed > 385.
            } else {
                self.speed > 520.
            };
            if self.running {
                self.last_run = Some(now);
            }
            // Direction reversals are immediate. A small filter at shallow
            // angles avoids flicker between adjacent 45-degree headings.
            let (fx, fy) = self.filtered;
            let alpha = if first || fx * dx + fy * dy <= 0. {
                1.
            } else {
                0.48
            };
            let vx = fx * (1. - alpha) + dx / distance * alpha;
            let vy = fy * (1. - alpha) + dy / distance * alpha;
            self.filtered = (vx, vy);
            let angle = (vy.atan2(vx) / FRAC_PI_4).rem_euclid(8.);
            let diff = (angle - self.target as f32 + 4.).rem_euclid(8.) - 4.;
            if diff.abs() > 0.58 {
                self.target = (angle.round() as u8) % 8;
            }
            if first {
                self.phase = 0.;
                self.turn_until = 0;
            }
            self.phase = (self.phase
                + (distance / if self.running { 27. } else { 12. }).min(dt * 0.029))
            .rem_euclid(8.);
            self.last_move = now;
        }
        let idle = now - self.last_move;
        if self.heading != self.target && now >= self.turn_until {
            let dir = (self.target + 8 - self.heading) % 8;
            if (2..=6).contains(&dir) && self.pivot.is_none() {
                self.pivot = Some(Pivot {
                    origin: self.displayed,
                    began: now,
                    release: None,
                });
            }
            self.heading = (self.heading + if dir <= 4 { 1 } else { 7 }) % 8;
            self.turn_until = if dir > 1 && dir < 7 { now + 30 } else { 0 };
        }
        self.follow(now, x, y);
        // Recognise a path only once, after stopping. A mid-turn or a
        // partial circle must never supersede the actual walking direction.
        if self.pending && idle >= STOP_MS {
            self.gesture = self.trail.finish();
            self.pending = false;
        }
        if let Some(frame) = self.reaction.frame(now) {
            self.displayed = (x, y);
            self.pivot = None;
            return frame;
        }
        if self.reaction.held() {
            return (16, self.heading as usize);
        }
        if idle >= 8000 {
            return self
                .reaction
                .idle(idle, self.heading, self.running, self.gesture.is_some());
        }
        if let Some(action) = self.gesture {
            let t = idle - STOP_MS;
            if t < 4800 {
                return match action {
                    Gesture::Dinner => (23, DINNER[(t / 300) as usize]),
                    Gesture::Play if t < 1360 => (21, ((t / 85) % 8) as usize),
                    Gesture::Play => (22, ((t - 1360) / 200).min(7) as usize),
                };
            }
            return (20, ((t - 4800) / 300).min(7) as usize);
        }
        if idle >= 1500 {
            let fast = self.last_run.is_some_and(|t| self.last_move - t <= 220);
            return self.reaction.idle(idle, self.heading, fast, false);
        }
        if self.heading != self.target
            || now < self.turn_until
            || self.pivot.as_ref().is_some_and(|p| p.release == Some(now))
        {
            return (16, self.heading as usize);
        }
        self.finish_stride(idle)
    }
    pub fn interacting(&self, now: u64) -> bool {
        self.gesture.is_some() && (STOP_MS..8000).contains(&self.idle_ms(now))
    }
    pub fn idle_ms(&self, now: u64) -> u64 {
        now.saturating_sub(self.last_move)
    }
    pub fn tick_ms(&self, now: u64) -> i32 {
        if now.saturating_sub(self.last_move) < 170 {
            6
        } else {
            18
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_startup_step_and_no_running_after_slowing_down() {
        let mut b = Behavior::new();
        for t in 0..100 {
            assert_eq!(b.update(t, 0., 0.), (16, 4));
        }
        for i in 1..=20 {
            b.update(100 + 10 * i, -10. * i as f32, 0.);
        }
        assert_eq!(b.update(310, -210., 0.).0, 12);
        for i in 1..=20 {
            b.update(310 + 10 * i, -210. - i as f32, 0.);
        }
        assert_eq!(b.update(520, -231., 0.).0, 4);
    }
    #[test]
    fn directions() {
        for (d, (x, y)) in [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ]
        .into_iter()
        .enumerate()
        {
            let mut b = Behavior::new();
            let mut sample = (0, 0);
            for i in 0..50 {
                sample = b.update(i * 10, x as f32 * i as f32 * 2., y as f32 * i as f32 * 2.)
            }
            assert_eq!(sample.0, d);
            for i in 50..100 {
                sample = b.update(i * 10, x as f32 * i as f32 * 9., y as f32 * i as f32 * 9.)
            }
            assert_eq!(sample.0, d + 8);
        }
    }
    #[test]
    fn running_lands_in_all_directions_before_looking_back() {
        for face in 0..8 {
            let mut b = Behavior::new();
            let (dy, dx) = (face as f32 * FRAC_PI_4).sin_cos();
            let (x, y) = (dx * 400., dy * 400.);
            for i in 0..=40 {
                b.update(i * 10, dx * i as f32 * 10., dy * i as f32 * 10.);
            }
            let at = |b: &mut Behavior, t| b.update(400 + t, x, y);
            let phase = at(&mut b, 0);
            assert_eq!(phase.0, 8 + face);
            assert_eq!(phase, at(&mut b, 40));
            let mut seen = std::collections::BTreeSet::new();
            for t in (40..500).step_by(10) {
                let pose = at(&mut b, t);
                assert_eq!(pose.0, 8 + face);
                assert_eq!(pose, at(&mut b, t));
                seen.insert(pose.1);
            }
            assert_eq!(seen.len(), 8);
            for (col, t) in STEPS.into_iter().enumerate() {
                assert_eq!(at(&mut b, 500 + t), (LANDING + face, col));
                assert_eq!(b.position(), (x, y));
            }
            assert_eq!(at(&mut b, 1380), (16, face));
            assert!(matches!(at(&mut b, 1500), (17 | 40..=42, 0)));
            assert!(matches!(at(&mut b, 2500).0, 20 | 40..=42));
            assert!(matches!(at(&mut b, 8000), (24 | 43, 0)));
        }
    }
    #[test]
    fn slow_final_samples_preserve_the_run_until_a_deliberate_walk() {
        for (n, expected) in [(12, 12), (32, LANDING + 4)] {
            let mut b = Behavior::new();
            for i in 0..=20 {
                b.update(i * 10, -10. * i as f32, 0.);
            }
            for i in 1..=n {
                b.update(200 + i * 10, -200. - i as f32, 0.);
            }
            assert_eq!(b.update(300 + n * 10, -200. - n as f32, 0.).0, expected);
        }
    }
    #[test]
    fn walking_stops_sooner_and_small_adjustments_cancel_coasting() {
        let mut b = Behavior::new();
        for i in 0..=40 {
            b.update(i * 10, -(i as f32), 0.);
        }
        assert_eq!(b.update(500, -40., 0.), (LANDING + 4, 4));
        assert_eq!(b.update(964, -40., 0.), (16, 4));
        for i in 1..=20 {
            b.update(1000 + 10 * i, -40. - 12. * i as f32, 0.);
        }
        assert_eq!(b.update(1900, -280., 0.).0, LANDING + 4);
        assert_eq!(b.update(1910, -281., 0.).0, 4);
        assert_eq!(b.update(2000, -281., 0.), (16, 4));
        assert_eq!(b.update(2100, -281., 0.), (16, 4));
    }
    #[test]
    fn stationary_sleep_and_wake() {
        let mut b = Behavior::new();
        b.update(0, 0., 0.);
        b.update(25, -4., 0.);
        for (t, row) in [
            (110, 16),
            (1525, 17),
            (2525, 20),
            (8025, 24),
            (9075, 24),
            (13000, 24),
        ] {
            assert_eq!(b.update(t, -4., 0.).0, row);
        }
        assert!(b.update(14000, -17., 0.).0 < 16);
    }
    #[test]
    fn circle_to_meal_and_cancel() {
        for sign in [-1., 1.] {
            let mut cat = Behavior::new();
            for i in 0..=72 {
                let a = i as f32 * std::f32::consts::TAU / 72.;
                assert!(cat.update(i * 16, 80. * a.cos(), sign * 80. * a.sin()).0 < 20);
            }
            let t = 72 * 16;
            assert_eq!(
                cat.update(t + 179, 80., 0.).0,
                LANDING + if sign > 0. { 2 } else { 6 }
            );
            for (i, k) in DINNER.into_iter().enumerate() {
                let when = t + 180 + i as u64 * 300;
                assert_eq!(cat.update(when, 80., 0.), (23, k));
                assert!(cat.interacting(when));
            }
            assert_eq!(cat.update(t + 4980, 80., 0.), (20, 0));
            assert_eq!(cat.update(t + 8000, 80., 0.), (24, 0));
            assert!(!cat.interacting(t + 8000));
            assert!(cat.update(t + 8010, 85., 0.).0 < 20);
        }
    }
    #[test]
    fn chase_then_share_the_ball() {
        let mut b = Behavior::new();
        for i in 0..=80 {
            let x = ((i as i32 % 40) - 20).abs() as f32 * 5.;
            b.update(i * 12, x, 15.);
        }
        assert_eq!(b.update(1140, 100., 15.), (21, 0));
        assert_eq!(b.update(2500, 100., 15.), (22, 0));
        assert_eq!(b.update(3910, 100., 15.), (22, 7));
        assert!(b.update(3920, 114., 15.).0 < 20);
        assert_eq!(b.update(4200, 114., 15.).0, 16);
    }
    #[test]
    fn reversal_turns_in_place() {
        let mut b = Behavior::new();
        b.update(0, 0., 0.);
        b.update(10, -10., 0.);
        assert_eq!(b.update(20, 0., 0.), (16, 5));
        assert_eq!(b.update(50, 0., 0.), (16, 6));
        assert_eq!(b.update(80, 0., 0.), (16, 7));
        assert_eq!(b.update(110, 0., 0.), (16, 0));
        assert_eq!(b.update(250, 0., 0.), (LANDING, 5));
        assert_eq!(b.update(1400, 0., 0.), (16, 0));
    }
    #[test]
    fn pointer_continues_while_cats_pivot_and_rejoin() {
        let mut b = Behavior::new();
        b.update(0, 100., 90.);
        b.update(10, 95., 90.);
        for i in 1..=10 {
            b.update(10 + 10 * i, 95. + i as f32 * 4., 90.);
            assert_eq!(b.position(), (95., 90.));
        }
        b.update(144, 150., 90.);
        assert!((95.0..150.0).contains(&b.position().0));
        b.update(190, 160., 90.);
        assert_eq!(b.position(), (160., 90.));
    }
    #[test]
    fn slight_change_keeps_up_and_fast_zigzags_cannot_pin_cats() {
        let mut b = Behavior::new();
        b.update(0, 10., 10.);
        b.update(10, 5., 15.);
        assert_eq!(b.position(), (5., 15.));
        for i in 1..=40 {
            let x = if i % 2 == 1 { 25. } else { 5. };
            b.update(10 + 10 * i, x, 15.);
        }
        for i in 1..=30 {
            b.update(410 + 10 * i, 5., 15.);
        }
        assert_eq!(b.position(), (5., 15.));
    }
}

#[cfg(test)]
mod input_tests {
    use super::{Behavior, Input};
    #[test]
    fn tap_double_click_and_hold_do_not_share_the_old_stride() {
        let mut b = Behavior::new();
        b.update(0, 0., 0.);
        b.update(25, -200., 0.);
        b.input(30, -200., 0., Input::Left(true));
        assert_eq!(b.update(30, -200., 0.), (33, 0));
        b.input(80, -200., 0., Input::Left(false));
        assert_eq!(b.update(180, -200., 0.), (33, 2));
        b.input(350, -199., 0., Input::Left(true));
        assert_eq!(b.update(350, -199., 0.), (38, 0));
        b.input(370, -199., 0., Input::Left(false));
        assert_eq!(b.update(1110, -199., 0.), (16, 4));
        for (t, press, release, row) in [
            (1200, Input::Right(true), Input::Right(false), 34),
            (2000, Input::Middle(true), Input::Middle(false), 35),
        ] {
            b.input(t, -199., 0., press);
            b.input(t + 5, -199., 0., release);
            assert_eq!(b.update(t + 20, -199., 0.), (row, 0));
            assert_ne!(b.update(t + 40, -190., 0.).0, row);
        }
    }
    #[test]
    fn drag_never_feeds_even_along_a_closed_circle() {
        let mut b = Behavior::new();
        b.update(0, 80., 0.);
        b.input(10, 80., 0., Input::Left(true));
        assert_eq!(b.update(14, 85., 0.).0, 33);
        assert_eq!(b.update(15, 86., 0.).0, 39);
        for i in 0..=72 {
            let angle = i as f32 * std::f32::consts::TAU / 72.;
            assert_eq!(
                b.update(20 + i * 16, 80. * angle.cos(), 80. * angle.sin())
                    .0,
                39
            );
        }
        assert_eq!(b.update(9500, 80., 0.).0, 39);
        b.input(9510, 80., 0., Input::Left(false));
        assert_eq!(b.update(9700, 80., 0.).0, 16);
        assert!(!b.interacting(9700));
    }
    #[test]
    fn wheel_repeats_continue_and_reverse_without_a_gap() {
        let mut b = Behavior::new();
        b.update(0, 0., 0.);
        b.update(9000, 0., 0.);
        for i in 0..17 {
            let t = 9050 + i * 65;
            b.input(t, 0., 0., Input::Wheel(1));
            assert_eq!(b.update(t, 0., 0.), (36, (i % 8) as usize));
        }
        b.input(10100, 0., 0., Input::Wheel(-2));
        assert_eq!(b.update(10100, 0., 0.), (37, 0));
        assert_eq!(b.update(10555, 0., 0.), (37, 7));
        assert_eq!(b.update(10620, 0., 0.).0, 16);
    }
    #[test]
    fn repeated_stops_use_all_four_choices_and_both_naps() {
        let mut b = Behavior::new();
        b.update(0, 0., 0.);
        let mut prev = 0;
        for turn in 0..16 {
            let mut seen = std::collections::BTreeSet::new();
            let mut naps = std::collections::BTreeSet::new();
            for i in 0..4 {
                let t = (4 * turn + i) * 10000 + 1000;
                let x = -((turn * 4 + i + 1) as f32) * 32.;
                b.update(t, x, 0.);
                let row = b.update(t + 1500, x, 0.).0;
                assert_ne!(row, prev);
                assert_eq!(b.update(t + 2000, x, 0.).0, row);
                seen.insert(row);
                prev = row;
                naps.insert(b.update(t + 8000, x, 0.).0);
            }
            assert_eq!(seen, [17, 40, 41, 42].into());
            assert_eq!(naps, [24, 43].into());
        }
    }
}
