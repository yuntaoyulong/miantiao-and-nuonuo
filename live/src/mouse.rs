//! Optional reactions to physical mouse buttons and vertical scrolling.
//! Only dedicated mouse interfaces qualify. Each read-only fd has its own
//! evdev allowlist. Never grab a device or change its settings.
use crate::behavior::Input;
use std::{
    fs::{self, File, OpenOptions},
    io,
    mem::size_of,
    os::{
        fd::AsRawFd,
        unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

const KEY: u16 = 1;
const REL: u16 = 2;
const LEFT: u16 = 0x110;
const WHEEL: u16 = 8;
const HI_RES: u16 = 11;
const BITS: usize = usize::BITS as usize;
type Keys = [usize; 768 / BITS];
const BUTTON_WORD: usize = LEFT as usize / BITS;
const SHIFT: usize = LEFT as usize % BITS;
const SCAN_MS: u64 = 2_000;

fn dedicated(keys: &Keys, rel: usize) -> bool {
    // Require REL_X, REL_Y and BTN_LEFT. Reject every non-mouse key,
    // including media keys on composite HID interfaces.
    rel & 3 == 3
        && keys[BUTTON_WORD] & (1 << SHIFT) != 0
        && keys
            .iter()
            .enumerate()
            .all(|(i, &word)| word == 0 || (i == BUTTON_WORD && word & !(0xff << SHIFT) == 0))
}

fn mouse_tagged(udev: &str) -> bool {
    let mut mouse = false;
    for line in udev.lines() {
        if line == "E:ID_INPUT_MOUSE=1" {
            mouse = true;
        } else if line.starts_with("E:ID_INPUT_") && line.ends_with("=1") {
            return false;
        }
    }
    mouse
}

fn candidate(sys: &Path) -> Option<PathBuf> {
    let name = sys.file_name()?.to_str()?;
    name.strip_prefix("event")?.parse::<u32>().ok()?;
    let dev = fs::read_to_string(sys.join("dev")).ok()?;
    let udev = fs::read_to_string(format!("/run/udev/data/c{}", dev.trim())).ok()?;
    if !mouse_tagged(&udev)
        || sys
            .canonicalize()
            .ok()?
            .starts_with("/sys/devices/virtual/input")
    {
        return None;
    }
    let device = sys.join("device");
    let bus = fs::read_to_string(device.join("id/bustype")).ok()?;
    // USB, Bluetooth (including UHID), PS/2 and I2C.
    if !matches!(bus.trim(), "0003" | "0005" | "0011" | "0018") {
        return None;
    }
    let caps = device.join("capabilities");
    let raw = fs::read_to_string(caps.join("key")).ok()?;
    let mut keys = [0; 768 / BITS];
    for (i, word) in raw.split_ascii_whitespace().rev().enumerate() {
        *keys.get_mut(i)? = usize::from_str_radix(word, 16).ok()?;
    }
    let rel = fs::read_to_string(caps.join("rel")).ok()?;
    dedicated(&keys, usize::from_str_radix(rel.trim(), 16).ok()?)
        .then(|| Path::new("/dev/input").join(name))
}

#[repr(C)]
struct InputMask {
    kind: u32,
    bytes: u32,
    bits: u64,
}

// EVIOCSMASK only restricts the private receive queue of this descriptor.
fn allow(file: &File, kind: u16, words: &[usize]) -> bool {
    let mask = InputMask {
        kind: kind.into(),
        bytes: std::mem::size_of_val(words) as u32,
        bits: words.as_ptr() as usize as u64,
    };
    let op = libc::_IOW::<InputMask>(b'E' as u32, 0x93);
    // SAFETY: InputMask matches linux/input.h and words lives through ioctl.
    unsafe { libc::ioctl(file.as_raw_fd(), op, &mask) == 0 }
}

fn wheel_code(rel: usize) -> u16 {
    // A detent generally generates both codes. Subscribe to only one.
    if rel & (1 << WHEEL) != 0 {
        WHEEL
    } else if rel & (1 << HI_RES) != 0 {
        HI_RES
    } else {
        0
    }
}

#[derive(Default)]
struct Buttons {
    down: [bool; 3],
    remainder: i32,
    dropped: bool,
}

impl Buttons {
    fn release(&mut self, send: &mut impl FnMut(Input)) {
        for (i, down) in self.down.iter_mut().enumerate() {
            if std::mem::take(down) {
                send(button(i, false));
            }
        }
        self.remainder = 0;
    }

    fn event(
        &mut self,
        kind: u16,
        code: u16,
        value: i32,
        wheel: u16,
        send: &mut impl FnMut(Input),
    ) {
        if kind == 0 {
            match code {
                3 => {
                    // SYN_DROPPED: discard the incomplete packet.
                    self.release(send);
                    self.dropped = true;
                }
                0 => self.dropped = false, // SYN_REPORT
                _ => {}
            }
        } else if !self.dropped {
            if kind == KEY && (LEFT..LEFT + 3).contains(&code) && matches!(value, 0 | 1) {
                let i = usize::from(code - LEFT);
                let pressed = value == 1;
                if self.down[i] != pressed {
                    self.down[i] = pressed;
                    send(button(i, pressed));
                }
            } else if kind == REL && code == wheel && wheel != 0 {
                let steps = if wheel == HI_RES {
                    self.remainder = self.remainder.saturating_add(value);
                    let n = self.remainder / 120;
                    self.remainder %= 120;
                    n
                } else {
                    value
                };
                if steps != 0 {
                    send(Input::Wheel(steps));
                }
            }
        }
    }
}

fn button(i: usize, pressed: bool) -> Input {
    match i {
        0 => Input::Left(pressed),
        1 => Input::Right(pressed),
        _ => Input::Middle(pressed),
    }
}

struct Device {
    path: PathBuf,
    file: File,
    wheel: u16,
    state: Buttons,
}

impl Device {
    fn open(path: PathBuf) -> Option<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC | libc::O_NOFOLLOW)
            .open(&path)
            .ok()?;
        let meta = file.metadata().ok()?;
        if !meta.file_type().is_char_device() || libc::major(meta.rdev()) != 13 {
            return None;
        }
        let fd = file.as_raw_fd();
        // Recheck capabilities on the actual fd in case hotplug reused a node
        // between the sysfs scan and open. EVIOCGBIT queries capabilities only.
        let mut keys: Keys = [0; 768 / BITS];
        let mut rel = 0usize;
        let key_op = libc::_IOR::<Keys>(b'E' as u32, 0x20 + u32::from(KEY));
        let rel_op = libc::_IOR::<usize>(b'E' as u32, 0x20 + u32::from(REL));
        // SAFETY: the encoded ioctl byte counts match these writable buffers.
        if unsafe { libc::ioctl(fd, key_op, keys.as_mut_ptr()) } < 0
            || unsafe { libc::ioctl(fd, rel_op, &mut rel) } < 0
            || !dedicated(&keys, rel)
        {
            return None;
        }
        let wheel = wheel_code(rel);
        keys.fill(0);
        keys[BUTTON_WORD] = 7 << SHIFT;
        let scroll = if wheel == 0 { 0 } else { 1usize << wheel };
        if !allow(&file, KEY, &keys)
            || !allow(&file, REL, &[scroll])
            || !allow(&file, 0, &[(1 << KEY) | (1 << REL)])
        {
            return None;
        }
        Some(Self {
            path,
            file,
            wheel,
            state: Buttons::default(),
        })
    }

    fn drain(&mut self, send: &mut impl FnMut(Input)) -> bool {
        // SAFETY: Linux input_event consists entirely of integer fields.
        let mut events: [libc::input_event; 16] = unsafe { std::mem::zeroed() };
        for _ in 0..8 {
            // SAFETY: read writes at most the size of this aligned array.
            let n = unsafe {
                libc::read(
                    self.file.as_raw_fd(),
                    events.as_mut_ptr().cast(),
                    size_of::<[libc::input_event; 16]>(),
                )
            };
            if n < 0 {
                return matches!(
                    io::Error::last_os_error().kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                );
            }
            if n == 0 || n as usize % size_of::<libc::input_event>() != 0 {
                return false;
            }
            let count = n as usize / size_of::<libc::input_event>();
            for event in &events[..count] {
                self.state
                    .event(event.type_, event.code, event.value, self.wheel, send);
            }
            if count < events.len() {
                break;
            }
        }
        true
    }
}

pub struct Mouse {
    devices: Vec<Device>,
    next_scan: u64,
    enabled: bool,
}

impl Mouse {
    pub fn new() -> Self {
        let mut mouse = Self {
            devices: Vec::new(),
            next_scan: SCAN_MS,
            enabled: std::env::var_os("PAWSPRINT_BUTTONS").as_deref()
                != Some(std::ffi::OsStr::new("0")),
        };
        if mouse.enabled {
            mouse.scan();
        }
        mouse
    }

    pub fn count(&self) -> usize {
        self.devices.len()
    }

    fn scan(&mut self) {
        let Ok(entries) = fs::read_dir("/sys/class/input") else {
            return;
        };
        for entry in entries.flatten() {
            let Some(path) = candidate(&entry.path()) else {
                continue;
            };
            if self.devices.iter().any(|d| d.path == path) {
                continue;
            }
            if let Some(device) = Device::open(path) {
                self.devices.push(device);
            }
        }
    }

    pub fn poll(&mut self, now: u64, mut send: impl FnMut(Input)) {
        if !self.enabled {
            return;
        }
        self.devices.retain_mut(|device| {
            let connected = device.drain(&mut send);
            if !connected {
                device.state.release(&mut send);
            }
            connected
        });
        if now >= self.next_scan {
            self.next_scan = now.saturating_add(SCAN_MS);
            self.scan();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_non_mouse_interfaces() {
        let tags = "E:ID_INPUT=1\nE:ID_INPUT_MOUSE=1\n";
        assert!(mouse_tagged(tags));
        assert!(!mouse_tagged("E:ID_INPUT_KEYBOARD=1"));
        assert!(!mouse_tagged(&format!("{tags}E:ID_INPUT_KEYBOARD=1")));
        let mut keys: Keys = [0; 768 / BITS];
        assert!(!dedicated(&keys, 3));
        keys[BUTTON_WORD] = 0x1f << SHIFT;
        assert!(dedicated(&keys, 0x1943));
        assert!(!dedicated(&keys, 1));
        keys[0] = 1 << 30;
        assert!(!dedicated(&keys, 3));
    }

    #[test]
    fn deduplicates_and_releases() {
        let mut state = Buttons::default();
        let mut out = Vec::new();
        for (kind, code, value) in [
            (KEY, LEFT, 1),
            (KEY, LEFT, 1),
            (KEY, LEFT, 2),
            (KEY, LEFT + 3, 1),
            (KEY, LEFT + 1, 1),
            (0, 3, 0),
            (KEY, LEFT + 2, 1),
            (0, 0, 0),
            (KEY, LEFT + 2, 1),
        ] {
            state.event(kind, code, value, WHEEL, &mut |i| out.push(i));
        }
        state.release(&mut |i| out.push(i));
        assert!(matches!(
            &out[..],
            [
                Input::Left(true),
                Input::Right(true),
                Input::Left(false),
                Input::Right(false),
                Input::Middle(true),
                Input::Middle(false)
            ]
        ));
    }

    #[test]
    fn ignores_motion_and_duplicate_high_resolution_steps() {
        let mut state = Buttons::default();
        let mut out = Vec::new();
        let wheel = wheel_code(0x1943);
        for (code, value) in [(0, 99), (1, 33), (WHEEL, 1), (HI_RES, 120), (WHEEL, -1)] {
            state.event(REL, code, value, wheel, &mut |i| out.push(i));
        }
        for value in [30, 90, -240] {
            state.event(REL, HI_RES, value, wheel_code(1 << HI_RES), &mut |i| {
                out.push(i)
            });
        }
        assert!(matches!(
            &out[..],
            [
                Input::Wheel(1),
                Input::Wheel(-1),
                Input::Wheel(1),
                Input::Wheel(-2)
            ]
        ));
    }

    #[test]
    #[ignore = "requires physical mouse metadata in sysfs and udev"]
    fn discover_physical_mouse_metadata() {
        // This check does not open any event node.
        assert!(fs::read_dir("/sys/class/input")
            .unwrap()
            .flatten()
            .any(|e| candidate(&e.path()).is_some()));
    }
}
