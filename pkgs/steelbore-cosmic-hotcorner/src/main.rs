// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-cosmic-hotcorner — a top-left hot corner for COSMIC.
//
// COSMIC has no hot corner. This daemon puts a one-pixel, fully transparent
// layer-shell surface in the top-left corner of every output and runs
// `cosmic-workspaces` when the pointer enters it. cosmic-workspaces is a
// single-instance app whose D-Bus activation TOGGLES the overview
// (`dbus_activation` → `self.toggle()` in cosmic-workspaces-epoch), so the
// corner opens the overview and, hit again, closes it — the same command the
// panel's Workspaces button runs.
//
// The surface sits on the overlay layer with exclusive zone -1, so it is placed
// at the true corner of the output rather than below the panel's exclusive
// zone, and it stays above the panel. One pixel is enough: a pointer pushed
// into the corner is clamped onto it, which is what makes a corner easy to hit.
//
// Pointer `enter` is the only trigger. The compositor sends it once when the
// pointer arrives, and again only after a `leave`, so resting in the corner
// fires once; a short cooldown absorbs jitter across the pixel's edge.
//
// Usage: steelbore-cosmic-hotcorner [-- COMMAND [ARG...]]
// The default command is `cosmic-workspaces`.
//
// Exit status: 0 on --help/--version, 1 on error (not a Wayland session, no
// layer shell, compositor gone). The systemd unit restarts it on failure.
//
// Accessibility (Standard §18): N/A-with-rationale — the surface is invisible
// and has no interactive content; the overview it opens is COSMIC's own, and
// the same overview stays on the keyboard (Super+W) and the panel.

// Rust guideline compliant 2026-05-18

use std::os::fd::AsFd as _;
use std::process::{Child, Command, ExitCode};
use std::time::{Duration, Instant};

use anyhow::{bail, Context as _, Result};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_compositor::WlCompositor,
    wl_output::WlOutput,
    wl_pointer::{self, WlPointer},
    wl_registry::{self, WlRegistry},
    wl_seat::{self, WlSeat},
    wl_shm::{self, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle, WEnum};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The overview toggle the panel's Workspaces button runs
/// (`com.system76.CosmicWorkspaces.desktop`, `Exec=cosmic-workspaces`).
const DEFAULT_COMMAND: &str = "cosmic-workspaces";

/// Layer-shell namespace; compositors and tools see it, users never do.
const NAMESPACE: &str = "steelbore-hot-corner";

/// Edge of the corner surface, in logical pixels. The pointer is clamped onto
/// the corner pixel, so one is enough and nothing larger steals clicks from
/// the panel's banner beside it.
const CORNER_SIZE: u32 = 1;

/// Minimum time between two triggers. Long enough to absorb a pointer
/// wobbling across the pixel edge, short enough that a deliberate second
/// push (to close the overview again) is never swallowed.
const COOLDOWN: Duration = Duration::from_millis(500);

/// Bytes in one ARGB8888 pixel — the whole buffer.
const PIXEL_BYTES: i32 = 4;

/// Protocol versions bound. Each is the lowest that carries what is used:
/// compositor 4 for `damage_buffer`, seat 1 for `get_pointer` and the
/// capabilities event, output 1 because the output is only passed along,
/// shm 1, and layer shell 1 for everything set here.
const COMPOSITOR_VERSION: std::ops::RangeInclusive<u32> = 4..=4;
const SHM_VERSION: std::ops::RangeInclusive<u32> = 1..=1;
const LAYER_SHELL_VERSION: std::ops::RangeInclusive<u32> = 1..=1;
const SEAT_VERSION: std::ops::RangeInclusive<u32> = 1..=1;
const OUTPUT_VERSION: u32 = 1;

/// One output's corner.
#[derive(Debug)]
struct Corner {
    /// The registry name of the output, to match `global_remove`.
    global: u32,
    output: WlOutput,
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
}

impl Corner {
    fn destroy(&self) {
        self.layer.destroy();
        self.surface.destroy();
        if self.output.version() >= 3 {
            self.output.release();
        }
    }
}

#[derive(Debug)]
struct App {
    compositor: WlCompositor,
    layer_shell: ZwlrLayerShellV1,
    /// One transparent pixel, attached to every corner surface. shm buffers
    /// may back several surfaces; nothing ever writes to it after creation.
    buffer: WlBuffer,
    corners: Vec<Corner>,
    pointer: Option<WlPointer>,
    command: Vec<String>,
    last_fire: Option<Instant>,
    /// Spawned commands not yet reaped.
    children: Vec<Child>,
}

impl App {
    fn add_corner(&mut self, global: u32, output: WlOutput, qh: &QueueHandle<Self>) {
        let surface = self.compositor.create_surface(qh, ());
        let layer = self.layer_shell.get_layer_surface(
            &surface,
            Some(&output),
            Layer::Overlay,
            NAMESPACE.to_owned(),
            qh,
            (),
        );
        layer.set_size(CORNER_SIZE, CORNER_SIZE);
        layer.set_anchor(Anchor::Top | Anchor::Left);
        // -1: ignore every other surface's exclusive zone (the panel's), so
        // the pixel is the output's real corner.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        // The first commit carries no buffer; the compositor answers with a
        // configure, and the buffer goes on after the ack.
        surface.commit();
        self.corners.push(Corner {
            global,
            output,
            surface,
            layer,
        });
    }

    fn remove_corner(&mut self, global: u32) {
        self.corners.retain(|corner| {
            if corner.global == global {
                corner.destroy();
                false
            } else {
                true
            }
        });
    }

    fn reap(&mut self) {
        self.children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
    }

    fn fire(&mut self) {
        self.reap();
        let now = Instant::now();
        if self
            .last_fire
            .is_some_and(|last| now.duration_since(last) < COOLDOWN)
        {
            return;
        }
        self.last_fire = Some(now);
        let (program, args) = self
            .command
            .split_first()
            .expect("command is checked non-empty at startup");
        match Command::new(program).args(args).spawn() {
            Ok(child) => self.children.push(child),
            Err(err) => eprintln!("steelbore-cosmic-hotcorner: cannot run {program}: {err}"),
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for App {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name, interface, ..
            } if interface == WlOutput::interface().name => {
                let output = registry.bind::<WlOutput, _, _>(name, OUTPUT_VERSION, qh, ());
                state.add_corner(name, output, qh);
            }
            wl_registry::Event::GlobalRemove { name } => state.remove_corner(name),
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for App {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        &(): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                if let Some(corner) = state.corners.iter().find(|c| &c.layer == layer) {
                    corner.surface.attach(Some(&state.buffer), 0, 0);
                    corner.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
                    corner.surface.commit();
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                // The compositor dropped the surface (its output went away).
                // Its global_remove, if any, then finds nothing to do.
                if let Some(global) = state
                    .corners
                    .iter()
                    .find(|c| &c.layer == layer)
                    .map(|c| c.global)
                {
                    state.remove_corner(global);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for App {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        &(): &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            let has_pointer = caps.contains(wl_seat::Capability::Pointer);
            match (has_pointer, state.pointer.is_some()) {
                (true, false) => state.pointer = Some(seat.get_pointer(qh, ())),
                (false, true) => {
                    if let Some(pointer) = state.pointer.take() {
                        if pointer.version() >= 3 {
                            pointer.release();
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for App {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        &(): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Enter { surface, .. } = event {
            if state.corners.iter().any(|c| c.surface == surface) {
                state.fire();
            }
        }
    }
}

/// Proxies whose events carry nothing this daemon uses.
macro_rules! ignore_events {
    ($($proxy:ty),* $(,)?) => {$(
        impl Dispatch<$proxy, ()> for App {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}

ignore_events!(
    WlCompositor,
    WlSurface,
    WlShm,
    WlShmPool,
    WlBuffer,
    WlOutput,
    ZwlrLayerShellV1,
);

/// A 1×1 transparent ARGB8888 buffer in anonymous shared memory.
fn transparent_pixel(shm: &WlShm, qh: &QueueHandle<App>) -> Result<WlBuffer> {
    let fd = rustix::fs::memfd_create(NAMESPACE, rustix::fs::MemfdFlags::CLOEXEC)
        .context("memfd_create")?;
    // ftruncate zero-fills: every byte 0 is a fully transparent pixel.
    rustix::fs::ftruncate(&fd, PIXEL_BYTES.unsigned_abs().into()).context("ftruncate")?;
    let pool = shm.create_pool(fd.as_fd(), PIXEL_BYTES, qh, ());
    let buffer = pool.create_buffer(0, 1, 1, PIXEL_BYTES, wl_shm::Format::Argb8888, qh, ());
    // The buffer keeps the pool's memory alive; the pool object is not needed.
    pool.destroy();
    Ok(buffer)
}

enum Cli {
    Run(Vec<String>),
    Exit(ExitCode),
}

fn parse_args() -> Cli {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None => Cli::Run(vec![DEFAULT_COMMAND.to_owned()]),
        Some("-h" | "--help") => {
            println!(
                "steelbore-cosmic-hotcorner {VERSION}\n\
                 Top-left hot corner for COSMIC.\n\n\
                 Usage: steelbore-cosmic-hotcorner [-- COMMAND [ARG...]]\n\n\
                 Runs COMMAND (default: {DEFAULT_COMMAND}, which toggles the\n\
                 workspace overview) when the pointer enters the top-left pixel\n\
                 of any output."
            );
            Cli::Exit(ExitCode::SUCCESS)
        }
        Some("-V" | "--version") => {
            println!("steelbore-cosmic-hotcorner {VERSION}");
            Cli::Exit(ExitCode::SUCCESS)
        }
        Some("--") => {
            let command: Vec<String> = args.collect();
            if command.is_empty() {
                eprintln!("steelbore-cosmic-hotcorner: error: `--` needs a command after it");
                Cli::Exit(ExitCode::from(2))
            } else {
                Cli::Run(command)
            }
        }
        Some(other) => {
            eprintln!(
                "steelbore-cosmic-hotcorner: error: unexpected argument {other:?} (see --help)"
            );
            Cli::Exit(ExitCode::from(2))
        }
    }
}

fn run(command: Vec<String>) -> Result<()> {
    let conn = Connection::connect_to_env().context("not a Wayland session")?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn).context("Wayland registry")?;
    let qh = queue.handle();

    let compositor: WlCompositor = globals
        .bind(&qh, COMPOSITOR_VERSION, ())
        .context("wl_compositor version 4")?;
    let shm: WlShm = globals.bind(&qh, SHM_VERSION, ()).context("wl_shm")?;
    let layer_shell: ZwlrLayerShellV1 = globals
        .bind(&qh, LAYER_SHELL_VERSION, ())
        .context("zwlr_layer_shell_v1 (the compositor has no layer shell)")?;
    let _seat: WlSeat = globals.bind(&qh, SEAT_VERSION, ()).context("wl_seat")?;
    let buffer = transparent_pixel(&shm, &qh)?;

    let mut app = App {
        compositor,
        layer_shell,
        buffer,
        corners: Vec::new(),
        pointer: None,
        command,
        last_fire: None,
        children: Vec::new(),
    };

    // Outputs present at startup; later ones arrive as registry events.
    let outputs: Vec<_> = globals.contents().with_list(|list| {
        list.iter()
            .filter(|g| g.interface == WlOutput::interface().name)
            .map(|g| g.name)
            .collect()
    });
    if outputs.is_empty() {
        bail!("the compositor announced no outputs");
    }
    for name in outputs {
        let output = globals
            .registry()
            .bind::<WlOutput, _, _>(name, OUTPUT_VERSION, &qh, ());
        app.add_corner(name, output, &qh);
    }

    loop {
        queue
            .blocking_dispatch(&mut app)
            .context("lost the compositor")?;
        app.reap();
    }
}

fn main() -> ExitCode {
    match parse_args() {
        Cli::Exit(code) => code,
        Cli::Run(command) => match run(command) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("steelbore-cosmic-hotcorner: error: {err:#}");
                ExitCode::FAILURE
            }
        },
    }
}
