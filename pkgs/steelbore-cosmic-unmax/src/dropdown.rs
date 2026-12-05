// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-cosmic-dropdown — hide or show one window by app id, under the
// COSMIC compositor. The COSMIC half of Bravais's drop-down terminal
// (modules/desktops/dropdown-terminal.nix): Super+` runs `steelbore-dropdown`,
// which calls this, and starts the terminal itself when this reports none.
//
// COSMIC has no scratchpad and no command to hide a window, but
// `zcosmic_toplevel_manager_v1` lets a client minimize, unminimize, activate
// and pin (sticky) a toplevel. That is the whole toggle:
//
//   focused (activated, not minimized)  →  unpin, minimize
//   anything else                       →  unminimize, pin (sticky), activate
//
// Sticky is what brings it to the current workspace: a sticky window shows on
// every workspace of its output, and cosmic-comp floats a tiled window when it
// makes it sticky (`Shell::toggle_sticky`), so auto-tiling never pulls the
// terminal into the layout. Unminimize comes first because cosmic-comp's
// `activate` only finds mapped windows, and a minimized one is unmapped.
//
// What the protocol cannot do is place or size the window; COSMIC decides
// where a floating window opens. The size comes from WezTerm's command line.
//
// A one-shot client: bind, enumerate, act, flush, exit. One roundtrip
// delivers every toplevel and its app id; the match then gets a cosmic handle,
// whose state cosmic-comp sends on its next refresh rather than in reply to
// the request — so the client keeps dispatching until it arrives (1 s at
// most, then it acts as though the window were shown and unfocused).
//
// Exit status: 0 acted, 3 no such window (the caller starts one), 2 bad
// arguments, 1 error — including "not a COSMIC session", where the caller
// must not start a terminal it could never hide.
//
// Accessibility (Standard §18): N/A-with-rationale — no interactive surface;
// output is one plain-text line on stderr, only on error.

#[path = "protocol.rs"]
mod protocol;

use std::collections::HashMap;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use wayland_client::backend::ObjectId;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy as _, QueueHandle};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};

use protocol::info::{
    zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1},
    zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1,
};
use protocol::management::zcosmic_toplevel_manager_v1::{self, ZcosmicToplevelManagerV1};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the client does with the window it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Hide it when it has focus, show it otherwise.
    Toggle,
    /// Show it, never hide it: the launcher's first call on a new window.
    Show,
    /// Change nothing; print its state.
    Status,
}

/// Exit status when no window carries the app id.
const EXIT_ABSENT: u8 = 3;

/// `set_sticky` arrived in `zcosmic_toplevel_manager_v1` version 3; the
/// vendored XML (and cosmic-comp) go to 4. Anything from 1 still toggles,
/// just without following the user to another workspace.
const MANAGER_VERSIONS: std::ops::RangeInclusive<u32> = 1..=4;
/// `get_cosmic_toplevel` needs version 2 (see steelbore-cosmic-unmax).
const INFO_VERSION: u32 = 2;
const LIST_VERSION: u32 = 1;
const SEAT_VERSION: u32 = 1;

/// `zcosmic_toplevel_handle_v1.state` wire values
/// (cosmic-toplevel-info-unstable-v1.xml).
const STATE_MINIMIZED: u32 = 1;
const STATE_ACTIVATED: u32 = 2;
const STATE_STICKY: u32 = 4;

/// How long to wait for cosmic-comp to send the window's state.
const STATE_WAIT: Duration = Duration::from_secs(1);
const STATE_POLL: Duration = Duration::from_millis(10);

#[derive(Debug, Default)]
struct App {
    /// Every toplevel the compositor announced.
    toplevels: Vec<ExtForeignToplevelHandleV1>,
    /// ext handle → app id.
    app_ids: HashMap<ObjectId, String>,
    /// The matched window's states, once cosmic-comp has sent them.
    states: Option<Vec<u32>>,
}

fn decode_states(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

impl Dispatch<WlRegistry, GlobalListContents> for App {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for App {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Only passed to `activate`; its capabilities and name are not needed.
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: <ExtForeignToplevelListV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            state.toplevels.push(toplevel);
        }
    }

    wayland_client::event_created_child!(App, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for App {
    fn event(
        state: &mut Self,
        proxy: &ExtForeignToplevelHandleV1,
        event: <ExtForeignToplevelHandleV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_handle_v1::Event::AppId { app_id } = event {
            state.app_ids.insert(proxy.id(), app_id);
        }
    }
}

impl Dispatch<ZcosmicToplevelInfoV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ZcosmicToplevelInfoV1,
        _: <ZcosmicToplevelInfoV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZcosmicToplevelHandleV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &ZcosmicToplevelHandleV1,
        event: <ZcosmicToplevelHandleV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Only the matched window has a cosmic handle.
        if let zcosmic_toplevel_handle_v1::Event::State { state: states } = event {
            state.states = Some(decode_states(&states));
        }
    }
}

impl Dispatch<ZcosmicToplevelManagerV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ZcosmicToplevelManagerV1,
        _: <ZcosmicToplevelManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // `capabilities` is advisory and incomplete: cosmic-comp handles
        // set_sticky without listing it, so the manager version decides.
    }
}

fn usage() {
    println!(
        "steelbore-cosmic-dropdown {VERSION}
Hide or show the window with the given app id, under COSMIC.

Usage: steelbore-cosmic-dropdown [--show | --status] <APP_ID>

Minimizes the window when it has focus; otherwise unminimizes it, pins it to
every workspace (which also floats it) and focuses it. --show only ever
shows it. --status changes nothing and prints the window's state:
minimized, focused or shown, plus \" sticky\" when it is pinned.

Exit status: 0 done, 3 no window has that app id, 2 bad arguments, 1 error
(including a session that is not COSMIC)."
    );
}

fn run(app_id: &str, mode: Mode) -> Result<bool> {
    let conn = Connection::connect_to_env().context("no Wayland display")?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn)?;
    let qh = queue.handle();

    let manager: ZcosmicToplevelManagerV1 = globals
        .bind(&qh, MANAGER_VERSIONS, ())
        .context("zcosmic_toplevel_manager_v1 not advertised — not a COSMIC session")?;
    let info: ZcosmicToplevelInfoV1 = globals
        .bind(&qh, INFO_VERSION..=INFO_VERSION, ())
        .context("zcosmic_toplevel_info_v1 not advertised — not a COSMIC session")?;
    let _list: ExtForeignToplevelListV1 = globals
        .bind(&qh, LIST_VERSION..=LIST_VERSION, ())
        .context("ext_foreign_toplevel_list_v1 not advertised")?;
    let seat: WlSeat = globals
        .bind(&qh, SEAT_VERSION..=SEAT_VERSION, ())
        .context("wl_seat not advertised")?;

    let mut app = App::default();
    queue.roundtrip(&mut app).context("Wayland roundtrip failed")?;

    let Some(toplevel) = app
        .toplevels
        .iter()
        .find(|t| app.app_ids.get(&t.id()).map(String::as_str) == Some(app_id))
        .cloned()
    else {
        return Ok(false);
    };
    let handle: ZcosmicToplevelHandleV1 = info.get_cosmic_toplevel(&toplevel, &qh, ());
    let deadline = Instant::now() + STATE_WAIT;
    while app.states.is_none() && Instant::now() < deadline {
        queue.roundtrip(&mut app).context("Wayland roundtrip failed")?;
        if app.states.is_none() {
            std::thread::sleep(STATE_POLL);
        }
    }
    let states = app.states.clone().unwrap_or_default();
    let minimized = states.contains(&STATE_MINIMIZED);
    let focused = states.contains(&STATE_ACTIVATED) && !minimized;

    if mode == Mode::Status {
        let shown = if minimized {
            "minimized"
        } else if focused {
            "focused"
        } else {
            "shown"
        };
        let sticky = if states.contains(&STATE_STICKY) { " sticky" } else { "" };
        println!("{shown}{sticky}");
        return Ok(true);
    }
    let can_stick = manager.version() >= 3;
    let sticky = states.contains(&STATE_STICKY);
    if focused && mode == Mode::Toggle {
        // cosmic-comp minimizes a sticky window without flagging it
        // minimized, so it would go on reporting itself shown. Unpinned
        // first, it minimizes from the current workspace like any other.
        if can_stick && sticky {
            manager.unset_sticky(&handle);
        }
        manager.set_minimized(&handle);
    } else {
        // Sent even when the state says otherwise: it is a no-op on a
        // mapped window, and it recovers one hidden by that same bug.
        manager.unset_minimized(&handle);
        if can_stick && !sticky {
            manager.set_sticky(&handle);
        }
        manager.activate(&handle, &seat);
    }
    // Requests are processed in order; a roundtrip makes sure they all
    // reached the compositor before the connection closes.
    queue.roundtrip(&mut app).context("Wayland roundtrip failed")?;
    Ok(true)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(String::as_str) {
        Some("--status") => Mode::Status,
        Some("--show") => Mode::Show,
        _ => Mode::Toggle,
    };
    if mode != Mode::Toggle {
        args.remove(0);
    }
    let mut args = args.into_iter();
    let app_id = match (args.next(), args.next()) {
        (Some(a), None) if a == "-h" || a == "--help" => {
            usage();
            return ExitCode::SUCCESS;
        }
        (Some(a), None) if a == "-V" || a == "--version" => {
            println!("steelbore-cosmic-dropdown {VERSION}");
            return ExitCode::SUCCESS;
        }
        (Some(a), None) if !a.starts_with('-') => a,
        _ => {
            eprintln!("steelbore-cosmic-dropdown: expected one APP_ID — try --help");
            return ExitCode::from(2);
        }
    };
    match run(&app_id, mode) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(EXIT_ABSENT),
        Err(err) => {
            eprintln!("steelbore-cosmic-dropdown: {err:#}");
            ExitCode::FAILURE
        }
    }
}
