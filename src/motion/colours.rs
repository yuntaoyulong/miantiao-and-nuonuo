//! Resolve the two cats' appearance once, in source coordinates. Both the
//! native portraits and the animated companions sample these same poses.
use super::{iris_pair, iris_solo, pair_mask};
use tiny_skia::Pixmap;

fn ramp(lo: f32, hi: f32, v: f32) -> f32 {
    let t = ((v - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn blend(px: &mut [u8], target: [f32; 3], amount: f32) {
    let alpha = px[3] as f32;
    for (c, to) in px.iter_mut().zip(target) {
        let from = *c as f32;
        *c = (from + (to.min(255.) * alpha / 255. - from) * amount).round() as u8;
    }
}

fn rgb(px: &[u8]) -> [f32; 3] {
    let scale = 255. / px[3] as f32;
    [
        px[0] as f32 * scale,
        px[1] as f32 * scale,
        px[2] as f32 * scale,
    ]
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.213 * r + 0.715 * g + 0.072 * b
}

fn coat(px: &mut [u8], weight: f32) {
    let [r, g, b] = rgb(px);
    let y = luma([r, g, b]);
    // Preserve warm amber eyes, pink tongues, coloured toys and the white
    // ruff at the boundary of the two cats in the shared poses.
    let chroma = r.max(g).max(b) - r.min(g).min(b);
    let protect = ramp(27., 48., chroma)
        .max(ramp(10., 20., g - b))
        .max(ramp(140., 192., y));
    // Neutral shadows, with a rising slope in the highlights to keep the
    // gloss and hair texture instead of a solid black silhouette.
    let v = y * (0.21 + 0.75 * (y / 255.).powf(1.18));
    blend(px, [v, v, v * 1.04], weight * (1. - protect));
}

fn iris(px: &mut [u8], radius_sq: f32) {
    let y = luma(rgb(px));
    // Keep the dark pupil, rim and specular reflection. Mute the original
    // amber only on the iris, without tinting the fur between the eyes.
    let weight =
        (1. - ramp(0.64, 1.15, radius_sq)) * ramp(31., 63., y) * (1. - ramp(178., 225., y));
    blend(px, [0.88 * y, 1.065 * y, 0.77 * y], weight);
}

pub(super) fn render(img: &mut Pixmap, name: &str, frame: usize, x0: u32, y0: u32) {
    let pair = name.starts_with("together-");
    let w = img.width();
    let h = img.height();
    let data = img.data_mut();
    if pair || name.starts_with("black") {
        for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() {
            for (x, px) in row.chunks_exact_mut(4).enumerate() {
                if px[3] == 0 {
                    continue;
                }
                let weight = if pair {
                    pair_mask::weight(name, frame, x0 + x as u32, y0 + y as u32)
                } else {
                    1.
                };
                if weight > 0. {
                    coat(px, weight);
                }
            }
        }
    }

    let eyes = if pair {
        iris_pair::eyes(name, frame)
    } else {
        iris_solo::eyes(name, frame)
    };
    for &(cx, cy, rx, ry) in eyes {
        let (cx, cy, rx, ry) = (cx as u32, cy as u32, rx as u32, ry as u32);
        debug_assert!(
            (x0..x0 + w).contains(&cx) && (y0..y0 + h).contains(&cy),
            "{name} frame {frame}"
        );
        for y in cy.saturating_sub(ry).max(y0)..=(cy + ry).min(y0 + h - 1) {
            for x in cx.saturating_sub(rx).max(x0)..=(cx + rx).min(x0 + w - 1) {
                let dx = x.abs_diff(cx) as f32 / rx as f32;
                let dy = y.abs_diff(cy) as f32 / ry as f32;
                let k = 4 * ((y - y0) * w + x - x0) as usize;
                let px = &mut data[k..k + 4];
                if px[3] != 0 {
                    iris(px, dx * dx + dy * dy);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_matches_both_cats_after_cropping() {
        let scene = super::super::Together::load().unwrap();
        let img = &scene.hello[0].img;
        let at = |x: usize, y: usize| img.pixels()[y * img.width() as usize + x].demultiply();
        let olive = at(178, 63);
        assert!(olive.green() > olive.red() && olive.red() > olive.blue());
        let amber = at(307, 63);
        assert!(amber.red() > amber.green() && amber.green() > amber.blue());
        let fur = at(335, 134);
        assert!(fur.red() < 32 && fur.red().abs_diff(fur.blue()) <= 2);
    }

    #[test]
    fn black_fur_retains_detail_and_alpha() {
        let mut shadow = [46, 39, 35, 255];
        let mut light = [84, 73, 70, 255];
        let mut edge = [42, 37, 35, 128];
        for px in [&mut shadow, &mut light, &mut edge] {
            coat(px, 1.);
            assert_eq!(px[0], px[1]);
            assert!(px[0].abs_diff(px[2]) <= 2);
        }
        assert!(shadow[0] > 0 && shadow[0] + 10 < light[0] && light[0] < 35);
        assert!(edge[0].abs_diff(light[0] / 2) <= 1);
        assert_eq!(edge[3], 128);
    }

    #[test]
    fn eyes_and_props() {
        for colour in [
            [212, 179, 139, 255],
            [212, 120, 135, 255],
            [240, 230, 222, 255],
            [75, 132, 192, 255],
        ] {
            let mut px = colour;
            coat(&mut px, 1.);
            assert_eq!(px, colour);
        }
        for colour in [[27, 29, 25, 255], [248, 249, 255, 255]] {
            let mut px = colour;
            iris(&mut px, 0.4);
            assert_eq!(px, colour);
        }
        let mut ring = [166, 138, 104, 255];
        iris(&mut ring, 0.55);
        assert!(ring[1] > ring[0] && ring[0] > ring[2]);
        assert!(ring[1] - ring[0] < 35);
    }
}
