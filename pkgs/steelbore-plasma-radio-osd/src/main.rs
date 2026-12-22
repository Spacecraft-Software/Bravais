// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-plasma-radio-osd — Plasma's Bluetooth, Wi-Fi and airplane popups.
//
// Plasma's shell can draw "Bluetooth On", "Wifi Off" and so on
// (org.kde.osdService), but nothing in Plasma 6.8 asks it to. This user
// service watches /dev/rfkill, which every switch ends up at (key, applet,
// System Settings, rfkill), and asks.
//
// Two threads: one blocks on the device, the other waits for a burst of
// events to end. Standard §3.1: no `unwrap`/`expect`, no `unsafe`.

mod radios;

use std::fs::File;
use std::io::{self, Read};
use std::process::{Command, ExitCode};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use radios::{Radios, RawEvent, Switched};

/// Overrides the device; the package's test feeds a FIFO through it.
const DEVICE_ENV: &str = "STEELBORE_RFKILL_DEVICE";

/// Airplane mode blocks the radios one after the other, and a laptop's
/// Bluetooth adapter leaves and rejoins the bus. Speak once this is over.
const SETTLE: Duration = Duration::from_millis(700);

/// systemd's `busctl`, a store path when packaged.
const BUSCTL: &str = match option_env!("STEELBORE_BUSCTL") {
    Some(path) => path,
    None => "busctl",
};

fn main() -> ExitCode {
    let device = std::env::var_os(DEVICE_ENV).unwrap_or_else(|| "/dev/rfkill".into());
    let file = match File::open(&device) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("cannot open {}: {err}", device.to_string_lossy());
            return ExitCode::FAILURE;
        }
    };
    let (sender, events) = mpsc::channel();
    let reader = thread::spawn(move || read_events(file, &sender));
    show_switches(&events);
    // The channel closed, so the reader is done; it only ends on an error.
    match reader.join() {
        Ok(Err(err)) => eprintln!("cannot read {}: {err}", device.to_string_lossy()),
        _ => eprintln!("the rfkill reader stopped"),
    }
    ExitCode::FAILURE
}

/// The kernel hands out one event per read, the present devices first.
fn read_events(mut device: File, sender: &Sender<RawEvent>) -> io::Result<()> {
    loop {
        let mut event = RawEvent::default();
        device.read_exact(&mut event)?;
        if sender.send(event).is_err() {
            return Ok(());
        }
    }
}

fn show_switches(events: &Receiver<RawEvent>) {
    let mut radios = Radios::default();
    while let Ok(event) = events.recv() {
        radios.apply(event);
        // Every further event restarts the wait.
        while let Ok(event) = events.recv_timeout(SETTLE) {
            radios.apply(event);
        }
        if let Some(switched) = radios.switched() {
            show(switched);
        }
    }
}

fn show(switched: Switched) {
    let args: &[&str] = match switched {
        Switched::Bluetooth(true) => &["bluetoothEnabledChanged", "b", "true"],
        Switched::Bluetooth(false) => &["bluetoothEnabledChanged", "b", "false"],
        Switched::Wifi(true) => &["wifiEnabledChanged", "b", "true"],
        Switched::Wifi(false) => &["wifiEnabledChanged", "b", "false"],
        // The service has no airplane popup of its own.
        Switched::Airplane(true) => &[
            "showText",
            "ss",
            "network-flightmode-on",
            "Airplane Mode On",
        ],
        Switched::Airplane(false) => &[
            "showText",
            "ss",
            "network-flightmode-off",
            "Airplane Mode Off",
        ],
    };
    let status = Command::new(BUSCTL)
        .args(["--user", "--auto-start=no", "--timeout=2", "call"])
        .args([
            "org.kde.plasmashell",
            "/org/kde/osdService",
            "org.kde.osdService",
        ])
        .args(args)
        .status();
    // plasmashell may be restarting: one lost popup, not a reason to stop.
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("no popup for {switched:?}: busctl {status}"),
        Err(err) => eprintln!("no popup for {switched:?}: {err}"),
    }
}
