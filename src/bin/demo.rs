//! Feed a sample trajectory through exactly the same state as the desktop.
#[allow(dead_code)]
#[path = "../../live/src/behavior.rs"]
mod behavior;
#[path = "../../live/src/trails.rs"]
mod trails;
use behavior::Behavior;
use std::io::{self, Write};
use tiny_skia::{Color, IntRect, Pixmap, PixmapPaint, Transform};
const TRACK: &[(u64, f32, f32)] = &[
    (0, 405., 70.),
    (240, 405., 70.),
    (1960, 64., 70.),
    (2200, 64., 70.),
    (2760, 470., 70.),
    (3120, 470., 142.),
    (3240, 470., 142.),
    (3800, 470., 18.),
    (4320, 346., 142.),
    (4880, 222., 18.),
    (5220, 222., 83.),
    (13020, 222., 83.),
    (13880, 405., 83.),
    (14080, 418., 70.),
    (14160, 405., 70.),
    (14600, 405., 70.),
];
fn cursor(t: u64) -> (f32, f32) {
    let seg = TRACK.windows(2).find(|s| t <= s[1].0).unwrap();
    let ((s, x, y), (e, u, v)) = (seg[0], seg[1]);
    let f = (t - s) as f32 / (e - s) as f32;
    (x + (u - x) * f, y + (v - y) * f)
}
fn panel() -> Pixmap {
    let mut frame = Pixmap::new(760, 216).unwrap();
    frame.fill(Color::from_rgba8(246, 244, 237, 255));
    for x in [190, 380, 570] {
        for y in 24..192 {
            let k = (760 * y + x) * 4;
            frame.data_mut()[k..k + 4].copy_from_slice(&[213, 211, 203, 255]);
        }
    }
    frame
}
// Feed four independent trajectories to the real live state machine.
// The first frame also serves as the cover in non-animating viewers.
fn together(atlas: &Pixmap) -> io::Result<()> {
    let (mut greet, mut play, mut eat, mut nap) = (
        Behavior::new(),
        Behavior::new(),
        Behavior::new(),
        Behavior::new(),
    );
    greet.update(0, 0., 0.);
    nap.update(0, 0., 0.);
    for i in 0..=72 {
        let a = i as f32 * std::f32::consts::TAU / 72.;
        eat.update(i * 16, 80. * a.cos(), 80. * a.sin());
    }
    for i in 0..=80 {
        let x = ((i as i32 % 40) - 20).abs() as f32 * 5.;
        play.update(i * 12, x, 15.);
    }
    let sequence: Vec<_> = (0..4800)
        .step_by(50)
        .map(|t| {
            [
                greet.update(2500 + t, 0., 0.),
                play.update(960 + 180 + t, 100., 15.),
                eat.update(1152 + 180 + t, 80., 0.),
                nap.update(8000 + t, 0., 0.),
            ]
        })
        .collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let bg = panel();
    for poses in sequence.iter().cycle().skip(36).take(sequence.len()) {
        let mut frame = bg.clone();
        for (i, &(row, col)) in poses.iter().enumerate() {
            assert!((20..=24).contains(&row));
            let rect =
                IntRect::from_xywh((col * 128) as i32, (row * 128) as i32, 128, 128).unwrap();
            let tile = atlas.clone_rect(rect).unwrap();
            frame.draw_pixmap(
                31 + 190 * i as i32,
                25,
                tile.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        out.write_all(frame.data())?;
    }
    out.flush()
}
// Show neighbouring poses on a shared, slowed-down clock so short clicks
// and a single wheel step are legible without handling real device input.
fn buttons(atlas: &Pixmap) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let bg = panel();
    let brush = PixmapPaint::default();
    for step in 0..16 {
        let mut frame = Pixmap::new(760, 432).unwrap();
        for y in [0, 216] {
            frame.draw_pixmap(0, y, bg.as_ref(), &brush, Transform::identity(), None);
        }
        for (i, row) in [33, 34, 35, 38, 36, 37, 39, 41].into_iter().enumerate() {
            let col = if row == 41 { step / 2 } else { step % 8 };
            let tile = atlas
                .clone_rect(IntRect::from_xywh(col * 128, row * 128, 128, 128).unwrap())
                .unwrap();
            frame.draw_pixmap(
                31 + 190 * (i as i32 % 4),
                25 + 216 * (i as i32 / 4),
                tile.as_ref(),
                &brush,
                Transform::identity(),
                None,
            );
        }
        out.write_all(frame.data())?;
    }
    out.flush()
}
fn reactions() -> io::Result<()> {
    let events = Pixmap::load_png("dist/preview/events.png").unwrap();
    let glyphs = Pixmap::load_png("dist/preview/glyphs.png").unwrap();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for t in 0..8 {
        let mut frame = panel();
        for (j, role) in [4, 2, 11, 12].into_iter().enumerate() {
            let cell = IntRect::from_xywh(((t + 4) % 8) * 128, role * 128, 128, 128).unwrap();
            let x = (j * 190) as i32;
            let tile = events.clone_rect(cell).unwrap();
            let symbol = glyphs.clone_rect(cell).unwrap();
            let style = PixmapPaint::default();
            frame.draw_pixmap(
                x + 40,
                34,
                tile.as_ref(),
                &style,
                Transform::identity(),
                None,
            );
            frame.draw_pixmap(
                x + 24,
                19,
                symbol.as_ref(),
                &style,
                Transform::identity(),
                None,
            );
        }
        out.write_all(frame.data())?;
    }
    out.flush()
}
fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--events") {
        return reactions();
    }
    let atlas = Pixmap::load_png("dist/preview/cats.png").unwrap();
    if std::env::args().nth(1).as_deref() == Some("--together") {
        return together(&atlas);
    }
    if std::env::args().nth(1).as_deref() == Some("--click") {
        return buttons(&atlas);
    }
    let paw = Pixmap::load_png("dist/preview/paw.png").unwrap();
    let cells: Vec<_> = (0..atlas.height() as i32 / 128 * 8)
        .map(|i| {
            atlas
                .clone_rect(IntRect::from_xywh(i % 8 * 128, i / 8 * 128, 128, 128).unwrap())
                .unwrap()
        })
        .collect();
    let braking = std::env::args().nth(1).as_deref() == Some("--brake");
    let (width, height, duration) = if braking {
        (560, 226, 2800)
    } else {
        (640, 300, 14600)
    };
    let mut base = Pixmap::new(width, height).unwrap();
    base.fill(Color::from_rgba8(250, 249, 244, 255));
    for y in (10..if braking { 169 } else { height }).step_by(20) {
        for x in (10..width).step_by(20) {
            let i = ((y * width + x) * 4) as usize;
            base.data_mut()[i..i + 4].copy_from_slice(&[205, 201, 189, 255]);
        }
    }
    let mut cats = Behavior::new();
    let mut out = io::BufWriter::new(io::stdout().lock());
    if braking {
        // The pointer reaches its exact destination on frame 10. Each
        // following pose comes from the same clock as the installed helper.
        for i in 0..10 {
            cats.update(i * 8, 464. - i as f32 * 5., 19.);
        }
    }
    for t in (0..duration).step_by(8) {
        let (x, y) = if braking {
            (414. - t.min(400) as f32 * 0.625, 19.)
        } else {
            cursor(t)
        };
        // Skip the hold between grooming and settling down.
        let now = if braking {
            t + 80
        } else if t >= 10120 {
            t + 2800
        } else {
            t
        };
        let (row, col) = cats.update(now, x, y);
        if t % 40 != 0 {
            continue;
        }
        let (cx, cy) = cats.position();
        let mut frame = base.clone();
        if braking {
            let current = match row {
                17 | 40.. => 3,
                16 | 25.. => 2,
                _ if t >= 400 => 1,
                _ => 0,
            };
            for stage in 0..4 {
                let rgb = if stage == current {
                    [180, 85, 56, 255]
                } else {
                    [218, 215, 205, 255]
                };
                for y in 174..177 {
                    for x in 36 + 124 * stage..152 + 124 * stage {
                        let k = (y * 560 + x) * 4;
                        frame.data_mut()[k..k + 4].copy_from_slice(&rgb);
                    }
                }
            }
        }
        let mut stamp = |p: &Pixmap, u: f32, v: f32| {
            frame.draw_pixmap(
                u.round() as i32,
                v.round() as i32,
                p.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        };
        stamp(&cells[row * 8 + col], cx + 20., cy + 20.);
        stamp(&paw, x - 4., y - 4.);
        out.write_all(frame.data())?;
    }
    out.flush()
}
