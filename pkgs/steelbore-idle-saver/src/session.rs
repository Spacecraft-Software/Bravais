// SPDX-License-Identifier: GPL-3.0-or-later
// Rust guideline compliant 2026-05-18

//! Asks the session whether a screensaver start should be skipped.
//!
//! Every check is best-effort: a desktop that does not own a name simply
//! answers nothing, and any D-Bus error counts as "not blocked", so a
//! missing service can never stop the saver for good.

use zbus::blocking::Connection;

/// `GSM_INHIBITOR_FLAG_IDLE` from gnome-session's `gsm-inhibitor-flag.h`:
/// an application asked the session not to treat the user as idle (a video
/// player, a presentation).
const GSM_INHIBITOR_FLAG_IDLE: u32 = 8;

/// The lock-screen services to ask, as (bus name, object path, interface).
/// KDE and other desktops own the freedesktop one; GNOME Shell owns its own.
const LOCK_SERVICES: [(&str, &str, &str); 2] = [
    (
        "org.freedesktop.ScreenSaver",
        "/org/freedesktop/ScreenSaver",
        "org.freedesktop.ScreenSaver",
    ),
    (
        "org.gnome.ScreenSaver",
        "/org/gnome/ScreenSaver",
        "org.gnome.ScreenSaver",
    ),
];

/// Returns why a start should be skipped, or `None` to go ahead.
pub fn blocked(bus: &Connection) -> Option<&'static str> {
    for (name, path, interface) in LOCK_SERVICES {
        if call_bool(bus, name, path, interface, "GetActive", &()) == Some(true) {
            return Some("screen is locked");
        }
    }
    let inhibited = call_bool(
        bus,
        "org.gnome.SessionManager",
        "/org/gnome/SessionManager",
        "org.gnome.SessionManager",
        "IsInhibited",
        &(GSM_INHIBITOR_FLAG_IDLE,),
    );
    (inhibited == Some(true)).then_some("an application inhibits idle")
}

/// Calls a method that returns one boolean; `None` on any error.
fn call_bool<B>(
    bus: &Connection,
    name: &str,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> Option<bool>
where
    B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
{
    bus.call_method(Some(name), path, Some(interface), method, body)
        .ok()?
        .body()
        .deserialize()
        .ok()
}
