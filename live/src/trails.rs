//! Gesture recognition for one burst of pointer movement. No input hooks,
//! button state or persistent history. Only test the path after a pause.
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Dinner,
    Play,
}

#[derive(Clone, Copy)]
struct Point {
    t: u64,
    x: f32,
    y: f32,
}

#[derive(Default)]
pub struct Trail {
    path: VecDeque<Point>,
}

const LOOP_MS: u64 = 3000;
const SHAKE_MS: u64 = 1600;
const CAP: usize = 640;

impl Trail {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sample(&mut self, now: u64, x: f32, y: f32) {
        if !x.is_finite() || !y.is_finite() {
            self.path.clear();
            return;
        }
        let q = &mut self.path;
        if q.back().is_some_and(|p| now < p.t) {
            q.clear();
        }
        while q.front().is_some_and(|p| now - p.t > LOOP_MS) {
            q.pop_front();
        }
        // Keep both endpoints, even for a device reporting every millisecond.
        // Every other retained point is at least 10 ms from its predecessor
        // two places back. The normal 6 ms polling cadence is unchanged.
        if q.len() >= 2 && now - q[q.len() - 2].t < 10 {
            q.pop_back();
        }
        if q.len() == CAP {
            q.pop_front();
        }
        q.push_back(Point { t: now, x, y });
    }

    /// Called once after 180 ms without movement. Release even a rejected path.
    pub fn finish(&mut self) -> Option<Gesture> {
        let mut path = std::mem::take(&mut self.path);
        let points = path.make_contiguous();
        if circle(points) {
            Some(Gesture::Dinner)
        } else if shake(points) {
            Some(Gesture::Play)
        } else {
            None
        }
    }
}

// The cursor may approach from elsewhere before entering the loop. Grow a
// candidate backwards from the final point, ignoring the incoming segment.
fn circle(points: &[Point]) -> bool {
    let Some(&end) = points.last() else {
        return false;
    };
    let (mut left, mut right, mut top, mut bottom) = (end.x, end.x, end.y, end.y);
    for (start, &p) in points.iter().enumerate().rev() {
        left = left.min(p.x);
        right = right.max(p.x);
        top = top.min(p.y);
        bottom = bottom.max(p.y);
        let (w, h) = (right - left, bottom - top);
        if points.len() - start < 10
            || end.t - p.t < 300
            || w.max(h).round() < 50.
            || w.min(h) < 0.63 * w.max(h)
        {
            continue;
        }
        // Normalise the two axes separately to allow a hand-drawn oval.
        let normal = |a: Point| ((a.x - left) * 2. / w - 1., (a.y - top) * 2. / h - 1.);
        let (x, y) = normal(p);
        let (ex, ey) = normal(end);
        let in_ring = |x: f32, y: f32| (0.52..=1.58).contains(&(x * x + y * y));
        if (ex - x).hypot(ey - y) > 0.46 || !in_ring(x, y) {
            continue;
        }
        let (mut u, mut v) = (x, y);
        let (mut turn, mut travel) = (0_f32, 0_f32);
        let valid = points[start + 1..].iter().all(|&a| {
            let (x, y) = normal(a);
            // Screen out centre crossings, square corners and pointer jumps.
            if !in_ring(x, y) {
                return false;
            }
            if (x - u).hypot(y - v) < 0.14 && a.t != end.t {
                return true;
            }
            let delta = (u * y - v * x).atan2(u * x + v * y);
            turn += delta;
            travel += delta.abs();
            (u, v) = (x, y);
            delta.abs() < 1.2 && travel < 8.3
        });
        // Check the estimated full lap as well. The 3 s buffer can
        // contain a nearly complete arc of a slower movement.
        if valid
            && (5.80..=6.77).contains(&turn.abs())
            && travel - turn.abs() < 1.45
            && (end.t - p.t) as f32 * std::f32::consts::TAU <= 3020. * turn.abs()
        {
            return true;
        }
    }
    false
}

fn shake(points: &[Point]) -> bool {
    let Some(&end) = points.last() else {
        return false;
    };
    let (mut top, mut bottom) = (end.y, end.y);
    let (mut from, mut peak, mut dir) = (end.x, end.x, 0.);
    let (mut shortest, mut longest) = (f32::MAX, 0_f32);
    let mut turns = 0;
    for &p in points.iter().rev() {
        if end.t - p.t > SHAKE_MS {
            break;
        }
        top = top.min(p.y);
        bottom = bottom.max(p.y);
        // Only a full 32 px retreat confirms a reversal. Ignore small tremors
        // at the extrema and measure each stroke from the actual turning point.
        if dir == 0. {
            if (p.x - from).abs() < 32. {
                continue;
            }
            dir = (p.x - from).signum();
            peak = p.x;
        } else if (p.x - peak) * dir >= 0. {
            peak = p.x;
        } else if (peak - p.x) * dir >= 32. {
            let length = (peak - from).abs();
            shortest = shortest.min(length);
            longest = longest.max(length);
            turns += 1;
            from = peak;
            peak = p.x;
            dir = -dir;
        }
        if turns == 3 {
            let length = (peak - from).abs();
            let span = longest.max(length);
            if shortest.min(length) >= 0.45 * span
                && (end.x - peak).abs() <= span * 0.60
                && bottom - top <= (span * 0.38).clamp(14., 60.)
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn arc(q: &mut Trail, start: u64, ms: u64, turns: f32, radius: f32, n: u64) {
        for i in 0..=n {
            let angle = TAU * turns * i as f32 / n as f32;
            q.sample(
                start + i * ms / n,
                100. + radius * angle.cos(),
                120. + radius * angle.sin(),
            );
        }
    }

    #[test]
    fn circles_both_directions_and_time_limits() {
        for (time, turns, n) in [(300, 1., 36), (3000, -1., 3000), (600, -0.96, 60)] {
            let mut q = Trail::new();
            arc(&mut q, 0, time, turns, 25., n);
            assert_eq!(q.finish(), Some(Gesture::Dinner));
            assert_eq!(q.finish(), None);
        }
    }

    #[test]
    fn noisy_oval_after_a_lead_in() {
        let mut q = Trail::new();
        for i in 0..48 {
            q.sample(i * 10, i as f32 * 4., 100.);
        }
        for i in 0..=130 {
            let a = i as f32 * TAU / 130.;
            let jitter = (i * 13 % 5) as f32 - 2.;
            q.sample(
                490 + 10 * i,
                200. + (70. + jitter) * a.cos(),
                100. + (50. - jitter) * a.sin(),
            );
        }
        assert_eq!(q.finish(), Some(Gesture::Dinner));
    }

    #[test]
    fn ordinary_paths_do_not_feed() {
        for (ms, turns, r) in [
            (299, 1., 60.),
            (3100, 1., 45.),
            (4000, 1., 45.),
            (850, -0.5, 50.),
            (650, 0.77, 50.),
            (650, 1., 23.),
            (600, 1.0, 4.),
        ] {
            let mut q = Trail::new();
            arc(&mut q, 0, ms, turns, r, 100);
            assert_eq!(q.finish(), None);
        }
        let mut q = Trail::new();
        for i in 0..=64 {
            let a = TAU * i as f32 / 64.;
            q.sample(i * 10, 80. * a.sin(), 60. * (2. * a).sin());
        }
        assert_eq!(q.finish(), None);
    }

    #[test]
    fn shake_both_directions_with_noise() {
        for sign in [-1., 1.] {
            let mut q = Trail::new();
            for (i, x) in [0., 20., 65., 62., 64., 31., 0., 2., 30., 58., 56., 29., 2.]
                .into_iter()
                .enumerate()
            {
                q.sample(i as u64 * 70, x * sign, 90. + (i % 4) as f32 * 2.);
            }
            assert_eq!(q.finish(), Some(Gesture::Play));
        }
    }

    #[test]
    fn shake_limits_and_false_positives() {
        let shake_test = |xs: &[f32], ms: u64, slope: f32| {
            let mut q = Trail::new();
            for (i, &x) in xs.iter().enumerate() {
                q.sample(i as u64 * ms, x, x * slope);
            }
            q.finish()
        };
        let full = [0., 32., 0., 32., 0.];
        assert_eq!(shake_test(&full, 400, 0.), Some(Gesture::Play));
        assert_eq!(shake_test(&full, 401, 0.), None);
        assert_eq!(shake_test(&full, 130, 0.8), None);
        assert_eq!(shake_test(&full[..4], 100, 0.), None);
        assert_eq!(shake_test(&[0., 31., 0., 31., 0.], 100, 0.), None);
        assert_eq!(shake_test(&[0., 310., 270., 395., 315.], 120, 0.), None);
    }

    #[test]
    fn memory_is_bounded_and_released() {
        let mut q = Trail::new();
        for t in 0..10000 {
            q.sample(t, t as f32, 0.);
            assert!(q.path.len() <= CAP);
        }
        assert_eq!(q.finish(), None);
        assert_eq!(q.path.capacity(), 0);
    }
}
