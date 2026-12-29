//! Render a pose library, not a playlist. Each row is independently addressable
//! by the pointer state machines. The two cats have different leading paws.
mod colours;
mod iris_pair;
mod iris_solo;
mod pair_mask;
mod reactions;
use crate::art::{Art, N};
use std::{f32::consts::TAU, io};
use tiny_skia::{FilterQuality, IntRect, Pixmap, PixmapPaint, Transform};
pub const SIDE: usize = 128;
pub const COLS: usize = 8;
const LANDING: usize = 25;
pub const ROWS: usize = 44;
struct Pose {
    img: Pixmap,
    scale: f32,
}
type Sequence = Vec<Pose>;
struct Pet {
    walk: Sequence,
    rest: Sequence,
    side: Sequence,
    front: Sequence,
    turn: Sequence,
}

fn sequence(filename: &str, xcuts: &[&[u32]], ycuts: &[u32]) -> Sequence {
    let sheet = Pixmap::load_png(format!("assets/{filename}.png")).unwrap();
    let mut result = Vec::new();
    let pair = filename.starts_with("together-");
    for (row, y) in ycuts.windows(2).enumerate() {
        let xs = xcuts[row.min(xcuts.len() - 1)];
        for x in xs.windows(2) {
            let l = x[0];
            let r = x[1].min(sheet.width());
            let top = y[0];
            let bottom = y[1].min(sheet.height());
            let mut bounds = (r, bottom, l, top);
            for yy in top..bottom {
                for xx in l..r {
                    if sheet.data()[4 * (sheet.width() * yy + xx) as usize + 3]
                        > if pair { 126 } else { 52 }
                    {
                        bounds.0 = bounds.0.min(xx);
                        bounds.2 = bounds.2.max(xx);
                        bounds.1 = bounds.1.min(yy);
                        bounds.3 = bounds.3.max(yy);
                    }
                }
            }
            let (x0, y0, x1, y1) = bounds;
            let rect = IntRect::from_xywh(x0 as i32, y0 as i32, x1 - x0 + 1, y1 - y0 + 1).unwrap();
            let mut img = sheet.clone_rect(rect).unwrap();
            for px in img.data_mut().chunks_exact_mut(4) {
                if px[3] < if pair { 70 } else { 22 } {
                    px.fill(0)
                }
            }
            // Resolve the cats' colours before any scaling, mirroring or compositing.
            colours::render(&mut img, filename, result.len(), x0, y0);
            result.push(Pose { img, scale: 1. });
        }
    }
    result
}
impl Pet {
    fn load(name: &str) -> Self {
        let front = name == "blue-golden";
        let mut walk = sequence(
            &format!("{name}-walk"),
            &[&[0, 318, 627, 937, 1254]],
            &[0, 304, 619, 930, 1254],
        );
        let mut rest = sequence(
            &format!("{name}-rest"),
            &[&[0, 321, 625, 938, 1254]],
            &[0, 327, 640, 946, 1254],
        );
        let mut side = sequence(name, &[&[0, 627, 1254]], &[0, 310, 629, 925, 1254]);
        let mut direct = sequence(
            &format!("{name}-front"),
            &[&[0, 443, 887, 1330, 1774]],
            &[0, 439, 887],
        );
        let mut turn = sequence(
            &format!("{name}-turn"),
            &[
                &[0, 449, 845, 1208, 1586],
                &[0, 473, 875, 1227, 1586],
                &[0, 403, 796, 1193, 1586],
            ],
            if front {
                &[0, 327, 640, 992]
            } else {
                &[0, 314, 602, 992]
            },
        );
        // Match the subject scale rather than stretching different poses to a
        // common bounding box: the tail is longer than the body in some views.
        for p in &mut walk {
            p.scale = 0.161;
        }
        for p in &mut rest {
            p.scale = 0.156;
        }
        for p in &mut side {
            p.scale = 0.119;
        }
        for p in &mut direct {
            p.scale = 0.106;
        }
        for p in &mut turn {
            p.scale = if front { 0.137 } else { 0.127 };
        }
        Self {
            walk,
            rest,
            side,
            front: direct,
            turn,
        }
    }
    fn standing(&self, dir: usize) -> &Pose {
        match dir {
            0 | 4 => &self.rest[0],
            1 | 3 => &self.rest[1],
            2 => &self.rest[2],
            5 | 7 => &self.turn[8],
            6 => &self.rest[3],
            _ => unreachable!(),
        }
    }

    fn paint(&self, a: &mut Art, row: usize, col: usize, lower: bool) {
        let mut center = if lower { 40. } else { 62. };
        let mut ground = if lower { 96. } else { 47. };
        let mut gain = if lower { 1.0 } else { 0.94 };
        let phase = (col + if lower { 2 } else { 0 }) % 8;
        let dir = match row {
            16 => col,
            LANDING.. => row - LANDING,
            _ => row % 8,
        };
        let mut mirror = matches!(dir, 0 | 1 | 7);
        let mut lift = 0.;
        let pose = match row {
            0..=15 => {
                let fast = row >= 8;
                let q = phase as f32 * TAU / 8.;
                let step = phase / 2;
                if fast {
                    lift = [4., 0.1, 0., 2.7, 5.2, 0.1, 0., 2.5][phase];
                } else {
                    lift = 0.65 * (1. - (q * 2.).cos());
                }
                match dir {
                    0 | 4 if fast => &self.side[phase],
                    0 | 4 => {
                        gain *= 1.20;
                        &self.walk[step]
                    }
                    1 | 3 if fast => {
                        // Two camera elevations within the same forward bound.
                        let idx = [5, 6, 6, 6, 6, 6, 6, 5][phase];
                        gain *= 1.03 + q.sin() * 0.035;
                        center += q.sin() * 1.6;
                        &self.turn[idx]
                    }
                    1 | 3 => &self.walk[4 + step],
                    2 => {
                        gain *= if fast { 1. } else { 0.93 };
                        &self.front[phase]
                    }
                    5 | 7 if fast => {
                        let idx = [1, 1, 2, 2, 2, 2, 1, 1][phase];
                        gain *= 1.01 + q.sin() * 0.045;
                        center += q.cos() * 1.6;
                        &self.turn[idx]
                    }
                    5 | 7 => &self.walk[8 + step],
                    6 => {
                        gain *= if fast { 1.015 } else { 0.94 };
                        &self.walk[12 + if fast { phase % 4 } else { step }]
                    }
                    _ => unreachable!(),
                }
            }
            16 => self.standing(dir),
            LANDING.. => {
                // One final pair of steps per cat. The black kitten plants
                // its forepaws first. Their silhouettes then resolve to the
                // exact same standing cells that the next state will use.
                let step = if lower {
                    [1, 2, 3, 0, 1, 2, 3, 4]
                } else {
                    [0, 1, 2, 3, 0, 1, 4, 4]
                }[col];
                let (dy, dx) = (dir as f32 * TAU / 8.).sin_cos();
                let offset = if lower {
                    [-2.4, -1.2, 0., 1.2, 1.9, 1.1, 0.4, 0.]
                } else {
                    [-1.9, -0.6, 0.6, 1.4, 1.7, 0.8, 0., 0.]
                }[col];
                center += dx * offset;
                ground += dy * offset * 0.55;
                if step == 4 {
                    self.standing(dir)
                } else {
                    let stride = [1., 0.92, 0.83, 0.68, 0.50, 0.32, 0.12][col];
                    lift = [0.1, 1.9, 0.2, 1.5][step] * stride;
                    match dir {
                        0 | 4 => {
                            gain *= 1.16 + 0.04 * stride;
                            &self.walk[step]
                        }
                        1 | 3 => &self.walk[4 + step],
                        2 => {
                            gain *= 0.92 + 0.06 * stride;
                            &self.front[step * 2 + usize::from(lower)]
                        }
                        5 | 7 => &self.walk[8 + step],
                        6 => {
                            gain *= 0.94 + 0.07 * stride;
                            &self.walk[12 + step]
                        }
                        _ => unreachable!(),
                    }
                }
            }
            17 => {
                mirror = !lower;
                let beat = (col + usize::from(lower)).min(7);
                match beat {
                    0..=3 => &self.turn[8 + beat],
                    4 => &self.rest[4],
                    5 => &self.rest[5],
                    6 if lower => &self.rest[7],
                    _ => &self.rest[6],
                }
            }
            18 => {
                mirror = !lower;
                let i = [5, 7, 8, 9, 10, 11, 12, 13][col];
                let t = col as f32 / 7.;
                center += if lower { -7. * t } else { 6. * t };
                if !lower {
                    ground += 5. * t;
                }
                gain *= 1. + t * 0.07;
                &self.rest[i]
            }
            19 => {
                mirror = !lower;
                center += if lower { -7. } else { 6. };
                if !lower {
                    ground += 5.
                }
                let breath = (phase as f32 * TAU / 8. + if lower { 0.23 } else { 0. }).sin();
                gain *= 1.065 + 0.015 * breath;
                &self.rest[if lower { 14 } else { 15 }]
            }
            _ => unreachable!(),
        };
        let w = pose.img.width() as f32;
        let h = pose.img.height() as f32;
        let max_h = if lower { 43.5 } else { 42.5 };
        let scale = (pose.scale * gain).min(max_h / h).min(71. / w);
        let y = ground - h * scale - lift.min((max_h - h * scale).max(0.));
        let left = center - w * scale / 2.;
        let x = if mirror { left + w * scale } else { left };
        let unit = N as f32 / 100.;
        let tr = Transform::from_row(
            if mirror { -scale * unit } else { scale * unit },
            0.,
            0.,
            scale * unit,
            x * unit,
            y * unit,
        );
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        a.map.draw_pixmap(0, 0, pose.img.as_ref(), &paint, tr, None);
    }
}
/// Also keep the first greeting at source resolution for the offline gallery.
pub fn atlas() -> io::Result<(Vec<u8>, Pixmap)> {
    let black = Pet::load("black");
    let gold = Pet::load("blue-golden");
    let scenes = Together::load()?;
    let play = reactions::Scenes::load();
    let mut pixels = vec![0; COLS * ROWS * SIDE * SIDE * 4];
    for row in 0..ROWS {
        for col in 0..COLS {
            let mut a = Art::new();
            if row >= LANDING + 8 {
                play.paint(&mut a, &black, &gold, row, col);
            } else if row < 20 || row >= LANDING {
                black.paint(&mut a, row, col, false);
                gold.paint(&mut a, row, col, true);
            } else {
                scenes.paint(&mut a, &black, &gold, row, col);
            }
            a.separate();
            let cell = a.sample(SIDE);
            for (i, line) in cell.chunks_exact(SIDE * 4).enumerate() {
                let k = ((row * SIDE + i) * COLS + col) * SIDE * 4;
                pixels[k..k + SIDE * 4].copy_from_slice(line);
            }
        }
    }
    let greeting = scenes.hello.into_iter().next().unwrap().img;
    Ok((pixels, greeting))
}

// Action sheet rows: thinking, handling, stretching, reacting.
// The same role order is used by export, live helpers and the web gallery.
pub struct Actions {
    black: Sequence,
    gold: Sequence,
}
impl Actions {
    pub fn load() -> Self {
        let cut = |name| {
            sequence(
                name,
                &[&[0, 310, 625, 927, 1254]],
                &[0, 310, 620, 929, 1254],
            )
        };
        Self {
            black: cut("black-actions"),
            gold: cut("blue-golden-actions"),
        }
    }
    fn place(a: &mut Art, pose: &Pose, mirrored: bool, x: f32, y: f32, max_w: f32, max_h: f32) {
        let w = pose.img.width() as f32;
        let h = pose.img.height() as f32;
        let s = (max_h / h).min(max_w / w);
        let sign = if mirrored { -1. } else { 1. };
        let unit = N as f32 / 100.;
        let tx = (x - sign * s * w * 0.5) * unit;
        let ty = (y - h * s) * unit;
        let tr = Transform::from_row(sign * s * unit, 0., 0., s * unit, tx, ty);
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        a.map.draw_pixmap(0, 0, pose.img.as_ref(), &paint, tr, None);
    }
    pub fn draw(&self, role: &str, t: usize) -> Art {
        let mut a = Art::new();
        let think = [0, 1, 2, 3, 3, 2, 1, 0];
        let (b, g, bm, gm) = match role {
            "default" => (0, 0, true, false),
            "pointer" => (15, 4, false, false),
            "text" => (5, 5, false, true),
            "vertical-text" => (10, 5, false, false),
            "wait" => (think[(t + 6) % 8], think[t], false, false),
            "progress" => (think[t], think[(t + 6) % 8], false, true),
            "help" => (3, 14, false, true),
            "crosshair" => (8, 8, false, true),
            "cell" => (5, 13, true, false),
            "move" => (11, 8, false, true),
            "grab" => (4, 6, false, true),
            "grabbing" => (6, 7, false, false),
            "not-allowed" => (12, 12, false, true),
            "copy" => (7, 7, true, false),
            "alias" => (15, 11, true, false),
            "zoom-in" => (13, 13, false, false),
            "zoom-out" => (0, 9, false, false),
            "ns-resize" => (10, 10, false, true),
            "ew-resize" => (9, 9, true, false),
            "nwse-resize" => (11, 9, false, true),
            "nesw-resize" => (11, 9, true, false),
            "context-menu" => (14, 15, false, true),
            "pencil" => (13, 5, false, false),
            "up-arrow" => (10, 4, true, false),
            "person" => (14, 14, true, false),
            "location" => (0, 15, false, false),
            _ => unreachable!(),
        };
        let thinking = matches!(role, "wait" | "progress");
        let (bx, gx) = if thinking { (72., 30.) } else { (68., 32.) };
        let wide = matches!(
            role,
            "ew-resize" | "nwse-resize" | "nesw-resize" | "move" | "crosshair" | "zoom-in"
        );
        let height = if wide { 50. } else { 53. };
        Self::place(
            &mut a,
            &self.black[b],
            bm,
            bx,
            54.,
            if thinking { 48. } else { 55. },
            height - 2.,
        );
        Self::place(
            &mut a,
            &self.gold[g],
            gm,
            gx,
            96.,
            if thinking { 52. } else { 56. },
            height,
        );
        a.separate();
        a
    }
}

struct Together {
    hello: Sequence,
    game: Sequence,
    food: Sequence,
    nap: Sequence,
    pouch: crate::food::Pouch,
}
impl Together {
    fn load() -> io::Result<Self> {
        Ok(Self {
            hello: sequence(
                "together-greet",
                &[&[0, 621, 1247]],
                &[0, 314, 620, 932, 1261],
            ),
            game: sequence(
                "together-play",
                &[&[0, 627, 1254]],
                &[0, 318, 625, 934, 1254],
            ),
            food: sequence(
                "together-dinner",
                &[&[0, 627, 1254]],
                &[0, 337, 636, 931, 1254],
            ),
            nap: sequence(
                "together-nap",
                &[
                    &[0, 605, 1247],
                    &[0, 593, 1247],
                    &[0, 614, 1247],
                    &[0, 623, 1247],
                ],
                &[0, 372, 649, 919, 1261],
            ),
            pouch: crate::food::Pouch::new()?,
        })
    }
    fn paint(&self, a: &mut Art, black: &Pet, gold: &Pet, row: usize, col: usize) {
        match row {
            20 => Actions::place(a, &self.hello[col], false, 50., 84., 93., 54.),
            21 => {
                // The cats run in the same direction, three eighths of a
                // revolution apart. Draw the nearer pet last as they cross.
                let mut order = [(black, (col + 3) % 8), (gold, col)];
                let depth = |i: usize| (i as f32 * TAU / 8.).sin();
                if depth(order[0].1) > depth(order[1].1) {
                    order.swap(0, 1);
                }
                for (pet, i) in order {
                    let theta = i as f32 * TAU / 8.;
                    let (v, u) = theta.sin_cos();
                    let (pose, mirror) = match i {
                        0 => (&pet.front[col], false),
                        1 => (&pet.turn[6], false),
                        2 => (&pet.side[col], false),
                        3 => (&pet.turn[2], false),
                        4 => (&pet.walk[12 + col % 4], false),
                        5 => (&pet.turn[2], true),
                        6 => (&pet.side[col], true),
                        _ => (&pet.turn[6], true),
                    };
                    let scale = 1. + 0.08 * v;
                    Actions::place(
                        a,
                        pose,
                        mirror,
                        50. + 25. * u,
                        65. + 23. * v,
                        (53. - 15. * u.abs()) * scale,
                        31. * scale,
                    );
                }
            }
            22 => Actions::place(a, &self.game[col], false, 50., 80., 93., 48.),
            23 => {
                self.pouch.paint(a);
                Actions::place(a, &self.food[col], false, 50., 95., 93., 49.);
            }
            24 => Actions::place(a, &self.nap[col], false, 50., 84., 93., 55.),
            _ => unreachable!(),
        }
    }
}
