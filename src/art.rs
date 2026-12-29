//! Path drawing uses a 100 by 100 design grid. Pixels remain premultiplied
//! through antialiasing and area sampling so fringes stay clean on dark UI.
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};
pub const N: usize = 384;
pub const INK: u32 = 0x12191f;
pub const SNOW: u32 = 0xffffff;
pub const CORAL: u32 = 0xe5684c;
pub const MINT: u32 = 0x79d2ce;
pub const GOLD: u32 = 0xe8b463;
pub const ROSE: u32 = 0xff9298;
pub type Pt = (f32, f32);
pub fn p(x: f32, y: f32) -> Curve {
    let mut b = PathBuilder::new();
    b.move_to(x, y);
    Curve(b)
}
pub struct Curve(PathBuilder);
impl Curve {
    pub fn l(mut self, x: f32, y: f32) -> Self {
        self.0.line_to(x, y);
        self
    }
    pub fn q(mut self, x: f32, y: f32, x2: f32, y2: f32) -> Self {
        self.0.quad_to(x, y, x2, y2);
        self
    }
    pub fn c(mut self, x: f32, y: f32, x2: f32, y2: f32, x3: f32, y3: f32) -> Self {
        self.0.cubic_to(x, y, x2, y2, x3, y3);
        self
    }
    pub fn z(mut self) -> Path {
        self.0.close();
        self.end()
    }
    pub fn end(self) -> Path {
        self.0.finish().unwrap()
    }
}
pub fn poly(points: &[Pt]) -> Path {
    let mut b = p(points[0].0, points[0].1);
    for &(x, y) in &points[1..] {
        b = b.l(x, y)
    }
    b.z()
}
pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, rx * 2., ry * 2.).unwrap()).unwrap()
}
pub fn paint(c: u32) -> Paint<'static> {
    let mut pen = Paint::default();
    pen.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    pen.anti_alias = true;
    pen
}
pub struct Art {
    pub map: Pixmap,
    pub tr: Transform,
}
impl Art {
    pub fn new() -> Self {
        Self {
            map: Pixmap::new(N as u32, N as u32).unwrap(),
            tr: Transform::from_scale(N as f32 / 100., N as f32 / 100.),
        }
    }
    pub fn group<F: FnOnce(&mut Self)>(&mut self, x: f32, y: f32, scale: f32, deg: f32, draw: F) {
        let prev = self.tr;
        self.tr = prev
            .pre_translate(x, y)
            .pre_scale(scale, scale)
            .pre_rotate(deg);
        draw(self);
        self.tr = prev
    }
    pub fn fill(&mut self, b: &Path, col: u32) {
        self.map
            .fill_path(b, &paint(col), FillRule::Winding, self.tr, None);
    }
    pub fn edge(&mut self, b: &Path, col: u32, w: f32) {
        self.map.stroke_path(
            b,
            &paint(col),
            &Stroke {
                width: w,
                line_join: LineJoin::Round,
                line_cap: LineCap::Round,
                ..Stroke::default()
            },
            self.tr,
            None,
        );
    }
    pub fn line(&mut self, a: Pt, b: Pt, col: u32, w: f32) {
        self.edge(&p(a.0, a.1).l(b.0, b.1).end(), col, w);
    }
    pub fn dot(&mut self, x: f32, y: f32, rx: f32, ry: f32, col: u32) {
        self.fill(&oval(x, y, rx, ry), col);
    }
    pub fn shape(&mut self, b: Path, col: u32, w: f32) {
        self.fill(&b, col);
        self.edge(&b, INK, w)
    }
    // A soft, two-tone falloff keeps black fur and white legs legible
    // against both desktop polarities, without a hard sticker outline.
    pub fn separate(&mut self) {
        let d = self.map.data_mut();
        let mut halo = vec![0u8; N * N];
        for i in 0..N * N {
            let x = i % N;
            let y = i / N;
            if x < 1 || x >= N - 1 || y < 1 || y >= N - 1 || d[4 * i + 3] == 0 {
                continue;
            }
            if [i - 1, i + 1, i - N, i + N]
                .iter()
                .all(|&k| d[4 * k + 3] > 220)
            {
                continue;
            }
            for dy in -7i32..=7 {
                let yy = y as i32 + dy;
                if !(0..N as i32).contains(&yy) {
                    continue;
                }
                for dx in -7i32..=7 {
                    let xx = x as i32 + dx;
                    let sq = dx * dx + dy * dy;
                    if !(0..N as i32).contains(&xx) || sq > 48 {
                        continue;
                    }
                    let h = &mut halo[yy as usize * N + xx as usize];
                    *h = (*h).max((d[i * 4 + 3] as u32 * (49 - sq) as u32 / 98) as u8)
                }
            }
        }
        for (v, h) in d.chunks_exact_mut(4).zip(halo) {
            if h > 0 && v[3] < 255 {
                let a = (h as u32 * (255 - v[3] as u32) / 255) as u8;
                for (k, c) in [166u32, 173, 179].iter().enumerate() {
                    v[k] += (*c * a as u32 / 255) as u8;
                }
                v[3] += a;
            }
        }
    }
    // Box filter on exact source-cell overlaps, including non-integer scales.
    pub fn sample(&self, side: usize) -> Vec<u8> {
        let src = self.map.data();
        let mut out = Vec::with_capacity(4 * side * side);
        let spans: Vec<Vec<_>> = (0..side)
            .map(|i| {
                let (lo, hi) = (i * N, (i + 1) * N);
                (lo / side..hi.div_ceil(side))
                    .map(|j| (j, (hi.min((j + 1) * side) - lo.max(j * side)) as u32))
                    .collect()
            })
            .collect();
        for sy in &spans {
            for sx in &spans {
                let mut acc = [0u32; 4];
                for &(y, wy) in sy {
                    for &(x, wx) in sx {
                        let start = 4 * (y * N + x);
                        for k in 0..4 {
                            acc[k] += u32::from(src[start + k]) * wx * wy
                        }
                    }
                }
                let a = acc[3];
                let total = (N * N) as u32;
                for &c in &acc[..3] {
                    out.push(if a == 0 {
                        0
                    } else {
                        ((c as u64 * 255 + a as u64 / 2) / a as u64).min(255) as u8
                    });
                }
                out.push(((a + total / 2) / total) as u8)
            }
        }
        out
    }
}
