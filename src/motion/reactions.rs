//! Interaction scenes share the existing photographed poses. Prop locations
//! follow a separate arc so the two cats can take turns reaching the toy.
use super::{sequence, Actions, Art, Pet, Sequence};
use crate::art::{p, SNOW};
use std::f32::consts::TAU;

pub(super) struct Scenes {
    pair: Actions,
    carry: Sequence,
    wash: Sequence,
}

fn yarn(a: &mut Art, x: f32, y: f32, blue: bool) {
    let (edge, base, thread) = if blue {
        (0x154d78, 0x348adb, 0x9be2f8)
    } else {
        (0x9a2f26, 0xe85446, 0xffb798)
    };
    a.dot(x, y, 6.7, 6.7, edge);
    a.dot(x - 0.2, y - 0.6, 6., 5.8, base);
    a.group(x, y, 1., (x - 50.) * 7., |a| {
        for k in [-2., 0., 2.] {
            a.edge(
                &p(-4., k - 2.).q(1., k - 3., 4., k + 1.).end(),
                thread,
                0.66,
            );
        }
        a.edge(&p(-5., 0.).q(-1., 1., 0., 5.).end(), thread, 0.8);
        a.dot(-2.8, -3.4, 1., 0.7, SNOW);
    });
}
fn feather(a: &mut Art, x: f32, y: f32, angle: f32) {
    a.group(x, y, 1., angle, |a| {
        a.shape(
            p(-11., 5.).q(-5., -9., 12., -5.).q(9., 7., -11., 5.).z(),
            0x189b99,
            0.85,
        );
        a.fill(
            &p(-10., 4.).q(0., -10., 11., -5.).q(4., -3., -10., 4.).z(),
            0x7fdfcb,
        );
        a.edge(&p(-14., 8.).q(-9., 3., 8., -4.).end(), 0xffcf71, 1.5);
        for d in [-4., 0., 4.] {
            a.line((d, -d * 0.5), (d + 4., 2. - d * 0.55), 0x9adcca, 0.78);
        }
        a.dot(-10., 5., 2.4, 2.4, 0xde633b);
    });
}
fn butterfly(a: &mut Art, i: usize) {
    let q = i as f32 * TAU / 8.;
    let (x, y) = (50. + 27. * q.sin(), 18. + 7. * (2. * q).cos());
    let span = [1., 0.38, 0.8, 0.5, 0.92, 0.33, 0.84, 0.55][i];
    a.group(x, y, 1., q.cos() * 28., |a| {
        for sign in [-1., 1.] {
            let dx = sign * span;
            for (cx, cy, r) in [(5., -3., 5.), (4., 3., 3.6)] {
                a.dot(dx * cx, cy, r * span, r, 0x4d3024);
                a.dot(dx * cx, cy, (r - 1.) * span, r - 1., 0xff9834);
                a.dot(dx * (cx + 1.), cy - 1., span, 1., 0xffefc2);
            }
        }
        a.dot(0., 0., 1.2, 4., 0x42291a);
    });
}
impl Scenes {
    pub(super) fn load() -> Self {
        let mut pair = Actions::load();
        // The outstretched paw in the third strip starts left of the
        // nominal cell boundary. Separate it from the raised-paw cutout.
        pair.black = sequence(
            "black-actions",
            &[
                &[0, 310, 625, 927, 1254],
                &[0, 310, 625, 927, 1254],
                &[0, 310, 625, 911, 1254],
                &[0, 310, 625, 927, 1254],
            ],
            &[0, 310, 620, 929, 1254],
        );
        Self {
            pair,
            carry: sequence(
                "together-carry",
                &[&[0, 623, 1247]],
                &[0, 313, 629, 942, 1261],
            ),
            wash: sequence(
                "together-wash",
                &[&[0, 623, 1247]],
                &[0, 309, 624, 932, 1261],
            ),
        }
    }
    pub(super) fn paint(&self, a: &mut Art, black: &Pet, gold: &Pet, row: usize, i: usize) {
        let cats = &self.pair;
        let phase = i as f32 * TAU / 8.;
        // The photographs face left by default. Gold sits on the left
        // looking inwards, with the kitten at the other end of the arc.
        let pair = |a: &mut Art, g: usize, b: usize, base: f32, reach: f32, size: f32| {
            Actions::place(a, &cats.gold[g], true, 26. + reach, base, 45., size);
            Actions::place(
                a,
                &cats.black[b],
                false,
                74. - reach,
                base,
                44.,
                size * 0.94,
            );
        };
        match row {
            33 | 34 => {
                let blue = row == 34;
                let tap = [0, 6, 4, 15, 15, 6, 1, 0][i];
                let watch = [0, 0, 2, 5, 5, 1, 3, 14][i];
                let (g, b) = if blue { (watch, tap) } else { (tap, watch) };
                pair(a, g, b, 81., [0., 1., 2., 3., 3., 2., 1., 0.][i], 53.);
                let dx = [0., -2., -5., -4., 2., 8., 13., 16.][i];
                yarn(
                    a,
                    50. + if blue { -dx } else { dx },
                    [72., 63., 56., 59., 52., 56., 66., 76.][i],
                    blue,
                );
            }
            35 => {
                // Outstretched paws meet at the top, then lower in sequence.
                let g = [0, 1, 6, 4, 4, 6, 2, 14][i];
                let b = [3, 0, 1, 6, 4, 4, 1, 0][i];
                pair(a, g, b, 82., [0., 1., 2., 4., 5., 4., 2., 1.][i], 55.);
                if (3..=5).contains(&i) {
                    let r = [6., 10., 13.][i - 3];
                    for ang in [-2.45_f32, -1.57, -0.69] {
                        let (s, c) = ang.sin_cos();
                        a.line(
                            (50. + r * c, 34. + r * s),
                            (50. + (r + 5.) * c, 34. + (r + 5.) * s),
                            0xea9538,
                            2.,
                        );
                    }
                }
            }
            36 | 37 => {
                let k = if row == 36 { i } else { 7 - i };
                let g = [13, 5, 0, 1, 6, 4, 10, 11][k];
                let b = [8, 13, 5, 0, 1, 6, 4, 10][k];
                let arc = [77., 67., 55., 43., 35., 28., 22., 17.][k];
                pair(
                    a,
                    g,
                    b,
                    88. - if k == 7 { 10. } else { 0. },
                    [0., 0., 0., 1., 1.5, 2., 3., 4.][k],
                    53. + k as f32,
                );
                feather(
                    a,
                    50. + if row == 36 { 7. } else { -7. } * phase.sin(),
                    arc,
                    if row == 36 {
                        -15. + phase.sin() * 19.
                    } else {
                        30. + phase.sin() * 27.
                    },
                );
            }
            38 => {
                let g = [8, 13, 11, 11, 10, 15, 13, 14][i];
                let b = [13, 8, 10, 11, 11, 6, 15, 5][i];
                let rise = [0., 2., 13., 28., 21., 9., 2., 0.][i];
                pair(a, g, b, 88. - rise, if i < 5 { 3. } else { 1. }, 47.);
                yarn(
                    a,
                    50. + 5. * phase.sin(),
                    [70., 45., 24., 14., 24., 47., 72., 80.][i],
                    false,
                );
            }
            39 => Actions::place(a, &self.carry[i], false, 50., 86., 92., 68.),
            40 => {
                let rest = [0, 5, 13, 8, 9, 9, 8, 13];
                let g = rest[i];
                let b = rest[i.saturating_sub(1)];
                pair(a, g, b, 82., 1. + phase.sin(), 53.);
            }
            41 => Actions::place(a, &self.wash[i], false, 50., 85., 92., 59.),
            42 => {
                pair(
                    a,
                    [0, 1, 3, 6, 4, 2, 3, 0][i],
                    [2, 3, 0, 1, 3, 4, 6, 1][i],
                    87.,
                    phase.cos(),
                    53.,
                );
                butterfly(a, i);
            }
            43 => {
                // Separate sleeping positions for the two independent cats.
                // The last pair of cells alternate gently at the sleep rate.
                let k = [6, 8, 9, 11, 12, 13, 14, 14][i];
                let j = [5, 7, 8, 10, 12, 13, 15, 15][i];
                let breath = if i == 7 { 0.8 } else { 0. };
                Actions::place(a, &black.rest[j], true, 66., 48. - breath, 57., 41.);
                Actions::place(a, &gold.rest[k], false, 34., 92. + breath, 61., 43.);
            }
            _ => unreachable!(),
        }
    }
}
