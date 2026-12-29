//! Self-contained RIFF/ACON files. Each icon chunk is a CUR with its own hotspot.
use std::fs;
use std::io::{self, Error, ErrorKind};
use std::path::Path;

fn dwords(buf: &mut Vec<u8>, values: &[u32]) {
    for n in values {
        buf.extend_from_slice(&n.to_le_bytes());
    }
}

fn chunk(dst: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    dst.extend_from_slice(name);
    dst.extend_from_slice(&(data.len() as u32).to_le_bytes());
    dst.extend_from_slice(data);
    if data.len() % 2 == 1 {
        dst.push(0);
    }
}

fn cur(side: u32, hot: (u32, u32), rgba: &[u8]) -> Vec<u8> {
    let mask_stride = side.div_ceil(32) * 4;
    let image_bytes = side * (side * 4 + mask_stride);
    // CUR: reserved, type, image count, directory entry (width 0 means 256).
    let mut out = vec![0, 0, 2, 0, 1, 0, side as u8, side as u8, 0, 0];
    out.extend_from_slice(&(hot.0 as u16).to_le_bytes());
    out.extend_from_slice(&(hot.1 as u16).to_le_bytes());
    dwords(&mut out, &[40 + image_bytes, 22]);
    // The DIB height counts both the 32-bit colour bitmap and the AND plane.
    dwords(
        &mut out,
        &[
            40,
            side,
            2 * side,
            1 | (32 << 16),
            0,
            image_bytes,
            0,
            0,
            0,
            0,
        ],
    );
    let mut mask = vec![0u8; (side * mask_stride) as usize];
    out.reserve(image_bytes as usize);
    for (y, row) in rgba.chunks_exact(side as usize * 4).rev().enumerate() {
        for (x, p) in row.chunks_exact(4).enumerate() {
            if p[3] == 0 {
                mask[y * mask_stride as usize + x / 8] |= 0x80 >> (x % 8);
                out.extend_from_slice(&[0; 4]);
            } else {
                out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
    }
    out.extend(mask);
    out
}

/// `frames` contains straight-alpha RGBA in top-down row order.
pub fn write(
    root: &Path,
    role: &str,
    size: u32,
    hotspot: (u32, u32),
    frames: &[Vec<u8>],
    ms: u32,
) -> io::Result<()> {
    if !(1..=256).contains(&size)
        || hotspot.0 >= size
        || hotspot.1 >= size
        || frames.is_empty()
        || frames.len() > 4096
        || frames.iter().any(|f| f.len() != (size * size * 4) as usize)
        || role.is_empty()
        || !role.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || ms == 0
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "invalid animated cursor",
        ));
    }

    let count = frames.len() as u32;
    let ticks = ((u64::from(ms) * 60 + 500) / 1000).max(1) as u32;
    let mut header = Vec::new();
    // AF_ICON. No sequence is needed, as each image is used once per loop.
    dwords(&mut header, &[36, count, count, 0, 0, 0, 0, ticks, 1]);
    let mut acon = b"ACON".to_vec();
    chunk(&mut acon, b"anih", &header);
    let mut rates = Vec::new();
    dwords(&mut rates, &vec![ticks; frames.len()]);
    chunk(&mut acon, b"rate", &rates);
    let mut list = b"fram".to_vec();
    for rgba in frames {
        chunk(&mut list, b"icon", &cur(size, hotspot, rgba));
    }
    chunk(&mut acon, b"LIST", &list);
    let mut file = Vec::with_capacity(acon.len() + 8);
    chunk(&mut file, b"RIFF", &acon);
    let dir = root.join(size.to_string());
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(format!("{role}.ani")), file)
}
