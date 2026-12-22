// SPDX-License-Identifier: GPL-3.0-or-later
//! Which radio was switched, from the kernel's rfkill events.
//!
//! The same rules as `pkgs/cosmic-osd/radio-osd.patch`; keep the two alike.

use std::collections::HashMap;

/// One `struct rfkill_event` (linux/rfkill.h): u32 index, then u8 type,
/// operation, soft block, hard block.
pub type RawEvent = [u8; 8];

const TYPE_WLAN: u8 = 1;
const TYPE_BLUETOOTH: u8 = 2;
const OP_ADD: u8 = 0;
const OP_DEL: u8 = 1;
const OP_CHANGE: u8 = 2;

/// What the user switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switched {
    /// Wi-Fi and Bluetooth together; `true` when both are now off.
    Airplane(bool),
    /// `true` when Bluetooth is now on.
    Bluetooth(bool),
    /// `true` when Wi-Fi is now on.
    Wifi(bool),
}

#[derive(Clone, Copy, Debug)]
struct Device {
    kind: u8,
    blocked: bool,
}

/// The rfkill devices, and the last known state of each radio (`None` until
/// the radio has had a device).
#[derive(Debug, Default)]
pub struct Radios {
    devices: HashMap<u32, Device>,
    wifi: Option<bool>,
    bluetooth: Option<bool>,
}

impl Radios {
    pub fn apply(&mut self, event: RawEvent) {
        let [i0, i1, i2, i3, kind, op, soft, hard] = event;
        let index = u32::from_ne_bytes([i0, i1, i2, i3]);
        match op {
            OP_ADD | OP_CHANGE => {
                let blocked = soft != 0 || hard != 0;
                self.devices.insert(index, Device { kind, blocked });
            }
            OP_DEL => {
                self.devices.remove(&index);
            }
            _ => {}
        }
    }

    /// What changed since the last call. A radio whose devices are gone keeps
    /// its state, so an adapter that resets is no change.
    pub fn switched(&mut self) -> Option<Switched> {
        let wifi = change(&mut self.wifi, on(&self.devices, TYPE_WLAN));
        let bluetooth = change(&mut self.bluetooth, on(&self.devices, TYPE_BLUETOOTH));
        match (wifi, bluetooth) {
            (Some(wifi), Some(bluetooth)) if wifi == bluetooth => Some(Switched::Airplane(!wifi)),
            (_, Some(on)) => Some(Switched::Bluetooth(on)),
            (Some(on), None) => Some(Switched::Wifi(on)),
            (None, None) => None,
        }
    }
}

/// One blocked device means the radio is off: a `ThinkPad` lists its Bluetooth
/// adapter and a platform switch, and either can be the one blocked.
fn on(devices: &HashMap<u32, Device>, kind: u8) -> Option<bool> {
    let mut devices = devices.values().filter(|d| d.kind == kind).peekable();
    devices.peek()?;
    Some(devices.all(|d| !d.blocked))
}

fn change(last: &mut Option<bool>, new: Option<bool>) -> Option<bool> {
    let new = new?;
    last.replace(new).filter(|last| *last != new).map(|_| new)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLATFORM: u8 = 0;
    const WLAN: u8 = 2;
    const HCI: u8 = 3;

    fn set(radios: &mut Radios, index: u8, kind: u8, op: u8, soft: u8) {
        let [a, b, c, d] = u32::from(index).to_ne_bytes();
        radios.apply([a, b, c, d, kind, op, soft, 0]);
    }

    /// Everything on, as `rfkill list` shows it on the `ThinkPad`.
    fn thinkpad() -> Radios {
        let mut radios = Radios::default();
        set(&mut radios, PLATFORM, TYPE_BLUETOOTH, OP_ADD, 0);
        set(&mut radios, WLAN, TYPE_WLAN, OP_ADD, 0);
        set(&mut radios, HCI, TYPE_BLUETOOTH, OP_ADD, 0);
        assert_eq!(radios.switched(), None, "the state at login is no change");
        radios
    }

    #[test]
    fn bluetooth_alone_while_the_adapter_leaves_the_bus() {
        let mut radios = thinkpad();
        set(&mut radios, PLATFORM, TYPE_BLUETOOTH, OP_CHANGE, 1);
        set(&mut radios, HCI, TYPE_BLUETOOTH, OP_DEL, 0);
        assert_eq!(radios.switched(), Some(Switched::Bluetooth(false)));
        set(&mut radios, PLATFORM, TYPE_BLUETOOTH, OP_CHANGE, 0);
        assert_eq!(radios.switched(), Some(Switched::Bluetooth(true)));
        set(&mut radios, 4, TYPE_BLUETOOTH, OP_ADD, 0);
        assert_eq!(radios.switched(), None);
    }

    #[test]
    fn the_last_radio_is_not_airplane_mode() {
        let mut radios = thinkpad();
        set(&mut radios, WLAN, TYPE_WLAN, OP_CHANGE, 1);
        assert_eq!(radios.switched(), Some(Switched::Wifi(false)));
        set(&mut radios, HCI, TYPE_BLUETOOTH, OP_CHANGE, 1);
        assert_eq!(radios.switched(), Some(Switched::Bluetooth(false)));
    }

    #[test]
    fn both_together_is_airplane_mode() {
        let mut radios = thinkpad();
        for soft in [1, 0] {
            set(&mut radios, PLATFORM, TYPE_BLUETOOTH, OP_CHANGE, soft);
            set(&mut radios, HCI, TYPE_BLUETOOTH, OP_CHANGE, soft);
            set(&mut radios, WLAN, TYPE_WLAN, OP_CHANGE, soft);
            assert_eq!(radios.switched(), Some(Switched::Airplane(soft == 1)));
        }
    }

    #[test]
    fn an_adapter_that_resets_is_no_change() {
        let mut radios = Radios::default();
        set(&mut radios, HCI, TYPE_BLUETOOTH, OP_ADD, 0);
        assert_eq!(radios.switched(), None);
        set(&mut radios, HCI, TYPE_BLUETOOTH, OP_DEL, 0);
        assert_eq!(radios.switched(), None);
        set(&mut radios, 4, TYPE_BLUETOOTH, OP_ADD, 0);
        assert_eq!(radios.switched(), None);
    }
}
