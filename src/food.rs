//! Draw a tiny teal foil pouch for the meal. The brand name is typeset here
//! so it stays readable at cursor scale, independently of the action photos.
use crate::art::{p, poly, Art, SNOW};
use std::{io, process::Command};
use tiny_skia::{Path, PathBuilder};
use ttf_parser::{Face, OutlineBuilder};
struct Outline(PathBuilder);
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y)
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, -y1, x, -y)
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, -y1, x2, -y2, x, -y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
pub struct Pouch {
    letters: Vec<Path>,
    em: f32,
}
impl Pouch {
    pub fn new() -> io::Result<Self> {
        let info = Command::new("fc-match")
            .args([
                "-f",
                "%{file}\n%{index}",
                "Noto Sans CJK SC:style=Bold:charset=9c9c 6717",
            ])
            .output()?;
        let spec = String::from_utf8_lossy(&info.stdout);
        let (name, index) = spec
            .split_once('\n')
            .ok_or(io::Error::other("Missing Noto Sans CJK SC"))?;
        let data = std::fs::read(name)?;
        let face =
            Face::parse(&data, index.trim().parse().unwrap_or(0)).map_err(io::Error::other)?;
        let mut letters = Vec::new();
        for ch in "鲜朗".chars() {
            let mut outline = Outline(PathBuilder::new());
            let id = face
                .glyph_index(ch)
                .ok_or(io::Error::other("Install Noto Sans CJK SC to typeset 鲜朗"))?;
            face.outline_glyph(id, &mut outline)
                .ok_or(io::Error::other("no outlines"))?;
            letters.push(outline.0.finish().unwrap());
        }
        Ok(Self {
            letters,
            em: face.units_per_em() as f32,
        })
    }
    pub fn paint(&self, a: &mut Art) {
        let edge = 0x102e46;
        let foil = 0x08878f;
        a.shape(
            p(28., 5.)
                .l(72., 5.)
                .l(71., 12.)
                .q(75., 46., 73., 84.)
                .q(50., 88., 27., 84.)
                .q(25., 48., 29., 12.)
                .z(),
            edge,
            1.2,
        );
        a.fill(
            &p(29., 8.)
                .l(71., 8.)
                .l(70., 13.)
                .q(73., 34., 72., 40.)
                .q(54., 36., 41., 44.)
                .q(34., 46., 27., 45.)
                .q(27., 32., 30., 12.)
                .z(),
            foil,
        );
        a.fill(
            &p(30., 10.).l(32., 10.).l(30., 44.).l(27., 45.).z(),
            0x29a8a8,
        );
        a.fill(
            &p(67., 10.).l(70., 10.).l(72., 41.).l(69., 39.).z(),
            0x096972,
        );
        a.line((29., 7.), (71., 7.), 0x73d2c2, 1.5);
        a.line((30., 10.), (70., 10.), edge, 1.2);
        for (i, path) in self.letters.iter().enumerate() {
            a.group(31.4 + 18.8 * i as f32, 29.4, 18.6 / self.em, 0., |a| {
                a.fill(path, SNOW)
            });
        }
        a.line((37., 34.), (63., 34.), 0xffdbaa, 1.);
        for (x, y, s) in [
            (49., 42., 1.1),
            (58., 49., 0.76),
            (39., 52., 0.54),
            (48., 61., 0.7),
        ] {
            a.group(x, y, s, 0., |a| {
                let c = 0x83e2ce;
                a.fill(&p(-6., 0.).q(0., -5., 5., 0.).q(0., 5., -6., 0.).z(), c);
                a.fill(&poly(&[(4., 0.), (8., -2.6), (7.6, 2.6)]), c);
                a.dot(-2., -0.3, 0.7, 0.7, edge);
            })
        }
    }
}
