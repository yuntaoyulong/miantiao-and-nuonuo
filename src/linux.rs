//! Xcursor 1.0 writer. All sizes for a role share one file; Xlib and Wayland
//! select the closest nominal size and play the matching chunks in order.
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::Path;

const IMAGE: u32 = 0xfffd0002;
const HEADER: u32 = 16;
const TOC: u32 = 12;
const CHUNK: u32 = 36;

struct Sequence {
    hot: (u32, u32),
    delay: u32,
    pixels: Vec<Vec<u8>>,
}

#[derive(Default)]
pub struct Theme {
    roles: BTreeMap<String, BTreeMap<u32, Sequence>>,
}

fn premultiply(x: u8, a: u8) -> u8 {
    ((u16::from(x) * u16::from(a) + 127) / 255) as u8
}

fn words(w: &mut impl Write, fields: &[u32]) -> io::Result<()> {
    for field in fields {
        w.write_all(&field.to_le_bytes())?;
    }
    Ok(())
}

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, role: &str, size: u32, hotspot: (u32, u32), frames: &[Vec<u8>], ms: u32) {
        assert!(!role.is_empty() && role.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
        assert!((1..=32767).contains(&size) && hotspot.0 < size && hotspot.1 < size);
        assert!(!frames.is_empty() && ms > 0);
        let pixels = frames
            .iter()
            .map(|frame| {
                assert_eq!(frame.len(), size as usize * size as usize * 4);
                let mut packed = Vec::with_capacity(frame.len());
                for rgba in frame.chunks_exact(4) {
                    let (r, g, b, a) = (rgba[0], rgba[1], rgba[2], rgba[3]);
                    // Xcursor stores premultiplied ARGB32 in little-endian order.
                    packed.extend_from_slice(&[
                        premultiply(b, a),
                        premultiply(g, a),
                        premultiply(r, a),
                        a,
                    ]);
                }
                packed
            })
            .collect();
        self.roles.entry(role.to_owned()).or_default().insert(
            size,
            Sequence {
                hot: hotspot,
                delay: ms,
                pixels,
            },
        );
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let theme = root.join("PawSprint");
        let dst = theme.join("cursors");
        fs::create_dir_all(&dst)?;
        fs::write(theme.join("index.theme"),
            "[Icon Theme]\nName=PawSprint\nComment=PawSprint Live · Paw and two mouse companions\nComment[zh_CN]=猫爪与双猫跟随光标\nInherits=Adwaita\n")?;
        for (role, sizes) in &self.roles {
            let path = dst.join(role);
            if path.is_symlink() {
                fs::remove_file(&path)?;
            }
            let mut w = BufWriter::new(fs::File::create(&path)?);
            let n: usize = sizes.values().map(|s| s.pixels.len()).sum();
            let count = u32::try_from(n).map_err(io::Error::other)?;
            w.write_all(b"Xcur")?;
            words(&mut w, &[HEADER, 0x10000, count])?;
            let mut offset = u64::from(HEADER) + u64::from(TOC) * u64::from(count);
            for (&size, seq) in sizes {
                for frame in &seq.pixels {
                    words(
                        &mut w,
                        &[
                            IMAGE,
                            size,
                            u32::try_from(offset).map_err(io::Error::other)?,
                        ],
                    )?;
                    offset += u64::from(CHUNK) + frame.len() as u64;
                }
            }
            for (&size, seq) in sizes {
                let fields = [
                    CHUNK, IMAGE, size, 1, size, size, seq.hot.0, seq.hot.1, seq.delay,
                ];
                for frame in &seq.pixels {
                    words(&mut w, &fields)?;
                    w.write_all(frame)?;
                }
            }
            w.flush()?;
            for alias in aliases(role).split_ascii_whitespace() {
                if self.roles.contains_key(alias) {
                    continue;
                }
                let target = dst.join(alias);
                if target.is_symlink() {
                    fs::remove_file(&target)?;
                }
                #[cfg(unix)]
                std::os::unix::fs::symlink(role, &target)?;
                #[cfg(not(unix))]
                fs::copy(&path, &target)?;
            }
        }
        Ok(())
    }
}

// CSS/Wayland, X11 cursorfont, GTK/Qt and legacy bitmap IDs. Relative links
// keep the installed theme and compressed release small, even with many aliases.
fn aliases(role: &str) -> &'static str {
    match role {
        "default" => "left_ptr arrow top_left_arrow right_ptr draft_small draft_large default_cursor",
        "pointer" => "hand hand1 hand2 pointing_hand pointing-hand link_pointer
            9d800788f1b08800ae810202380a0822 e29285e634086352946a0e7090d73106",
        "text" => "xterm ibeam i-beam text_cursor",
        "vertical-text" => "vertical_text vertical-text-cursor",
        "wait" => "watch busy clock",
        "progress" => "left_ptr_watch half-busy half_busy appstarting progress_cursor
            00000000000000020006000e7e9ffc3f 08e8e1c95fe2fc01f976f1e063a24ccd 3ecb610c1bf2410f44200f48c40d3599",
        "help" => "question_arrow left_ptr_help whats_this whats-this
            5c6cd98b3f3ebcb1f9c7f1c204630408 d9ce0ab605698f320427677b458ad60b",
        "crosshair" => "cross cross_reverse diamond_cross tcross cross_hair precise plus",
        "cell" => "crosscell",
        "move" => "fleur all-scroll all-resize size_all size-all dnd-move dnd_move
            4498f0e0c1937ffe01fd06f973665830 9081237383d90e509aa00f00170e968f fcf21c00b30f7e3f83fe0dfd12e71cff",
        "grab" => "openhand open_hand open-hand",
        "grabbing" => "closedhand closed_hand closed-hand grabbing_hand",
        "not-allowed" => "no-drop no_drop not_allowed X_cursor forbidden crossed_circle circle
            dnd-none dnd-no-drop dnd_no_drop 03b6e0fcb3499374a867c041f52298f0",
        "copy" => "dnd-copy dnd_copy drag-copy 1081e37283d90000800003c07f3ef6bf 6407b0e94181790501fd1e167b474872",
        "alias" => "link dnd-link dnd_link drag-link 3085a0e285430894940527032f8b26df
            640fb0e74195791501fd1ed57b41487f a2a266d0498c3104214a47bd64ab0fc8",
        "zoom-in" => "zoom_in zoomin",
        "zoom-out" => "zoom_out zoomout",
        "ns-resize" => "n-resize s-resize row-resize top_side bottom_side split_v split-v size_ver size-ver
            sb_v_double_arrow double_arrow v_double_arrow sb_up_arrow sb_down_arrow
            00008160000006810000408080010102 2870a09082c103050810ffdffffe0204",
        "ew-resize" => "e-resize w-resize col-resize left_side right_side split_h split-h size_hor size-hor
            sb_h_double_arrow h_double_arrow sb_left_arrow sb_right_arrow
            028006030e0e7ebffc7f7070c0600140 14fef782d02440884392942c11205230",
        "nwse-resize" => "nw-resize se-resize top_left_corner bottom_right_corner bd_double_arrow
            size_fdiag size-fdiag c7088f0f3e6c8088236ef8e1e3e70000",
        "nesw-resize" => "ne-resize sw-resize top_right_corner bottom_left_corner fd_double_arrow
            size_bdiag size-bdiag fcf1c3c7cd4491d801f1e1c78f100000",
        "context-menu" => "context_menu dnd-ask dnd_ask menu",
        "pencil" => "pen handwriting",
        "up-arrow" => "up_arrow center_ptr",
        _ => "",
    }
}
