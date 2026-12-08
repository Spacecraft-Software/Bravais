// SPDX-License-Identifier: GPL-3.0-or-later
// Rust guideline compliant 2026-05-18

//! The GNOME backend: Mutter's `org.gnome.Mutter.IdleMonitor` on the
//! session bus. Mutter implements no `ext-idle-notify-v1`, so this is the
//! only idle source GNOME offers a client, on Wayland and X11 alike.
//!
//! An idle watch is persistent: Mutter fires it every time the idle time
//! crosses its interval. A user-active watch is one-shot, so one is added
//! after each idle.

use anyhow::{Context, Result};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::names::BusName;
use zbus::MatchRule;

use crate::saver::Saver;

/// Mutter's idle monitor: bus name, object path and interface.
const NAME: &str = "org.gnome.Mutter.IdleMonitor";
/// The core monitor, which covers every input device.
const PATH: &str = "/org/gnome/Mutter/IdleMonitor/Core";
/// Interface of the methods and the `WatchFired` signal.
const INTERFACE: &str = "org.gnome.Mutter.IdleMonitor";

/// Whether the backend ran, or why it could not.
#[derive(Debug)]
pub enum Outcome {
    /// GNOME's idle monitor is absent; the reason is logged.
    Unavailable(String),
}

/// Runs until the bus connection fails. Returns `Ok(Unavailable)` at once
/// when there is no session bus or nothing owns Mutter's idle monitor.
pub fn run(timeout_ms: u32, saver: &Saver) -> Result<Outcome> {
    let Ok(bus) = Connection::session() else {
        return Ok(Outcome::Unavailable("no session bus".into()));
    };
    let owned = zbus::blocking::fdo::DBusProxy::new(&bus)
        .ok()
        .zip(BusName::try_from(NAME).ok())
        .and_then(|(dbus, name)| dbus.name_has_owner(name).ok())
        .unwrap_or(false);
    if !owned {
        return Ok(Outcome::Unavailable(format!("nothing owns {NAME}")));
    }

    // Subscribe before adding the watch, so a short timeout cannot fire
    // before anyone listens.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(INTERFACE)?
        .path(PATH)?
        .member("WatchFired")?
        .build();
    let signals =
        MessageIterator::for_match_rule(rule, &bus, None).context("subscribing to WatchFired")?;

    let idle_id = add_watch(&bus, "AddIdleWatch", &(u64::from(timeout_ms),))?;
    let mut active_id = None;
    eprintln!("watching {NAME} ({timeout_ms} ms)");

    for message in signals {
        let message = message.context("session bus connection lost")?;
        let Ok(id) = message.body().deserialize::<u32>() else {
            continue;
        };
        if id == idle_id {
            saver.idle(Some(&bus));
            active_id = Some(add_watch(&bus, "AddUserActiveWatch", &())?);
        } else if Some(id) == active_id {
            active_id = None;
            saver.resumed();
        }
    }
    anyhow::bail!("session bus closed the WatchFired stream")
}

/// Calls one of the `Add…Watch` methods and returns the watch id.
fn add_watch<B>(bus: &Connection, method: &str, body: &B) -> Result<u32>
where
    B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
{
    bus.call_method(Some(NAME), PATH, Some(INTERFACE), method, body)
        .with_context(|| format!("{INTERFACE}.{method}"))?
        .body()
        .deserialize()
        .with_context(|| format!("{INTERFACE}.{method} reply"))
}
