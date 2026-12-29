//! Reactions have their own clocks. Pointer motion and the click hotspot
//! never depend on completing an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Left(bool),
    Right(bool),
    Middle(bool),
    Wheel(i32),
}

#[derive(Clone, Copy)]
struct Hit {
    at: u64,
    origin: (f32, f32),
}
impl Hit {
    fn distance(self, p: (f32, f32)) -> f32 {
        (self.origin.0 - p.0).hypot(self.origin.1 - p.1)
    }
}

#[derive(Default)]
pub(super) struct Reactions {
    clip: Option<(usize, Hit)>,
    left: Option<Hit>,
    last_tap: Option<Hit>,
    last_scroll: u64,
    dragging: bool,
    // An idle scene is chosen only when it is actually shown. All four
    // scenes play once before any repeats, including across cycle boundaries.
    scene: Option<usize>,
    used: u8,
    previous: Option<usize>,
    cue: usize,
}
impl Reactions {
    pub(super) fn held(&self) -> bool {
        self.left.is_some()
    }
    pub(super) fn input(&mut self, now: u64, p: (f32, f32), input: Input) {
        let hit = Hit { at: now, origin: p };
        self.scene = None;
        let row = match input {
            Input::Left(false) => {
                self.left = None;
                if self.dragging {
                    self.clip = None;
                    self.dragging = false;
                }
                return;
            }
            Input::Left(true) => {
                self.left = Some(hit);
                self.dragging = false;
                if self
                    .last_tap
                    .is_some_and(|last| now - last.at <= 320 && last.distance(p) <= 8.)
                {
                    self.last_tap = None;
                    38
                } else {
                    self.last_tap = Some(hit);
                    33
                }
            }
            Input::Right(true) => 34,
            Input::Middle(true) => 35,
            Input::Wheel(n) if n != 0 => {
                let row = if n > 0 { 36 } else { 37 };
                let continuous = now.saturating_sub(self.last_scroll) < 220;
                self.last_scroll = now;
                if let Some((prior, first)) = self.clip {
                    if continuous && prior == row {
                        // Refresh the origin and lifetime but preserve phase.
                        self.clip = Some((
                            row,
                            Hit {
                                at: first.at,
                                ..hit
                            },
                        ));
                        return;
                    }
                }
                row
            }
            _ => return,
        };
        if row != 33 {
            self.last_tap = None;
        }
        self.cue = match row {
            33 => 2,
            34 => 1,
            36 | 37 => 3,
            _ => 0,
        };
        self.clip = Some((row, hit));
    }
    pub(super) fn moved(&mut self, now: u64, p: (f32, f32)) {
        self.scene = None;
        if self.left.is_some_and(|h| h.distance(p) >= 6.) {
            if !self.dragging {
                self.clip = Some((39, Hit { at: now, origin: p }));
                self.dragging = true;
                self.last_tap = None;
            }
        } else if !self.dragging && self.clip.is_some_and(|(_, h)| h.distance(p) > 6.) {
            self.clip = None;
            self.last_tap = None;
            self.cue = 0;
        }
    }
    pub(super) fn frame(&mut self, now: u64) -> Option<(usize, usize)> {
        if self.last_tap.is_some_and(|hit| now - hit.at > 320) {
            self.last_tap = None;
        }
        let (row, hit) = self.clip?;
        let t = now - hit.at;
        if self.dragging {
            return Some((39, (t / 100 % 8) as usize));
        }
        let col = match row {
            36 | 37 if now - self.last_scroll < 520 => t / 65 % 8,
            35 | 38 => t / 95,
            33 | 34 => t / 75,
            _ => 8,
        };
        if col >= 8 {
            self.clip = None;
            None
        } else {
            Some((row, col as usize))
        }
    }
    pub(super) fn idle(
        &mut self,
        ms: u64,
        dir: u8,
        fast: bool,
        after_game: bool,
    ) -> (usize, usize) {
        let branch = if after_game {
            0
        } else if let Some(scene) = self.scene {
            scene
        } else {
            if self.used == 15 {
                self.used = 0;
            }
            let first = (dir as usize / 2
                + usize::from(fast)
                + self.cue
                + self.used.count_ones() as usize
                + 2)
                % 4;
            let index = (0..4)
                .map(|i| (first + i) % 4)
                .find(|i| self.used & (1 << i) == 0 && self.previous != Some(*i))
                .unwrap();
            self.used |= 1 << index;
            self.previous = Some(index);
            self.scene = Some(index);
            self.cue = 0;
            index
        };
        if ms >= 8000 {
            let t = ms - 8000;
            return (
                if branch == 1 || branch == 2 { 43 } else { 24 },
                if t < 1260 {
                    (t / 210) as usize
                } else {
                    6 + ((t - 1260) / 900 % 2) as usize
                },
            );
        }
        let t = ms - 1500;
        if branch == 0 {
            return if t < 1000 {
                (17, (t / 105).min(7) as usize)
            } else {
                (20, ((t - 1000) / 300).min(7) as usize)
            };
        }
        // Stretch once. Washing and following a butterfly each take two
        // passes before settling down in a different final pose.
        let end = if branch == 1 { 1520 } else { 3040 };
        if t < end {
            return (39 + branch, (t / 190 % 8) as usize);
        }
        let (row, period) = match branch {
            1 => (18, 180),
            2 => (17, 160),
            _ => (20, 300),
        };
        (row, ((t - end) / period).min(7) as usize)
    }
}
