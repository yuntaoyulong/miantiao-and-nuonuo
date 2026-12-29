//! Read the hardware cursor plane's position relative to its output, in pixels.
//! No framebuffer access, input devices or modesetting. With software cursors,
//! a hidden cursor or a powered-off output we deliberately return no position.
use std::{
    collections::BTreeMap,
    ffi::{c_char, c_int},
    fs::{self, File},
    io,
    os::fd::{AsRawFd, RawFd},
    ptr::NonNull,
    slice,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub output: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Cursor plane FB_ID if available, otherwise zero. IDs can be reused.
    pub framebuffer: u32,
}

const CLIENT_ATOMIC: u64 = 3;
const PLANE: u32 = 0xeeee_eeee;
const CONNECTOR: u32 = 0xc0c0_c0c0;
const CURSOR: u64 = 2;
const RESCAN: Duration = Duration::from_secs(2);

// xf86drmMode.h. Only prefixes that we actually inspect are declared. Objects
// always belong to libdrm and must be released using their matching free call.
#[repr(C)]
struct Planes {
    count: u32,
    ids: *const u32,
}
#[repr(C)]
struct Properties {
    count: u32,
    ids: *const u32,
    values: *const u64,
}
#[repr(C)]
struct Property {
    id: u32,
    flags: u32,
    name: [c_char; 32],
}
#[repr(C)]
struct Crtc {
    id: u32,
    buffer: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    mode_valid: c_int,
}

#[link(name = "drm")]
extern "C" {
    fn drmSetClientCap(fd: c_int, cap: u64, value: u64) -> c_int;
    fn drmModeGetPlaneResources(fd: c_int) -> *mut Planes;
    fn drmModeFreePlaneResources(p: *mut Planes);
    fn drmModeObjectGetProperties(fd: c_int, id: u32, kind: u32) -> *mut Properties;
    fn drmModeFreeObjectProperties(p: *mut Properties);
    fn drmModeGetProperty(fd: c_int, id: u32) -> *mut Property;
    fn drmModeFreeProperty(p: *mut Property);
    fn drmModeGetCrtc(fd: c_int, id: u32) -> *mut Crtc;
    fn drmModeFreeCrtc(p: *mut Crtc);
}

struct Owned<T>(NonNull<T>, unsafe extern "C" fn(*mut T));
impl<T> Owned<T> {
    unsafe fn take(p: *mut T, release: unsafe extern "C" fn(*mut T)) -> Option<Self> {
        Some(Self(NonNull::new(p)?, release))
    }
    fn get(&self) -> &T {
        // SAFETY: take is only called with a non-null checked live libdrm allocation.
        unsafe { self.0.as_ref() }
    }
}
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        // SAFETY: exactly one owner, with its matching destructor.
        unsafe { (self.1)(self.0.as_ptr()) }
    }
}

fn properties(fd: RawFd, id: u32, kind: u32) -> Option<Owned<Properties>> {
    unsafe {
        Owned::take(
            drmModeObjectGetProperties(fd, id, kind),
            drmModeFreeObjectProperties,
        )
    }
}

impl Properties {
    fn entries(&self) -> impl Iterator<Item = (u32, u64)> + '_ {
        let (ids, values) = if self.ids.is_null() || self.values.is_null() || self.count > 65536 {
            (&[][..], &[][..])
        } else {
            // SAFETY: libdrm returns count elements of each type, valid until
            // the Properties owner is dropped. The iterator borrows that owner.
            unsafe {
                (
                    slice::from_raw_parts(self.ids, self.count as usize),
                    slice::from_raw_parts(self.values, self.count as usize),
                )
            }
        };
        ids.iter().copied().zip(values.iter().copied())
    }
}

#[derive(Clone, Copy)]
enum Field {
    Type,
    Crtc,
    Framebuffer,
    X,
    Y,
    Other,
}

fn field(fd: RawFd, id: u32) -> Field {
    let Some(p) = (unsafe { Owned::take(drmModeGetProperty(fd, id), drmModeFreeProperty) }) else {
        return Field::Other;
    };
    let name = p.get().name.map(|b| b as u8);
    match name.split(|&b| b == 0).next().unwrap_or_default() {
        b"type" => Field::Type,
        b"CRTC_ID" => Field::Crtc,
        b"FB_ID" => Field::Framebuffer,
        b"CRTC_X" => Field::X,
        b"CRTC_Y" => Field::Y,
        _ => Field::Other,
    }
}

struct CursorPlane {
    id: u32,
    crtc: u32,
    framebuffer: u32,
    x: u32,
    y: u32,
}

impl CursorPlane {
    fn read(&self, fd: RawFd) -> Option<(u32, i32, i32, u32)> {
        let props = properties(fd, self.id, PLANE)?;
        let (mut crtc, mut x, mut y) = (None, None, None);
        let mut framebuffer = 0;
        // Property ordering can change. Match IDs, not offsets in the array.
        for (id, v) in props.get().entries() {
            if id == self.crtc {
                if v == 0 {
                    return None;
                }
                crtc = Some(v as u32);
            } else if id == self.x {
                x = Some(v as i32);
            } else if id == self.y {
                y = Some(v as i32);
            } else if id == self.framebuffer {
                framebuffer = v as u32;
            }
        }
        Some((crtc?, x?, y?, framebuffer))
    }
}

struct Card {
    name: String,
    file: File,
    planes: Vec<CursorPlane>,
    outputs: BTreeMap<u32, Position>,
}

impl Card {
    fn open(name: &str) -> io::Result<Self> {
        let file = File::open(format!("/dev/dri/{name}"))?;
        let fd = file.as_raw_fd();
        // This flag exposes atomic properties to this file descriptor only.
        // There is no DRM master request and no atomic commit.
        if unsafe { drmSetClientCap(fd, CLIENT_ATOMIC, 1) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let resources =
            unsafe { Owned::take(drmModeGetPlaneResources(fd), drmModeFreePlaneResources) }
                .ok_or_else(io::Error::last_os_error)?;
        let list = resources.get();
        if list.ids.is_null() || list.count > 65536 {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "no DRM planes"));
        }
        // SAFETY: resources owns the list of count u32 plane IDs.
        let ids = unsafe { slice::from_raw_parts(list.ids, list.count as usize) };
        let mut fields = BTreeMap::new();
        let mut planes = Vec::new();
        for &id in ids {
            let Some(props) = properties(fd, id, PLANE) else {
                continue;
            };
            let mut plane = CursorPlane {
                id,
                crtc: 0,
                framebuffer: 0,
                x: 0,
                y: 0,
            };
            let mut cursor = false;
            for (pid, v) in props.get().entries() {
                match *fields.entry(pid).or_insert_with(|| field(fd, pid)) {
                    Field::Type => cursor = v == CURSOR,
                    Field::Crtc => plane.crtc = pid,
                    Field::Framebuffer => plane.framebuffer = pid,
                    Field::X => plane.x = pid,
                    Field::Y => plane.y = pid,
                    Field::Other => {}
                }
            }
            if cursor && plane.crtc != 0 && plane.x != 0 && plane.y != 0 {
                planes.push(plane);
            }
        }
        if planes.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "no hardware cursor plane",
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            file,
            planes,
            outputs: BTreeMap::new(),
        })
    }

    fn attach(&mut self, connector: u32, name: String) -> Option<()> {
        let fd = self.file.as_raw_fd();
        let props = properties(fd, connector, CONNECTOR)?;
        let (_, crtc) = props
            .get()
            .entries()
            .find(|&(id, value)| value != 0 && matches!(field(fd, id), Field::Crtc))?;
        let crtc = u32::try_from(crtc).ok()?;
        let mode = unsafe { Owned::take(drmModeGetCrtc(fd, crtc), drmModeFreeCrtc) }?;
        let c = mode.get();
        if c.mode_valid == 0 || c.width == 0 || c.height == 0 {
            return None;
        }
        self.outputs.insert(
            crtc,
            Position {
                output: name,
                x: 0,
                y: 0,
                width: c.width,
                height: c.height,
                framebuffer: 0,
            },
        );
        Some(())
    }

    fn sample(&mut self) -> Option<Position> {
        for index in 0..self.planes.len() {
            let Some((crtc, x, y, framebuffer)) = self.planes[index].read(self.file.as_raw_fd())
            else {
                continue;
            };
            let Some(output) = self.outputs.get(&crtc) else {
                continue;
            };
            self.planes.swap(0, index);
            return Some(Position {
                x,
                y,
                framebuffer,
                ..output.clone()
            });
        }
        None
    }
}

/// Cache the active card and cursor plane. Most samples need a single property
/// query. Display topology and mode changes are discovered outside the hot path.
pub struct Tracker {
    cards: Vec<Card>,
    checked: Instant,
}

impl Tracker {
    pub fn new() -> io::Result<Self> {
        let mut tracker = Self {
            cards: Vec::new(),
            checked: Instant::now(),
        };
        tracker.rescan()?;
        Ok(tracker)
    }

    fn rescan(&mut self) -> io::Result<()> {
        self.checked = Instant::now();
        // sysfs exposes the actual connector names used by the Wayland output.
        // Skip inactive GPUs to avoid waking discrete GPUs in hybrid systems.
        let mut active = BTreeMap::<String, Vec<(u32, String)>>::new();
        for e in fs::read_dir("/sys/class/drm")?.flatten() {
            let Ok(name) = e.file_name().into_string() else {
                continue;
            };
            let Some((card, connector)) = name.split_once('-') else {
                continue;
            };
            if card
                .strip_prefix("card")
                .and_then(|n| n.parse::<u32>().ok())
                .is_none()
            {
                continue;
            }
            if fs::read_to_string(e.path().join("enabled"))
                .unwrap_or_default()
                .trim()
                != "enabled"
            {
                continue;
            }
            let Ok(raw) = fs::read_to_string(e.path().join("connector_id")) else {
                continue;
            };
            let Ok(id) = raw.trim().parse::<u32>() else {
                continue;
            };
            active
                .entry(card.to_owned())
                .or_default()
                .push((id, connector.to_owned()));
        }
        let mut cards = Vec::new();
        let mut error = None;
        for (name, connectors) in active {
            let mut card = if let Some(i) = self.cards.iter().position(|c| c.name == name) {
                self.cards.swap_remove(i)
            } else {
                match Card::open(&name) {
                    Ok(card) => card,
                    Err(e) => {
                        error = Some(e);
                        continue;
                    }
                }
            };
            card.outputs.clear();
            for (id, name) in connectors {
                card.attach(id, name);
            }
            // Drop stale descriptors, including unplugged GPUs. On the next
            // scan a card reusing the same node name is opened from scratch.
            if !card.outputs.is_empty() {
                cards.push(card);
            }
        }
        self.cards = cards;
        if self.cards.is_empty() {
            if let Some(err) = error {
                return Err(err);
            }
        }
        Ok(())
    }

    pub fn sample(&mut self) -> Option<Position> {
        if self.checked.elapsed() >= RESCAN && self.rescan().is_err() {
            self.cards.clear();
        }
        for i in 0..self.cards.len() {
            if let Some(p) = self.cards[i].sample() {
                self.cards.swap(0, i);
                return Some(p);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a real display with visible hardware cursor"]
    fn active_cursor_plane() {
        let mut tracker = Tracker::new().expect("DRM");
        let p = tracker.sample().expect("no active hardware cursor");
        assert!(p.width > 0 && p.height > 0 && !p.output.is_empty());
        println!("{} {}x{}", p.output, p.width, p.height);
        let start = Instant::now();
        for _ in 0..1000 {
            std::hint::black_box(tracker.sample());
        }
        println!("1000 samples: {:?}", start.elapsed());
        tracker.checked = Instant::now() - RESCAN;
        assert!(tracker.sample().is_some());
    }
}
