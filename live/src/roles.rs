//! niri exposes position but no global cursor-shape events. Read just the
//! two colour accents at the cursor centre when the hardware buffer changes.
//! Never request a full frame or accept a larger buffer from the compositor.
use super::*;
use std::os::unix::fs::FileExt;
use wayland_client::WEnum;
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1 as frame, zwlr_screencopy_manager_v1 as manager,
};
pub type Manager = manager::ZwlrScreencopyManagerV1;
type Frame = frame::ZwlrScreencopyFrameV1;
delegate_noop!(Desktop:ignore Manager);
#[derive(Default)]
pub struct Detector {
    pub manager: Option<Manager>,
    pending: Option<Frame>,
    buffer: Option<(Buffer, File, bool)>,
    last: Option<(u32, u32)>,
    next: u64,
    retry: u8,
    on_settle: bool,
    role: usize,
    last_role: usize,
    began: u64,
    pub offset: (i32, i32),
}
pub fn cursor_size() -> u32 {
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join(".local/share"))
        });
    dir.and_then(|d| std::fs::read_to_string(d.join("icons/PawSprint/.niri.kdl")).ok())
        .and_then(|s| {
            s.lines().find_map(|line| {
                line.trim()
                    .strip_prefix("xcursor-size ")?
                    .trim()
                    .parse()
                    .ok()
            })
        })
        .or_else(|| std::env::var("XCURSOR_SIZE").ok()?.parse().ok())
        .unwrap_or(64)
}
impl Detector {
    pub fn reset(&mut self) {
        if let Some(f) = self.pending.take() {
            f.destroy();
        }
        if let Some((b, ..)) = self.buffer.take() {
            b.destroy();
        }
        self.role = 0;
        self.last = None;
        self.next = 0;
        self.retry = 0;
        self.on_settle = false;
    }
    pub fn check(
        &mut self,
        now: u64,
        q: &QueueHandle<Desktop>,
        output: &wl_output::WlOutput,
        id: u32,
        p: &drm::Position,
        idle: u64,
    ) {
        let Some(m) = self.manager.as_ref() else {
            return;
        };
        let key = (id, p.framebuffer);
        // A cursor that moved before compositing may miss its tag. After the
        // final retry, make one additional check when the motion stops.
        let settled = self.on_settle && idle >= 85;
        if self.pending.is_some()
            || now < self.next
            || (self.last == Some(key) && self.retry == 0 && !settled)
        {
            return;
        }
        let x = p.x + self.offset.0;
        let y = p.y + self.offset.1;
        if x < 0 || y < 0 || x + 2 > p.width as i32 || y >= p.height as i32 {
            return;
        }
        if self.last != Some(key) {
            self.retry = 2;
            self.on_settle = idle < 85;
        }
        if settled {
            self.on_settle = false;
        }
        self.last = Some(key);
        self.next = now + 44;
        self.pending = Some(m.capture_output_region(1, output, x, y, 2, 1, q, ()));
    }
    pub fn busy(&self) -> bool {
        matches!(self.role, 4 | 5)
    }
    pub fn role(&mut self, now: u64, idle: u64, motion: usize) -> Option<usize> {
        if self.role != self.last_role {
            self.last_role = self.role;
            self.began = now;
        }
        let idle = idle.min(now.saturating_sub(self.began));
        match self.role {
            0 => None,
            4 | 5 => Some(EVENT_BASE + self.role * 8 + ((now - self.began) / 150 % 8) as usize),
            _ if idle >= 8000 => None,
            9..=14 | 17..=20 => Some(EVENT_BASE + self.role * 8),
            // Hover poses yield until the stride is complete. Busy,
            // resize and drag cursors always keep their immediate feedback.
            _ if motion < 16 || (behavior::LANDING..=39).contains(&motion) => None,
            _ if idle >= 1500 => None,
            _ if idle >= 85 => Some(EVENT_BASE + self.role * 8),
            _ => None,
        }
    }
    fn new_buffer(
        &mut self,
        shm: &wl_shm::WlShm,
        q: &QueueHandle<Desktop>,
        f: wl_shm::Format,
    ) -> io::Result<()> {
        let fd = unsafe { libc::memfd_create(c"paw-colours".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let file = unsafe { File::from_raw_fd(fd) };
        file.set_len(8)?;
        let pool = shm.create_pool(file.as_fd(), 8, q, ());
        let b = pool.create_buffer(0, 2, 1, 8, f, q, ());
        pool.destroy();
        self.buffer = Some((
            b,
            file,
            matches!(f, wl_shm::Format::Xbgr8888 | wl_shm::Format::Abgr8888),
        ));
        Ok(())
    }
}
impl Dispatch<Frame, ()> for Desktop {
    fn event(
        s: &mut Self,
        f: &Frame,
        e: frame::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        let d = &mut s.detector;
        if d.pending.as_ref() != Some(f) {
            return;
        }
        let mut hit = None;
        match e {
            frame::Event::Buffer {
                format: WEnum::Value(format),
                width: 2,
                height: 1,
                stride: 8,
            } if matches!(
                format,
                wl_shm::Format::Xrgb8888
                    | wl_shm::Format::Argb8888
                    | wl_shm::Format::Xbgr8888
                    | wl_shm::Format::Abgr8888
            ) =>
            {
                if let Some(shm) = s.shm.as_ref() {
                    if d.new_buffer(shm, q, format).is_ok() {
                        f.copy(&d.buffer.as_ref().unwrap().0);
                        return;
                    }
                }
            }
            frame::Event::Ready { .. } => {
                if let Some((_, file, rgb)) = &d.buffer {
                    let mut pixels = [0; 8];
                    if file.read_exact_at(&mut pixels, 0).is_ok() {
                        let [a, b, c, _, e, g, h, _] = pixels;
                        hit = signature::decode(if *rgb {
                            [a, b, c, e, g, h]
                        } else {
                            [c, b, a, h, g, e]
                        });
                    }
                    let _ = file.write_all_at(&[0; 8], 0);
                }
            }
            frame::Event::Buffer { .. } | frame::Event::Failed => {}
            _ => return,
        }
        f.destroy();
        d.pending = None;
        if let Some((b, ..)) = d.buffer.take() {
            b.destroy();
        }
        d.retry = if hit.is_some() {
            d.on_settle = false;
            0
        } else {
            d.retry.saturating_sub(1)
        };
        d.role = hit.unwrap_or(0);
    }
}
#[test]
fn priority() {
    let mut d = Detector::default();
    d.role = 4;
    assert_eq!(d.role(0, 0, 16), Some(EVENT_BASE + 32));
    assert_eq!(d.role(450, 9100, 28), Some(EVENT_BASE + 35));
    d.role = 11;
    assert_eq!(d.role(451, 0, 12), Some(EVENT_BASE + 88));
    d.role = 2;
    assert_eq!(d.role(452, 0, 16), None);
    assert_eq!(d.role(549, 92, 12), None);
    assert_eq!(d.role(550, 92, 25), None);
    assert_eq!(d.role(550, 92, 16), Some(EVENT_BASE + 16));
    assert_eq!(d.role(9000, 8000, 16), None);
    d.role = 0;
    assert_eq!(d.role(9900, 9000, 16), None);
}
