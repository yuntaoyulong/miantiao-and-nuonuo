//! Export the native paw theme and the shared pose atlas.
mod art;
mod food;
mod glyphs;
mod linux;
mod macos;
mod motion;
#[path = "../live/src/signature.rs"]
mod signature;
mod windows;
use art::Art;
use glyphs::{hot, ROLES};
use std::{env, fs, io, path::Path};

fn hotspot(role: &str, size: u32) -> (u32, u32) {
    let (x, y) = hot(role);
    (
        (x / 100. * size as f32).floor() as u32,
        (y / 100. * size as f32).floor() as u32,
    )
}
fn emit_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> io::Result<()> {
    let mut enc = png::Encoder::new(io::BufWriter::new(fs::File::create(path)?), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Default);
    let mut w = enc.write_header()?;
    w.write_image_data(rgba)?;
    w.finish()?;
    Ok(())
}
fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for file in fs::read_dir(src)? {
        let entry = file?;
        let out = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &out)?;
        } else if entry.file_type()?.is_file() {
            fs::copy(entry.path(), out)?;
        }
    }
    Ok(())
}
fn tile(sheet: &mut [u8], row: usize, col: usize, pixels: &[u8]) {
    for (i, line) in pixels.chunks_exact(512).enumerate() {
        let start = ((row * 128 + i) * 1024 + col * 128) * 4;
        sheet[start..start + 512].copy_from_slice(line);
    }
}
fn portrait(paw: &Art, cats: &Art) -> Art {
    use tiny_skia::{FilterQuality, PixmapPaint, Transform};
    let mut a = Art::new();
    let style = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    a.map.draw_pixmap(
        0,
        0,
        cats.map.as_ref(),
        &style,
        Transform::from_row(0.71, 0., 0., 0.71, 109., 109.),
        None,
    );
    a.map
        .draw_pixmap(0, 0, paw.map.as_ref(), &style, Transform::identity(), None);
    a
}
fn main() -> io::Result<()> {
    let dist = Path::new("dist");
    let preview = dist.join("preview");
    fs::create_dir_all(&preview)?;
    let mut lin = linux::Theme::new();
    let mut mac = macos::Cape::new();
    let mut cape_portraits = macos::Cape::new();
    let mut portraits = linux::Theme::new();
    let mut glyphs = vec![0u8; 1024 * 128 * 26 * 4];
    let mut events = vec![0u8; glyphs.len()];
    let actions = motion::Actions::load();
    for (index, role) in ROLES.into_iter().enumerate() {
        let count = if matches!(role, "wait" | "progress") {
            12
        } else {
            1
        };
        let frames: Vec<_> = (0..count)
            .map(|i| {
                let mut art = Art::new();
                glyphs::render(&mut art, role, i as f32 / count as f32);
                art
            })
            .collect();
        let cats: Vec<_> = (0..if count == 1 { 1 } else { 8 })
            .map(|t| actions.draw(role, t))
            .collect();
        for i in 0..8 {
            tile(&mut events, index, i, &cats[i % cats.len()].sample(128));
            tile(&mut glyphs, index, i, &frames[i * count / 8].sample(128));
        }
        let paired: Vec<_> = frames
            .iter()
            .enumerate()
            .map(|(i, a)| portrait(a, &cats[i * cats.len() / count]))
            .collect();
        if role == "default" {
            emit_png(&preview.join("paw.png"), 128, 128, &frames[0].sample(128))?;
        }
        for size in [24, 32, 40, 48, 64, 96] {
            let pt = hotspot(role, size);
            let pixels: Vec<Vec<u8>> = frames.iter().map(|a| a.sample(size as usize)).collect();
            let mut marked = pixels.clone();
            for frame in &mut marked {
                signature::mark(frame, size, index as u8);
            }
            lin.add(role, size, pt, &marked, 100);
            let paired_pixels: Vec<_> = paired.iter().map(|a| a.sample(size as usize)).collect();
            cape_portraits.add(role, size, pt, &paired_pixels, 100);
            portraits.add(role, size, pt, &paired_pixels, 100);
            mac.add(role, size, pt, &pixels, 100);
            if matches!(size, 32 | 48 | 64 | 96) {
                let ani: Vec<Vec<u8>> = pixels.iter().cycle().take(12).cloned().collect();
                windows::write(&dist.join("Windows"), role, size, pt, &ani, 100)?;
                let fallback: Vec<_> = paired_pixels.iter().cycle().take(12).cloned().collect();
                windows::write(
                    &dist.join("Windows/Portraits"),
                    role,
                    size,
                    pt,
                    &fallback,
                    100,
                )?;
            }
        }
    }
    lin.save(&dist.join("Linux"))?;
    mac.save(&dist.join("macOS"), false)?;
    cape_portraits.save(&dist.join("macOS"), true)?;
    portraits.save(&dist.join("Linux/Portraits"))?;
    emit_png(&preview.join("events.png"), 1024, 26 * 128, &events)?;
    emit_png(&preview.join("glyphs.png"), 1024, 26 * 128, &glyphs)?;
    let (atlas, greeting) = motion::atlas()?;
    greeting
        .save_png(preview.join("greeting.png"))
        .map_err(io::Error::other)?;
    emit_png(
        &preview.join("cats.png"),
        (motion::SIDE * motion::COLS) as u32,
        (motion::SIDE * motion::ROWS) as u32,
        &atlas,
    )?;
    // Phone GPUs need not support the 5632 px tall desktop texture.
    // Android keeps only a few strips in memory, loading new poses on demand.
    let rows = preview.join("rows");
    fs::create_dir_all(&rows)?;
    let width = motion::SIDE * motion::COLS;
    for (i, strip) in atlas.chunks_exact(width * motion::SIDE * 4).enumerate() {
        emit_png(
            &rows.join(format!("{i}.png")),
            width as u32,
            motion::SIDE as u32,
            strip,
        )?;
    }
    for (src, dst) in [
        ("linux", "Linux"),
        ("windows", "Windows"),
        ("macos", "macOS"),
    ] {
        copy_dir(&Path::new("packaging").join(src), &dist.join(dst))?;
        fs::copy(
            preview.join("events.png"),
            dist.join(dst).join("Live/events.png"),
        )?;
        fs::copy(
            preview.join("cats.png"),
            dist.join(dst).join("Live/cats.png"),
        )?;
    }
    if let Some(bin) = env::var_os("PAWSPRINT_LIVE_BIN") {
        fs::copy(bin, dist.join("Linux/Live/pawsprint-live"))?;
    }
    println!(
        "Exported 26 cursor roles, {} motion cells and 208 event cells.",
        motion::COLS * motion::ROWS
    );
    Ok(())
}
