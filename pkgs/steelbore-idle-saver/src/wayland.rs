// SPDX-License-Identifier: GPL-3.0-or-later
// Rust guideline compliant 2026-05-18

//! The `ext-idle-notify-v1` backend, for `KWin` (Plasma) and cosmic-comp.
//!
//! The notification is requested with `get_idle_notification`, the version 1
//! request, whose idle time honors the compositor's idle inhibitors (a video
//! player holding `zwp_idle_inhibit`). Version 2's
//! `get_input_idle_notification` ignores them, which would start the saver
//! over a playing film.

use anyhow::{Context, Result};
use wayland_client::globals::{registry_queue_init, BindError, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

use std::rc::Rc;

use crate::saver::Saver;

/// Whether the backend ran, or why it could not.
#[derive(Debug)]
pub enum Outcome {
    /// The session has no usable `ext-idle-notify-v1`; the reason is logged.
    Unavailable(String),
}

/// Event-loop state: the saver and the session bus for the pre-start checks.
/// It owns its data (an `Rc`, not a borrow) because wayland-client's
/// `QueueHandle` requires a `'static` state type.
struct State {
    /// The script to run on idle and resume.
    saver: Rc<Saver>,
    /// The session bus, when there is one.
    bus: Option<zbus::blocking::Connection>,
}

/// Runs until the connection fails. Returns `Ok(Unavailable)` at once when
/// the session is not Wayland or its compositor lacks the protocol.
pub fn run(timeout_ms: u32, saver: Rc<Saver>) -> Result<Outcome> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Ok(Outcome::Unavailable("WAYLAND_DISPLAY is not set".into()));
    }
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            return Ok(Outcome::Unavailable(format!(
                "cannot connect to Wayland: {error}"
            )))
        }
    };
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).context("reading the Wayland registry")?;
    let qh = queue.handle();
    let notifier: ExtIdleNotifierV1 = match globals.bind(&qh, 1..=1, ()) {
        Ok(notifier) => notifier,
        Err(BindError::NotPresent | BindError::UnsupportedVersion) => {
            return Ok(Outcome::Unavailable(
                "the compositor has no ext_idle_notifier_v1".into(),
            ))
        }
    };
    let seat: WlSeat = match globals.bind(&qh, 1..=1, ()) {
        Ok(seat) => seat,
        Err(_) => return Ok(Outcome::Unavailable("the compositor has no wl_seat".into())),
    };
    let _notification = notifier.get_idle_notification(timeout_ms, &seat, &qh, ());

    let mut state = State {
        saver,
        bus: zbus::blocking::Connection::session().ok(),
    };
    eprintln!("watching ext-idle-notify-v1 ({timeout_ms} ms)");
    loop {
        queue
            .blocking_dispatch(&mut state)
            .context("Wayland connection lost")?;
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.saver.idle(state.bus.as_ref()),
            ext_idle_notification_v1::Event::Resumed => state.saver.resumed(),
            _ => {}
        }
    }
}

/// The registry, seat and notifier send nothing this daemon needs.
macro_rules! ignore_events {
    ($($proxy:ty => $data:ty),* $(,)?) => {$(
        impl Dispatch<$proxy, $data> for State {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as wayland_client::Proxy>::Event,
                _: &$data,
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}

ignore_events!(
    WlRegistry => GlobalListContents,
    WlSeat => (),
    ExtIdleNotifierV1 => (),
);
