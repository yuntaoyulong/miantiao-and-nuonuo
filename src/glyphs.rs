//! Each cursor's activation point stays fixed even during animated gestures.
use crate::art::*;
use std::f32::consts::TAU;

pub const ROLES: [&str; 26] = [
    "default",
    "pointer",
    "text",
    "vertical-text",
    "wait",
    "progress",
    "help",
    "crosshair",
    "cell",
    "move",
    "grab",
    "grabbing",
    "not-allowed",
    "copy",
    "alias",
    "zoom-in",
    "zoom-out",
    "ns-resize",
    "ew-resize",
    "nwse-resize",
    "nesw-resize",
    "context-menu",
    "pencil",
    "up-arrow",
    "person",
    "location",
];
pub fn hot(r: &str) -> Pt {
    match r {
        "default" | "progress" | "help" | "copy" | "alias" | "context-menu" | "person"
        | "location" => (3.2, 3.2),
        "pointer" => (15., 3.65),
        "up-arrow" => (18.5, 3.35),
        "pencil" => (4., 35.5),
        "zoom-in" | "zoom-out" => (15., 16.),
        "grab" | "grabbing" => (19., 23.),
        _ => (19.5, 21.),
    }
}
fn accent(r: &str) -> u32 {
    match r {
        "not-allowed" | "context-menu" | "pointer" | "grabbing" | "zoom-out" | "location" => CORAL,
        "text" | "vertical-text" | "crosshair" | "help" | "pencil" | "wait" => GOLD,
        "ns-resize" | "ew-resize" | "nwse-resize" | "nesw-resize" | "move" | "alias" | "person" => {
            0xac92ff
        }
        _ => MINT,
    }
}
fn solid(a: &mut Art, path: tiny_skia::Path, c: u32) {
    a.shape(path, c, 2.9)
}
// A calico-pink paw. The leading toe's small ivory claw marks the hotspot.
fn paw(a: &mut Art, x: f32, y: f32, s: f32) {
    a.group(x, y, s, 0., |a| {
        let pad = p(14., 15.)
            .c(10., 13., 5., 17., 6., 22.)
            .c(6.4, 25., 10., 27., 15., 26.3)
            .c(20., 26., 21., 32., 26., 30.)
            .c(31., 28., 30.5, 23., 27.2, 20.)
            .c(24., 17., 28., 12., 24., 9.)
            .c(19.5, 6., 17., 9., 14., 15.)
            .z();
        let lead = p(0., 0.)
            .l(5., 0.85)
            .c(12., 1., 13., 10., 8., 11.7)
            .c(4., 13., 0.9, 9., 1., 5.)
            .z();
        let toes = [
            lead,
            oval(3.3, 17.3, 3.65, 4.65),
            oval(16., 3.2, 4.55, 3.55),
            oval(26., 3.4, 3.85, 3.4),
        ];
        for b in toes.iter().chain(std::iter::once(&pad)) {
            a.edge(b, SNOW, 4.5);
        }
        for (i, b) in toes.iter().chain(std::iter::once(&pad)).enumerate() {
            a.fill(b, if i == 4 { 0xff987d } else { 0xffc0a2 });
            a.edge(b, INK, 2.65)
        }
        a.dot(5.1, 5.2, 1.35, 1.55, SNOW);
        a.edge(&p(10., 21.).q(10., 18.7, 12., 18.5).end(), SNOW, 1.75);
    })
}
// Three beats, with a pair of small bubbles pointing at the thinker.
pub fn thought(a: &mut Art, x: f32, y: f32, scale: f32, u: f32, right: bool) {
    a.group(x, y, scale, 0., |a| {
        let c = if right { MINT } else { CORAL };
        let base = p(-8., -9.)
            .l(8., -9.)
            .c(20., -9., 20., 9., 8., 9.)
            .l(-8., 9.)
            .c(-20., 9., -20., -9., -8., -9.)
            .z();
        a.edge(&base, SNOW, 4.3);
        a.shape(base, 0xfff9ee, 2.);
        let sign = if right { 1. } else { -1. };
        for (i, px) in [-8., 0., 8.].into_iter().enumerate() {
            let peak = (u - i as f32 * TAU / 3.).cos().max(0.);
            let r = 2.35 + 0.8 * peak;
            a.dot(px, -peak * 1.8, r, r, if peak > 0.46 { c } else { INK });
        }
        a.shape(oval(8. * sign, 12.8, 2.45, 2.45), SNOW, 1.45);
        a.shape(oval(12. * sign, 17.5, 1.55, 1.55), c, 1.2);
    });
}
fn slash(a: &mut Art, pts: &[Pt], w: f32, col: u32) {
    let mut b = p(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] {
        b = b.l(x, y)
    }
    let b = b.end();
    a.edge(&b, INK, w + 4.75);
    a.edge(&b, col, w)
}
fn resize(a: &mut Art, angle: f32, u: f32) {
    a.group(19.5, 21., 1., angle, |a| {
        let tip = 15.15 + 1.05 * (u * 2.).cos();
        let side = tip - 7.8;
        let path = poly(&[
            (-tip, 0.),
            (-side, -8.),
            (-side, -3.),
            (side, -3.),
            (side, -8.),
            (tip, 0.),
            (side, 8.),
            (side, 3.),
            (-side, 3.),
            (-side, 8.),
        ]);
        solid(a, path, SNOW);
        a.dot(0., 0., 2.45, 2.45, 0x587c91);
    })
}
fn hand(a: &mut Art, role: &str, u: f32) {
    // A raised finger, open palm and closed fist all use the same pad marking.
    if role == "pointer" {
        let path = p(11., 24.)
            .l(11., 8.)
            .c(11., 1.7, 18.5, 1.7, 18.5, 8.)
            .l(18.5, 14.2)
            .q(23.5, 11.6, 24.9, 16.1)
            .q(30., 15., 30.7, 19.05)
            .q(36., 18.9, 34.5, 27.)
            .l(31.25, 33.1)
            .l(31., 38.)
            .l(13., 38.)
            .q(12., 34., 6., 27.3)
            .c(0.3, 21., 5.2, 16.7, 11., 24.)
            .z();
        solid(a, path, SNOW);
        a.line((18.6, 14.7), (18.6, 19.3), INK, 1.65);
        a.line((24.7, 16.8), (24.7, 20.6), INK, 1.55);
        a.line((30., 19.), (30., 22.), INK, 1.3);
    } else {
        let close = role == "grabbing";
        let z = if close {
            7.65
        } else {
            1.2 + 1.2 * (u * 2.).cos()
        };
        let path = p(8.9, 22.)
            .l(7.5, 11. + z)
            .c(7.2, 6. + z, 13., 5.7 + z, 13.7, 10.5 + z)
            .c(13.1, 1.8 + z, 20.3, 0.9 + z, 20.5, 8.3 + z)
            .c(23.5, 3. + z, 27.3, 5. + z, 27., 11. + z)
            .c(29., 7. + z, 34.1, 8.9 + z, 33.25, 14. + z)
            .l(32., 28.5)
            .l(28.7, 35.85)
            .l(12., 35.85)
            .l(4.4, 25.7)
            .c(0.45, 20., 4.6, 16.8, 8.9, 22.)
            .z();
        solid(a, path, SNOW);
        for (x, y) in [(13.7, 10.5), (20.5, 8.45), (27., 11.3)] {
            a.line((x, y + z), (x, 14. + z), INK, 1.85)
        }
        if close {
            a.edge(
                &p(9., 21.)
                    .q(19., 19., 19.2, 23.)
                    .q(19.5, 26.4, 13., 27.7)
                    .end(),
                INK,
                2.,
            );
        }
    }
}
fn badge(a: &mut Art, r: &str, u: f32) {
    paw(a, 3.4, 3.3, 0.73);
    if r == "progress" {
        thought(a, 26., 29., 0.77, u, true);
        return;
    }
    let y = 31.7 + 1.15 * (u * 2.).sin();
    a.group(22.75, y, 0.96, 0., |a| {
        let c = accent(r);
        if r == "context-menu" {
            solid(
                a,
                poly(&[(-10., -9.), (10., -9.), (10., 9.), (-10., 9.)]),
                SNOW,
            );
            for i in -1..=1 {
                let y = i as f32 * 5.;
                a.line((-6., y), (5.5, y), if i == 0 { CORAL } else { INK }, 2.2)
            }
        } else {
            a.shape(oval(0., 0., 10.2, 10.2), c, 2.35);
            match r {
                "copy" => {
                    a.line((-5., 0.), (5., 0.), INK, 3.5);
                    a.line((0., -5.), (0., 5.), INK, 3.5);
                }
                "help" => {
                    a.edge(
                        &p(-4., -3.35)
                            .c(-4., -8.2, 4., -7.4, 4., -3.2)
                            .q(4., -1., 0., 0.5)
                            .l(0., 1.4)
                            .end(),
                        INK,
                        3.,
                    );
                    a.dot(0., 5.5, 1.85, 1.85, INK);
                }
                "alias" => {
                    a.edge(&p(-5., 4.4).q(-5., -2., 2., -2.).end(), INK, 3.5);
                    a.fill(&poly(&[(0., -7.), (7., -2.), (0., 3.5)]), INK);
                }
                "person" => {
                    a.dot(0., -3.7, 3.3, 3.3, INK);
                    a.fill(&p(-6., 5.).q(0., -4., 6., 5.).q(0., 8.5, -6., 5.).z(), INK);
                }
                "location" => {
                    a.fill(&p(0., 7.2).c(-18., -11., 18., -11., 0., 7.2).z(), INK);
                    a.dot(0., -1.9, 2.15, 2.15, SNOW);
                }
                _ => unreachable!(),
            }
        }
    });
}
pub fn render(a: &mut Art, role: &str, f: f32) {
    let u = f * TAU;
    let v = (u * 2.).sin();
    match role {
        "default" => paw(a, 3.6, 3.6, 1.03),
        "pointer" | "grab" | "grabbing" => hand(a, role, u),
        "progress" | "help" | "copy" | "alias" | "context-menu" | "person" | "location" => {
            badge(a, role, u)
        }
        "text" | "vertical-text" => {
            a.group(19.5, 21., 1., if role == "text" { 0. } else { 90. }, |a| {
                let path = p(-9., -15.)
                    .q(-2., -15., 0., -11.5)
                    .q(3., -15., 9., -15.)
                    .l(9., -10.)
                    .q(2.75, -10., 2.75, -6.)
                    .l(2.75, 6.)
                    .q(2.75, 10., 9., 10.)
                    .l(9., 15.)
                    .q(3., 15., 0., 11.5)
                    .q(-2., 15., -9., 15.)
                    .l(-9., 10.)
                    .q(-2.75, 10., -2.75, 6.)
                    .l(-2.75, -6.)
                    .q(-2.75, -10., -9., -10.)
                    .z();
                solid(a, path, SNOW);
                a.dot(0., v * 6., 1.52, 2.4, GOLD);
            })
        }
        "wait" => {
            thought(a, 19.5, 21., 1., u, false);
        }
        "crosshair" | "cell" => {
            let w = if role == "cell" { 4.5 } else { 2.35 };
            for h in 0..2 {
                a.group(19.5, 21., 1., 90. * h as f32, |a| {
                    for k in [-1., 1.] {
                        let tip = (13.8 + 0.6 * v) * k;
                        a.line((3.6 * k, 0.), (tip, 0.), INK, w + 3.9);
                        a.line((3.6 * k, 0.), (tip, 0.), SNOW, w);
                    }
                });
            }
            a.shape(oval(19.5, 21., 3., 3.), CORAL, 1.55);
        }
        "move" => a.group(19.5, 21., 1. + 0.03 * v, 0., |a| {
            let mut pts = vec![];
            for (c, s) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] {
                for (x, y) in [
                    (0., -15.9),
                    (6.15, -8.),
                    (2.5, -8.),
                    (2.5, -2.5),
                    (8., -2.5),
                    (8., -6.15),
                ] {
                    pts.push((x * c - y * s, x * s + y * c))
                }
            }
            solid(a, poly(&pts), SNOW);
            a.dot(0., 0., 2.65, 2.65, 0x587c91);
        }),
        "not-allowed" => {
            let path = oval(19.5, 21., 12.05, 12.05);
            a.edge(&path, INK, 9.1);
            a.edge(&path, CORAL, 5.);
            a.group(19.5, 21., 1., v * 6., |a| {
                slash(a, &[(-8., -8.), (8., 8.)], 4.3, CORAL)
            });
        }
        "zoom-in" | "zoom-out" => {
            slash(a, &[(22., 24.), (32., 34.)], 5.3, 0xe5965a);
            a.shape(
                oval(15., 16., 11.7 + 0.55 * v, 11.7 + 0.55 * v),
                if role == "zoom-in" {
                    0xb6fff4
                } else {
                    0xffddd4
                },
                3.15,
            );
            a.line((9.8, 16.), (20.2, 16.), INK, 2.95);
            if role == "zoom-in" {
                a.line((15., 10.8), (15., 21.2), INK, 2.95)
            }
        }
        "ns-resize" => resize(a, 90., u),
        "ew-resize" => resize(a, 0., u),
        "nwse-resize" => resize(a, 45., u),
        "nesw-resize" => resize(a, -45., u),
        "pencil" => {
            let nib = poly(&[
                (4., 35.5),
                (7.25, 24.5),
                (26., 5.75),
                (34., 13.75),
                (15., 32.5),
            ]);
            solid(a, nib, GOLD);
            a.fill(&poly(&[(5.4, 34.15), (8.1, 25.6), (14., 31.7)]), CREAM);
            a.line((5., 34.4), (7., 32.5), INK, 3.);
            a.line((11.8, 24.5), (22.4, 13.9), 0xfff2ac, 2.2);
            a.shape(
                poly(&[(21.2, 10.6), (27., 4.8), (35., 12.8), (29.2, 18.6)]),
                ROSE,
                2.55,
            );
        }
        "up-arrow" => {
            solid(
                a,
                poly(&[
                    (18.5, 3.3),
                    (33., 21.),
                    (23.9, 21.),
                    (23.9, 36.),
                    (13.1, 36.),
                    (13.1, 21.),
                    (4., 21.),
                ]),
                SNOW,
            );
            a.line((18.5, 15. + v), (18.5, 29. + v), MINT, 3.8);
        }
        _ => unreachable!(),
    }
}
const CREAM: u32 = 0xffeed7;
