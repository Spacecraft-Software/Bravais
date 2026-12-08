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
use zbus::blocking::{fdo::DBusProxy, Connection, MessageIterator};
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
    let dbus = DBusProxy::new(&bus).context("org.freedesktop.DBus proxy")?;
    let messages = MessageIterator::from(&bus);

    // Notice gnome-shell restarting (X11 `Alt+F2 r`): the new Mutter knows
    // none of our watches, so the daemon exits and systemd starts it again
    // against the new owner. Subscribed BEFORE the owner is read, so a
    // change between the two cannot slip past.
    let owner_rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .add_arg(NAME)?
        .build();
    dbus.add_match_rule(owner_rule.clone())
        .context("subscribing to NameOwnerChanged")?;

    // The unique name behind Mutter's well-known one. Signals are accepted
    // from it alone: any session-bus peer can emit a `WatchFired`, and an
    // unfiltered match would let one show or hide the saver at will.
    let Ok(owner) = dbus.get_name_owner(BusName::try_from(NAME)?) else {
        return Ok(Outcome::Unavailable(format!("nothing owns {NAME}")));
    };

    // Subscribe before adding the watch, so a short timeout cannot fire
    // before anyone listens.
    let watch_rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(owner.as_str())?
        .interface(INTERFACE)?
        .path(PATH)?
        .member("WatchFired")?
        .build();
    dbus.add_match_rule(watch_rule.clone())
        .context("subscribing to WatchFired")?;

    let idle_id = add_watch(&bus, "AddIdleWatch", &(u64::from(timeout_ms),))?;
    let mut active_id = None;
    eprintln!("watching {NAME} ({timeout_ms} ms)");

    for message in messages {
        let message = message.context("session bus connection lost")?;
        if owner_rule.matches(&message).unwrap_or(false) {
            saver.resumed();
            anyhow::bail!("{NAME} changed owner; restarting to watch the new one");
        }
        if !watch_rule.matches(&message).unwrap_or(false) {
            continue;
        }
        let Ok(id) = message.body().deserialize::<u32>() else {
            continue;
        };
        if id == idle_id {
            // Arm the activity watch first: input that arrives while the
            // saver is starting then still fires it, and is handled once
            // `idle` returns, instead of being missed.
            active_id = Some(add_watch(&bus, "AddUserActiveWatch", &())?);
            saver.idle(Some(&bus));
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
