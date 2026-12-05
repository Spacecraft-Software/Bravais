// SPDX-License-Identifier: GPL-3.0-or-later
//
// COSMIC panel applet: the Steelbore OS logo and identity banner.
//
// The Niri, Margo and LeftWM eww bars open with the identity banner as their
// title; Plasma's launcher and GNOME's top bar carry it too. COSMIC's panel
// takes only applets, so this is one: no menu, no popup, no state -- an icon
// and a line of text, sized by the panel. On a vertical panel only the logo is
// shown, since the banner would not fit.
//
// The three strings come from lib/identity.nix through the build environment
// (pkgs/steelbore-cosmic-banner/package.nix), never typed here, so a rename
// is one edit there. Building outside Nix needs them set by hand.

use cosmic::app::{Core, Task};
use cosmic::iced::Alignment;
use cosmic::{Element, widget};

const APP_ID: &str = env!("STEELBORE_APPLET_ID");
const BANNER: &str = env!("STEELBORE_BANNER");
const LOGO: &str = env!("STEELBORE_LOGO");

struct Banner {
    core: Core,
}

impl cosmic::Application for Banner {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = ();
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

    fn init(core: Core, (): ()) -> (Self, Task<()>) {
        (Self { core }, Task::none())
    }

    fn update(&mut self, (): ()) -> Task<()> {
        Task::none()
    }

    fn view(&self) -> Element<'_, ()> {
        let applet = &self.core.applet;
        // Full-colour emblem, not a symbolic icon: size it as one.
        let (size, _) = applet.suggested_size(false);
        let pad = applet.suggested_padding(false);
        let logo = widget::icon::from_name(LOGO).size(size).icon();
        let content: Element<'_, ()> = if applet.is_horizontal() {
            widget::row()
                .push(logo)
                .push(applet.text(BANNER))
                .spacing(pad)
                .align_y(Alignment::Center)
                .into()
        } else {
            logo.into()
        };
        // Shrink-sized only. autosize_window starts from unbounded limits
        // until the panel sends its suggested bounds, so a `Length::Fill`
        // here asked for a u32::MAX-high surface and iced aborted the applet
        // at every login ("Resize surface: SizeOutOfRange"). The panel
        // centres the applet's window itself.
        applet
            .autosize_window(widget::container(content).padding([0, pad]))
            .into()
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Banner>(())
}
