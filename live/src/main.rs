//! One transparent, non-interactive Wayland overlay per active connector.
//! Move a synchronised child, never resize a desktop-sized buffer or ask the
//! compositor to rearrange other layer surfaces on each mouse event.
mod behavior;
mod drm;
mod mouse;
mod roles;
mod signature;
mod trails;
use behavior::Behavior;
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Write},
    os::fd::{AsFd, AsRawFd, FromRawFd},
    time::Instant,
};
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool,
        wl_subcompositor, wl_subsurface, wl_surface,
    },
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1, zxdg_output_v1};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Buffer = wl_buffer::WlBuffer;
const CELL: i32 = 128;
const MOTION_ROWS: usize = 44;
const EVENT_BASE: usize = MOTION_ROWS * 8;
const LEN: i32 = CELL * CELL * 4;

struct Overlay {
    root: wl_surface::WlSurface,
    layer: layer::ZwlrLayerSurfaceV1,
    child: wl_surface::WlSurface,
    sub: wl_subsurface::WlSubsurface,
    port: wp_viewport::WpViewport,
    ready: bool,
    last: Option<(i32, i32, usize)>,
}
impl Overlay {
    fn draw(&mut self, stamp: Option<(i32, i32, usize)>, buffers: &[Buffer]) {
        if !self.ready || stamp == self.last {
            return;
        }
        if let Some((x, y, frame)) = stamp {
            self.sub.set_position(x, y);
            if self.last.map(|v| v.2) != Some(frame) {
                self.child.attach(Some(&buffers[frame]), 0, 0);
                self.child.damage_buffer(0, 0, CELL, CELL);
                self.child.commit();
            }
        } else {
            self.child.attach(None, 0, 0);
            self.child.commit();
        }
        self.root.commit();
        self.last = stamp;
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        self.port.destroy();
        self.sub.destroy();
        self.child.destroy();
        self.layer.destroy();
        self.root.destroy();
    }
}
struct Monitor {
    output: wl_output::WlOutput,
    name: String,
    scale: i32,
    logical: Option<(i32, i32)>,
    xdg: Option<zxdg_output_v1::ZxdgOutputV1>,
    overlay: Option<Overlay>,
}
impl Monitor {
    fn map(&self, pos: &drm::Position) -> (i32, i32, i32, i32) {
        let (w, h) = self.logical.unwrap_or((
            pos.width as i32 / self.scale,
            pos.height as i32 / self.scale,
        ));
        let x = (pos.x as f64 * w as f64 / pos.width.max(1) as f64).round() as i32;
        let y = (pos.y as f64 * h as f64 / pos.height.max(1) as f64).round() as i32;
        (x, y, w, h)
    }
}
#[derive(Default)]
struct Desktop {
    compositor: Option<wl_compositor::WlCompositor>,
    sub: Option<wl_subcompositor::WlSubcompositor>,
    layers: Option<shell::ZwlrLayerShellV1>,
    vp: Option<wp_viewporter::WpViewporter>,
    xdg: Option<zxdg_output_manager_v1::ZxdgOutputManagerV1>,
    shm: Option<wl_shm::WlShm>,
    buffers: Vec<Buffer>,
    outputs: HashMap<u32, Monitor>,
    detector: roles::Detector,
}
impl Desktop {
    fn bind_outputs(&mut self, qh: &QueueHandle<Self>, side: i32) -> Result<()> {
        for (&id, o) in self.outputs.iter_mut() {
            if o.xdg.is_none() {
                if let Some(xdg) = &self.xdg {
                    o.xdg = Some(xdg.get_xdg_output(&o.output, qh, id))
                }
            }
            if o.overlay.is_some() {
                continue;
            }
            let comp = self.compositor.as_ref().ok_or("wl_compositor missing")?;
            let root = comp.create_surface(qh, ());
            let child = comp.create_surface(qh, ());
            let empty = comp.create_region(qh, ());
            root.set_input_region(Some(&empty));
            child.set_input_region(Some(&empty));
            empty.destroy();
            let layer = self
                .layers
                .as_ref()
                .ok_or("layer-shell missing")?
                .get_layer_surface(
                    &root,
                    Some(&o.output),
                    shell::Layer::Overlay,
                    "pawsprint-live".into(),
                    qh,
                    id,
                );
            layer.set_size(1, 1);
            layer.set_anchor(layer::Anchor::Top | layer::Anchor::Left);
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(layer::KeyboardInteractivity::None);
            let sub = self
                .sub
                .as_ref()
                .ok_or("wl_subcompositor missing")?
                .get_subsurface(&child, &root, qh, ());
            let port = self
                .vp
                .as_ref()
                .ok_or("viewporter missing")?
                .get_viewport(&child, qh, ());
            port.set_destination(side, side);
            root.commit();
            o.overlay = Some(Overlay {
                root,
                child,
                port,
                layer,
                sub,
                ready: false,
                last: None,
            });
        }
        Ok(())
    }
    fn load(&mut self, qh: &QueueHandle<Self>) -> Result<()> {
        // Animated roles have eight frames each, all other roles share a
        // single allocation per row. Store only the frames actually used.
        let fd = unsafe { libc::memfd_create(c"pawsprint".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error().into());
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        let mut row = vec![0u8; LEN as usize];
        let mut offsets = Vec::new();
        let mut cursor = 0;
        for (name, rows) in [("cats.png", MOTION_ROWS), ("events.png", 26)] {
            let filename = std::env::current_exe()?.with_file_name(name);
            let mut png = png::Decoder::new(File::open(filename)?).read_info()?;
            let mut data = vec![0; png.output_buffer_size()];
            let info = png.next_frame(&mut data)?;
            if (info.width, info.height, info.color_type, info.bit_depth)
                != (
                    1024,
                    rows as u32 * 128,
                    png::ColorType::Rgba,
                    png::BitDepth::Eight,
                )
            {
                return Err("invalid cat atlas".into());
            }
            for tile in 0..rows * 8 {
                if rows == 26 && !matches!(tile / 8, 4 | 5) && tile % 8 != 0 {
                    offsets.push(cursor - LEN);
                    continue;
                }
                offsets.push(cursor);
                cursor += LEN;
                for y in 0..128 {
                    let start = ((tile / 8 * 128 + y) * 1024 + tile % 8 * 128) * 4;
                    let line = &mut row[y * 512..(y + 1) * 512];
                    for (b, p) in line.chunks_exact_mut(4).zip(data[start..].chunks_exact(4)) {
                        let premul = |v: u8| ((v as u16 * p[3] as u16 + 127) / 255) as u8;
                        b.copy_from_slice(&[premul(p[2]), premul(p[1]), premul(p[0]), p[3]]);
                    }
                }
                file.write_all(&row)?;
            }
        }
        file.write_all(&[0; 4])?;
        let pool = self.shm.as_ref().ok_or("wl_shm missing")?.create_pool(
            file.as_fd(),
            cursor + 4,
            qh,
            (),
        );
        for offset in offsets {
            self.buffers.push(pool.create_buffer(
                offset,
                CELL,
                CELL,
                CELL * 4,
                wl_shm::Format::Argb8888,
                qh,
                (),
            ));
        }
        self.buffers
            .push(pool.create_buffer(cursor, 1, 1, 4, wl_shm::Format::Argb8888, qh, ()));
        pool.destroy();
        Ok(())
    }
}
impl Dispatch<wl_registry::WlRegistry, ()> for Desktop {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        match e {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" if version >= 4 => s.compositor = Some(r.bind(name, 4, q, ())),
                "wl_subcompositor" => s.sub = Some(r.bind(name, 1, q, ())),
                "wp_viewporter" => s.vp = Some(r.bind(name, 1, q, ())),
                "zwlr_layer_shell_v1" => s.layers = Some(r.bind(name, version.min(4), q, ())),
                "zxdg_output_manager_v1" => s.xdg = Some(r.bind(name, version.min(3), q, ())),
                "wl_shm" => s.shm = Some(r.bind(name, 1, q, ())),
                "zwlr_screencopy_manager_v1"
                    if std::env::var("PAWSPRINT_EVENTS").as_deref() != Ok("0") =>
                {
                    s.detector.manager = Some(r.bind(name, 1, q, ()));
                    s.detector.offset = signature::offset(roles::cursor_size());
                }
                "wl_output" => {
                    let output = r.bind(name, version.min(4), q, name);
                    s.outputs.insert(
                        name,
                        Monitor {
                            output,
                            name: String::new(),
                            logical: None,
                            scale: 1,
                            xdg: None,
                            overlay: None,
                        },
                    );
                }
                _ => (),
            },
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(o) = s.outputs.remove(&name) {
                    if let Some(x) = o.xdg {
                        x.destroy()
                    }
                }
            }
            _ => (),
        }
    }
}
impl Dispatch<wl_output::WlOutput, u32> for Desktop {
    fn event(
        s: &mut Self,
        _: &wl_output::WlOutput,
        e: wl_output::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(o) = s.outputs.get_mut(id) {
            match e {
                wl_output::Event::Name { name } => o.name = name,
                wl_output::Event::Scale { factor } => o.scale = factor.max(1),
                _ => (),
            }
        }
    }
}
impl Dispatch<zxdg_output_v1::ZxdgOutputV1, u32> for Desktop {
    fn event(
        s: &mut Self,
        _: &zxdg_output_v1::ZxdgOutputV1,
        e: zxdg_output_v1::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(o) = s.outputs.get_mut(id) {
            match e {
                zxdg_output_v1::Event::Name { name } => o.name = name,
                zxdg_output_v1::Event::LogicalSize { width, height } => {
                    o.logical = Some((width, height))
                }
                _ => (),
            }
        }
    }
}
impl Dispatch<layer::ZwlrLayerSurfaceV1, u32> for Desktop {
    fn event(
        s: &mut Self,
        l: &layer::ZwlrLayerSurfaceV1,
        e: layer::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(o) = s.outputs.get_mut(id) {
            match e {
                layer::Event::Configure { serial, .. } => {
                    l.ack_configure(serial);
                    if let Some(overlay) = &mut o.overlay {
                        if !overlay.ready {
                            overlay
                                .root
                                .attach(Some(&s.buffers[EVENT_BASE + 26 * 8]), 0, 0);
                            overlay.root.damage_buffer(0, 0, 1, 1);
                            overlay.root.commit();
                            overlay.ready = true;
                        }
                    }
                }
                layer::Event::Closed => {
                    o.overlay = None;
                }
                _ => (),
            }
        }
    }
}
delegate_noop!(Desktop: ignore shell::ZwlrLayerShellV1);
delegate_noop!(Desktop: ignore wl_compositor::WlCompositor);
delegate_noop!(Desktop: ignore wl_subcompositor::WlSubcompositor);
delegate_noop!(Desktop: ignore wl_subsurface::WlSubsurface);
delegate_noop!(Desktop: ignore wl_surface::WlSurface);
delegate_noop!(Desktop: ignore wl_shm::WlShm);
delegate_noop!(Desktop: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Desktop: ignore wl_buffer::WlBuffer);
delegate_noop!(Desktop: ignore wl_region::WlRegion);
delegate_noop!(Desktop: ignore wp_viewporter::WpViewporter);
delegate_noop!(Desktop: ignore wp_viewport::WpViewport);
delegate_noop!(Desktop: ignore zxdg_output_manager_v1::ZxdgOutputManagerV1);

fn edge(v: i32, max: i32, side: i32, flipped: &mut bool) -> i32 {
    let far = (max - side).max(0);
    // A single pixel of hand tremor at the edge must not swap sides repeatedly.
    if v + 10 > far {
        *flipped = true;
    } else if v + 28 <= far || v < side + 4 {
        *flipped = false;
    }
    (if *flipped { v - side - 4 } else { v + 10 }).clamp(0, far)
}
#[test]
fn edge_avoids_repeated_switches() {
    let mut flipped = false;
    assert_eq!(edge(918, 1000, 72, &mut flipped), 928);
    assert_eq!(edge(919, 1000, 72, &mut flipped), 843);
    assert_eq!(edge(918, 1000, 72, &mut flipped), 842);
    assert_eq!(edge(900, 1000, 72, &mut flipped), 910);
}
fn main() -> Result<()> {
    let mut mouse = drm::Tracker::new()?;
    let mut buttons = mouse::Mouse::new();
    eprintln!(
        "PawSprint: {} dedicated mouse interfaces for button reactions",
        buttons.count()
    );
    let conn = Connection::connect_to_env()?;
    let mut queue = conn.new_event_queue::<Desktop>();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let mut state = Desktop::default();
    queue.roundtrip(&mut state)?;
    state.load(&qh)?;
    let side = std::env::var("PAWSPRINT_SIZE")
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(72)
        .clamp(40, 160);
    state.bind_outputs(&qh, side)?;
    queue.roundtrip(&mut state)?;
    let start = Instant::now();
    let mut behavior = Behavior::new();
    let mut active = None;
    let mut flipped = (false, false);
    let mut announced = false;
    loop {
        queue.dispatch_pending(&mut state)?;
        state.bind_outputs(&qh, side)?;
        let now = start.elapsed().as_millis() as u64;
        let pos = mouse.sample();
        let mut found = None;
        for (&id, monitor) in &mut state.outputs {
            let stamp = if let Some(p) = pos.as_ref().filter(|p| p.output == monitor.name) {
                let (x, y, w, h) = monitor.map(p);
                if active != Some(id) {
                    behavior = Behavior::new();
                    flipped = (false, false);
                    state.detector.reset();
                }
                found = Some(id);
                buttons.poll(now, |event| behavior.input(now, x as f32, y as f32, event));
                let (row, col) = behavior.update(now, x as f32, y as f32);
                let idle = behavior.idle_ms(now);
                if w == p.width as i32 && h == p.height as i32 {
                    state.detector.check(now, &qh, &monitor.output, id, p, idle);
                } else {
                    state.detector.reset();
                }

                let reaction = state.detector.role(now, idle, row).filter(|_| {
                    state.detector.busy()
                        || (!behavior.interacting(now) && !(33..=39).contains(&row))
                });
                let (x, y) = if reaction.is_some() {
                    (x as f32, y as f32)
                } else {
                    behavior.position()
                };
                let (x, y) = (x.round() as i32, y.round() as i32);
                Some((
                    edge(x, w, side, &mut flipped.0),
                    edge(y, h, side, &mut flipped.1),
                    reaction.unwrap_or(row * 8 + col),
                ))
            } else {
                None
            };
            if let Some(overlay) = &mut monitor.overlay {
                overlay.draw(stamp, &state.buffers);
                if !announced && overlay.last.is_some() {
                    eprintln!("PawSprint: live overlay mapped, hardware pointer available");
                    announced = true;
                }
            }
        }
        if found.is_none() {
            // Never replay clicks from a hidden cursor or powered-off display.
            buttons.poll(now, |_| {});
        }
        if active.is_some() && found.is_none() {
            state.detector.reset();
        }
        active = found;
        queue.flush()?;
        let wait = if active.is_none() {
            70
        } else {
            behavior.tick_ms(now)
        };
        if let Some(guard) = queue.prepare_read() {
            let mut pfd = libc::pollfd {
                fd: queue.as_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let n = unsafe { libc::poll(&mut pfd, 1, wait) };
            if n > 0 {
                guard.read()?;
            } else if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return Err(io::Error::last_os_error().into());
            }
        }
    }
}
