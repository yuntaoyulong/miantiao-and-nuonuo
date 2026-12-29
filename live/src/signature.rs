//! Two opaque colour accents inside the native cursor, shared with the exporter.
//! A pair is accepted only if all six channel checks match.
pub fn offset(size: u32) -> (i32, i32) {
    match size {
        24 => (4, 4),
        32 => (5, 6),
        40 => (7, 8),
        48 => (8, 9),
        96 => (18, 17),
        _ => (11, 12),
    }
}
fn digits(role: u8) -> [u8; 6] {
    [3, role % 6 * 3, 12, 9, role / 6 * 3, 6]
}
#[allow(dead_code)]
pub fn mark(frame: &mut [u8], size: u32, role: u8) {
    let (x, y) = offset(size);
    let i = 4 * (y as usize * size as usize + x as usize);
    let code = digits(role);
    for (p, px) in frame[i..i + 8].chunks_mut(4).enumerate() {
        if px[3] < 150 {
            px[..3].copy_from_slice(&[255, 190, 129]);
        }
        for k in 0..3 {
            let lo = code[3 * p + k] as i16;
            let n = ((px[k] as i16 - lo + 8) / 16).clamp(0, 15);
            px[k] = (16 * n + lo) as u8;
        }
        px[3] = 255;
    }
}
#[allow(dead_code)]
pub fn decode(rgb: [u8; 6]) -> Option<usize> {
    let a = rgb.map(|c| c & 15);
    (0..26u8).find(|&i| digits(i) == a).map(usize::from)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_roles() {
        for s in [24u32, 32, 40, 48, 64, 96] {
            for r in 0..26 {
                let mut frame = vec![255; 4 * (s * s) as usize];
                mark(&mut frame, s, r);
                let (x, y) = offset(s);
                let i = 4 * (y * s as i32 + x) as usize;
                let p = &frame[i..i + 8];
                assert_eq!(
                    decode([p[0], p[1], p[2], p[4], p[5], p[6]]),
                    Some(r as usize)
                );
            }
        }
        assert_eq!(decode([255; 6]), None);
    }
}
