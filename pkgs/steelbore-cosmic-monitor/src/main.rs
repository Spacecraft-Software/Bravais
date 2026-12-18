// SPDX-License-Identifier: GPL-3.0-or-later
//
// COSMIC panel applet: CPU, RAM and the network's download and upload rates,
// drawn as every other Steelbore bar draws them (docs/keybindings.md, "Bars").
//
// It replaces Minimon, which has no value thresholds: here CPU and RAM turn
// the warning colour at 75 % and the error colour at 90 %, exactly as on the
// eww bars (users/mj/eww.nix) and GNOME's Resource Monitor. A rate has no
// "too high", so the network stays in the normal colour, as on the eww bars.
//
// Colours come from the live COSMIC theme -- its success, warning and
// destructive colours, which modules/desktops/cosmic.nix builds from the
// palette's success, warning and error roles -- so they follow the panel's
// dark/light switch and a palette change without a rebuild of this applet.
//
// The glyphs are lib/bar-glyphs.nix's, passed in through the build
// environment (package.nix), set in Symbols Nerd Font
// (modules/theme/fonts.nix installs it), so they are the very glyphs the eww
// bars and KVitals show.
//
// Readings, every two seconds (eww's EWW_NET period; one timer keeps the
// applet to a single wake-up):
//   cpu   busy share of /proc/stat's aggregate line since the last tick
//   ram   (MemTotal - MemAvailable) / MemTotal, as procps' `free` counts used
//   net   bytes per second summed over physical links only (en*, eth*, wl*):
//         a tunnel re-carries what the link already counted
//         (lib/eww-net-rate.nix explains the same filter)
// The rate reads "0B", "512K", "2.3M": the eww bars' format, so the panel
// stays as narrow as theirs.
//
// A click on CPU or RAM opens bottom in WezTerm, a click on the network opens
// rustnet -- the eww bars' commands.
//
// Accessibility (Standard §18): the values are plain text in the panel, read
// by the COSMIC panel's own accessibility tree; colour is never the only
// signal, since every value is printed as a number.

// Rust guideline compliant 2026-05-18

mod sample;

use std::time::{Duration, Instant};

use cosmic::app::{Core, Task};
use cosmic::iced::{Alignment, Subscription};
use cosmic::theme::Text;
use cosmic::{Element, widget};

use sample::{CpuTimes, NetBytes};

/// The panel finds the applet by this id (`X-CosmicApplet` .desktop file).
const APP_ID: &str = env!("STEELBORE_APPLET_ID");
/// lib/bar-glyphs.nix's codepoints (hex, e.g. "F4BC"), through package.nix.
const GLYPH_CPU: &str = env!("STEELBORE_GLYPH_CPU");
const GLYPH_RAM: &str = env!("STEELBORE_GLYPH_RAM");
const GLYPH_DOWN: &str = env!("STEELBORE_GLYPH_NET_DOWN");
const GLYPH_UP: &str = env!("STEELBORE_GLYPH_NET_UP");

/// The four glyphs, decoded once at startup.
#[derive(Debug)]
struct Glyphs {
    cpu: String,
    ram: String,
    down: String,
    up: String,
}

impl Glyphs {
    fn from_build() -> Self {
        Self {
            cpu: decode_codepoint(GLYPH_CPU),
            ram: decode_codepoint(GLYPH_RAM),
            down: decode_codepoint(GLYPH_DOWN),
            up: decode_codepoint(GLYPH_UP),
        }
    }
}

/// One character from its hex codepoint.
///
/// # Panics
///
/// On a malformed codepoint: the values are fixed at build time from
/// lib/bar-glyphs.nix, so a bad one is a bug in that file (M-PANIC-ON-BUG).
fn decode_codepoint(hex: &str) -> String {
    u32::from_str_radix(hex, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or_else(|| panic!("lib/bar-glyphs.nix: bad codepoint {hex:?}"))
        .to_string()
}

/// The family holding every Nerd Font glyph (nerd-fonts.symbols-only).
const GLYPH_FONT: &str = "Symbols Nerd Font";

/// One timer for all three readings; eww's `EWW_NET` refreshes at this period.
const TICK: Duration = Duration::from_secs(2);

/// The thresholds every bar uses for CPU and RAM (users/mj/eww.nix).
const WARN_AT: u8 = 75;
const CRIT_AT: u8 = 90;

/// Logical pixels between a glyph and its value, and between two readings,
/// as on the eww bars (3 px and 10 px).
const ICON_GAP: u16 = 3;
const ITEM_GAP: u16 = 10;

/// The eww bars' click commands.
const TOP_COMMAND: &[&str] = &["wezterm", "start", "--", "btm"];
const NET_COMMAND: &[&str] = &["wezterm", "start", "--", "rustnet"];

#[derive(Clone, Copy, Debug)]
enum Message {
    Tick,
    OpenTop,
    OpenNet,
}

// No Debug: cosmic::Core does not implement it.
struct Monitor {
    core: Core,
    glyphs: Glyphs,
    cpu_prev: Option<CpuTimes>,
    net_prev: Option<(NetBytes, Instant)>,
    cpu: Option<u8>,
    ram: Option<u8>,
    down: Option<f64>,
    up: Option<f64>,
}

impl Monitor {
    fn refresh(&mut self) {
        let cpu_now = sample::read_cpu();
        self.cpu = match (self.cpu_prev, cpu_now) {
            (Some(prev), Some(now)) => now.busy_percent_since(prev),
            _ => None,
        };
        if cpu_now.is_some() {
            self.cpu_prev = cpu_now;
        }

        self.ram = sample::read_ram_percent();

        let now = Instant::now();
        let net_now = sample::read_net();
        (self.down, self.up) = match (self.net_prev, net_now) {
            (Some((prev, then)), Some(bytes)) => {
                let secs = now.duration_since(then).as_secs_f64();
                bytes
                    .rate_since(prev, secs)
                    .map_or((None, None), |(d, u)| (Some(d), Some(u)))
            }
            _ => (None, None),
        };
        if let Some(bytes) = net_now {
            self.net_prev = Some((bytes, now));
        }
    }
}

/// The value colour for a CPU or RAM percentage.
fn level_class(percent: Option<u8>) -> Text {
    match percent {
        Some(p) if p >= CRIT_AT => Text::Custom(crit_style),
        Some(p) if p >= WARN_AT => Text::Custom(warn_style),
        _ => Text::Custom(normal_style),
    }
}

fn normal_style(theme: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(theme.cosmic().success_color().into()),
    }
}

fn warn_style(theme: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(theme.cosmic().warning_color().into()),
    }
}

fn crit_style(theme: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    cosmic::iced::widget::text::Style {
        color: Some(theme.cosmic().destructive_color().into()),
    }
}

fn percent_text(percent: Option<u8>) -> String {
    percent.map_or_else(|| "--".to_owned(), |p| format!("{p}%"))
}

fn rate_text(rate: Option<f64>) -> String {
    rate.map_or_else(|| "--".to_owned(), sample::format_rate)
}

impl cosmic::Application for Monitor {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn style(&self) -> Option<cosmic::iced_runtime::Appearance> {
        Some(cosmic::applet::style())
    }

    fn init(core: Core, (): ()) -> (Self, Task<Message>) {
        let mut monitor = Self {
            core,
            glyphs: Glyphs::from_build(),
            cpu_prev: None,
            net_prev: None,
            cpu: None,
            ram: None,
            down: None,
            up: None,
        };
        // The first sample only seeds the CPU and network baselines; RAM
        // shows at once.
        monitor.refresh();
        (monitor, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        cosmic::iced::time::every(TICK).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.refresh(),
            Message::OpenTop => spawn(TOP_COMMAND),
            Message::OpenNet => spawn(NET_COMMAND),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let applet = &self.core.applet;
        let net_class = Text::Custom(normal_style);

        let cpu = reading(
            applet,
            &self.glyphs.cpu,
            percent_text(self.cpu),
            level_class(self.cpu),
        );
        let ram = reading(
            applet,
            &self.glyphs.ram,
            percent_text(self.ram),
            level_class(self.ram),
        );
        let net: Element<'_, Message> = widget::row()
            .push(reading(
                applet,
                &self.glyphs.down,
                rate_text(self.down),
                net_class,
            ))
            .push(reading(
                applet,
                &self.glyphs.up,
                rate_text(self.up),
                net_class,
            ))
            .spacing(ITEM_GAP)
            .align_y(Alignment::Center)
            .into();

        let cpu_button = panel_button(cpu, Message::OpenTop);
        let ram_button = panel_button(ram, Message::OpenTop);
        let net_button = panel_button(net, Message::OpenNet);

        // Shrink-sized only, for the reason steelbore-cosmic-banner gives: a
        // Length::Fill before the panel's bounds arrive aborts the applet.
        let content: Element<'_, Message> = if applet.is_horizontal() {
            widget::row()
                .push(cpu_button)
                .push(ram_button)
                .push(net_button)
                .align_y(Alignment::Center)
                .into()
        } else {
            widget::column()
                .push(cpu_button)
                .push(ram_button)
                .push(net_button)
                .align_x(Alignment::Center)
                .into()
        };
        applet.autosize_window(content).into()
    }
}

/// A glyph and its value, `ICON_GAP` apart, both in the value's colour.
fn reading<'a>(
    applet: &'a cosmic::applet::Context,
    glyph: &'a str,
    value: String,
    class: Text,
) -> Element<'a, Message> {
    let icon = applet
        .text(glyph)
        .font(cosmic::iced::Font {
            family: cosmic::iced::font::Family::Name(GLYPH_FONT),
            ..cosmic::iced::Font::DEFAULT
        })
        .class(class);
    widget::row()
        .push(icon)
        .push(applet.text(value).class(class))
        .spacing(ICON_GAP)
        .align_y(Alignment::Center)
        .into()
}

/// A panel button (hover highlight, click) padded by half the item gap, so
/// neighbouring buttons sit `ITEM_GAP` apart.
fn panel_button(content: Element<'_, Message>, on_press: Message) -> Element<'_, Message> {
    widget::button::custom(content)
        .padding([0, ITEM_GAP / 2])
        .class(cosmic::theme::Button::AppletIcon)
        .on_press(on_press)
        .into()
}

/// Starts a click command. A failure goes to stderr (the panel's journal) and
/// is otherwise ignored: a click that does nothing must not take the applet
/// down. The child is waited for on its own thread so it never lingers as a
/// zombie.
fn spawn(command: &[&str]) {
    let Some((program, args)) = command.split_first() else {
        return;
    };
    match std::process::Command::new(program).args(args).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => eprintln!("steelbore-cosmic-monitor: cannot start {program}: {err}"),
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Monitor>(())
}
