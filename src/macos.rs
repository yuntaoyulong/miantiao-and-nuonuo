//! Mousecape v2 property lists. Upstream field names and cursor IDs:
//! https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m
//! apply.m limits the series to 24 frames. Each representation is a vertical PNG filmstrip.
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

const POINTS: u32 = 48;
const FRAME_LIMIT: usize = 24;

// Mousecape's named roles, numeric system cursors and Tahoe pointer variants.
// Keep Empty, Poof and camera tools alone: they have no equivalent in this theme.
// The four Windows-specific selectors are deliberately not mapped to unrelated slots.
const ROLES: &[(&str, &[&str])] = &[
    ("default", &["coregraphics.Arrow", "coregraphics.ArrowS"]),
    ("pointer", &["cursor.13"]),
    (
        "text",
        &[
            "coregraphics.IBeam",
            "coregraphics.IBeamXOR",
            "coregraphics.IBeamS",
        ],
    ),
    ("vertical-text", &["cursor.26"]),
    ("wait", &["coregraphics.Wait"]),
    ("progress", &["cursor.4"]),
    ("help", &["cursor.40"]),
    ("crosshair", &["cursor.7", "cursor.8"]),
    ("cell", &["cursor.20", "cursor.41"]),
    ("move", &["coregraphics.Move"]),
    ("grab", &["cursor.12"]),
    ("grabbing", &["cursor.11"]),
    ("not-allowed", &["cursor.3"]),
    ("copy", &["coregraphics.Copy", "cursor.5"]),
    ("alias", &["coregraphics.Alias", "cursor.2"]),
    ("zoom-in", &["cursor.42"]),
    ("zoom-out", &["cursor.43"]),
    (
        "ns-resize",
        &[
            "cursor.21",
            "cursor.22",
            "cursor.23",
            "cursor.31",
            "cursor.32",
            "cursor.36",
        ],
    ),
    (
        "ew-resize",
        &[
            "cursor.17",
            "cursor.18",
            "cursor.19",
            "cursor.27",
            "cursor.28",
            "cursor.38",
        ],
    ),
    ("nwse-resize", &["cursor.33", "cursor.34", "cursor.35"]),
    ("nesw-resize", &["cursor.29", "cursor.30", "cursor.37"]),
    ("context-menu", &["coregraphics.ArrowCtx", "cursor.24"]),
];

struct Strip {
    hot: (u32, u32),
    count: usize,
    cycle_ms: u32,
    pixels: Vec<u8>,
}

#[derive(Default)]
pub struct Cape {
    roles: BTreeMap<String, BTreeMap<u32, Strip>>,
}

impl Cape {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, role: &str, size: u32, hotspot: (u32, u32), frames: &[Vec<u8>], ms: u32) {
        if !ROLES.iter().any(|(name, _)| role == *name) || ![POINTS, POINTS * 2].contains(&size) {
            return;
        }
        assert!(!frames.is_empty() && hotspot.0 < size && hotspot.1 < size);
        let count = frames.len().min(FRAME_LIMIT);
        let cycle_ms = ms * frames.len() as u32;
        let bytes = (4 * size * size) as usize;
        let mut pixels = Vec::with_capacity(bytes * count);
        for i in 0..count {
            let phase = (i * frames.len() + count / 2) / count;
            assert_eq!(frames[phase].len(), bytes);
            pixels.extend_from_slice(&frames[phase]);
        }
        self.roles.entry(role.into()).or_default().insert(
            size,
            Strip {
                hot: hotspot,
                count,
                cycle_ms,
                pixels,
            },
        );
    }

    pub fn save(&self, root: &Path, portraits: bool) -> io::Result<()> {
        let mut document = Vec::new();
        document.extend_from_slice(br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
<key>MinimumVersion</key><real>2.0</real>
<key>Version</key><real>2.0</real>
<key>Author</key><string>PawSprint</string>
<key>CapeName</key><string>PawSprint</string>
<key>CapeVersion</key><real>2.0</real>
<key>Identifier</key><string>io.pawsprint.duo</string>
<key>HiDPI</key><true/>
<key>Cloud</key><false/>
<key>Cursors</key>
<dict>
"#);
        for &(name, identifiers) in ROLES {
            let Some(reps) = self.roles.get(name) else {
                continue;
            };
            // Point dimensions and the click target are shared by 1× and 2×.
            let Some(first) = reps.get(&POINTS) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Missing 1x PNG for {name}"),
                ));
            };
            let mut cursor = Vec::new();
            writeln!(cursor, "<dict>")?;
            writeln!(
                cursor,
                "<key>FrameCount</key><integer>{}</integer>",
                first.count
            )?;
            writeln!(
                cursor,
                "<key>FrameDuration</key><real>{:.12}</real>",
                first.cycle_ms as f64 / (1000.0 * first.count as f64)
            )?;
            writeln!(cursor, "<key>HotSpotX</key><real>{}</real>", first.hot.0)?;
            writeln!(cursor, "<key>HotSpotY</key><real>{}</real>", first.hot.1)?;
            writeln!(cursor, "<key>PointsWide</key><real>{POINTS}</real>")?;
            writeln!(cursor, "<key>PointsHigh</key><real>{POINTS}</real>")?;
            writeln!(cursor, "<key>Representations</key><array>")?;
            for (&size, strip) in reps {
                assert_eq!((strip.count, strip.cycle_ms), (first.count, first.cycle_ms));
                let mut data = Vec::new();
                {
                    let mut enc = png::Encoder::new(&mut data, size, size * strip.count as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.set_depth(png::BitDepth::Eight);
                    enc.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
                    enc.set_compression(png::Compression::Default);
                    enc.set_adaptive_filter(png::AdaptiveFilterType::Adaptive);
                    let mut writer = enc.write_header().map_err(io::Error::other)?;
                    writer
                        .write_image_data(&strip.pixels)
                        .map_err(io::Error::other)?;
                    writer.finish().map_err(io::Error::other)?;
                }
                cursor.extend_from_slice(b"<data>\n");
                encode_data(&mut cursor, &data);
                cursor.extend_from_slice(b"</data>\n");
            }
            cursor.extend_from_slice(b"</array>\n</dict>\n");
            for ident in identifiers {
                writeln!(document, "<key>com.apple.{ident}</key>")?;
                document.extend_from_slice(&cursor);
            }
        }
        document.extend_from_slice(b"</dict>\n</dict>\n</plist>\n");
        fs::create_dir_all(root)?;
        let name = if portraits {
            document = String::from_utf8(document)
                .unwrap()
                .replace(
                    "<string>io.pawsprint.duo</string>",
                    "<string>io.pawsprint.portraits</string>",
                )
                .replace(
                    "<key>CapeName</key><string>PawSprint</string>",
                    "<key>CapeName</key><string>PawSprint Portraits</string>",
                )
                .into_bytes();
            "PawSprint-Portraits.cape"
        } else {
            "PawSprint.cape"
        };
        let mut output = BufWriter::new(fs::File::create(root.join(name))?);
        output.write_all(&document)?;
        output.flush()
    }
}

// A plist data element is base64 with optional line breaks.
fn encode_data(out: &mut Vec<u8>, data: &[u8]) {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for line in data.chunks(57) {
        for part in line.chunks(3) {
            let a = part[0];
            let b = part.get(1).copied().unwrap_or(0);
            let c = part.get(2).copied().unwrap_or(0);
            out.extend_from_slice(&[
                B64[(a >> 2) as usize],
                B64[((a & 3) << 4 | b >> 4) as usize],
                if part.len() > 1 {
                    B64[((b & 15) << 2 | c >> 6) as usize]
                } else {
                    b'='
                },
                if part.len() > 2 {
                    B64[(c & 63) as usize]
                } else {
                    b'='
                },
            ]);
        }
        out.push(b'\n');
    }
}
