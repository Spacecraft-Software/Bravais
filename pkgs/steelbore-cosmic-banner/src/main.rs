// SPDX-License-Identifier: GPL-3.0-or-later
//
// COSMIC panel applet: the Steelbore OS logo and identity banner.
//
// Plasma's launcher, GNOME's top bar and the Niri, Margo and LeftWM eww bars
// carry the OS name in capitals beside the logo.
// COSMIC's panel takes only applets, so this is one: no menu, no popup, no
// state -- an icon and a line of text, sized by the panel. On a vertical
// panel only the logo is shown, since the banner would not fit. A click opens
// the App Library, as the banner opens the app menu on every other bar.
//
// The banner is set in the banner font, as on every bar.
//
// The strings come from lib/identity.nix and lib/banner-font.nix through the
// build environment
// (pkgs/steelbore-cosmic-banner/package.nix), never typed here, so a rename
// is one edit there. Building outside Nix needs them set by hand.

use cosmic::app::{Core, Task};
use cosmic::iced::Alignment;
use cosmic::{Element, widget};

const APP_ID: &str = env!("STEELBORE_APPLET_ID");
const BANNER: &str = env!("STEELBORE_BANNER");
const LOGO: &str = env!("STEELBORE_LOGO");
/// The banner font's family name (lib/banner-font.nix), installed system
/// wide by modules/theme/fonts.nix; cosmic-text finds it among the system
/// fonts and falls back to the default face if it is ever missing.
const BANNER_FONT: &str = env!("STEELBORE_BANNER_FONT");

/// COSMIC's app menu. A second run toggles the instance already open, which is
/// how the stock App Library panel button drives it.
const APP_LIBRARY: &str = "cosmic-app-library";

#[derive(Clone, Copy, Debug)]
enum Message {
    /// The banner was clicked.
    OpenAppLibrary,
}

struct Banner {
    core: Core,
}

impl cosmic::Application for Banner {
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
        (Self { core }, Task::none())
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenAppLibrary => open_app_library(),
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let applet = &self.core.applet;
        // Full-colour emblem, not a symbolic icon: size it as one.
        let (size, _) = applet.suggested_size(false);
        let pad = applet.suggested_padding(false);
        let logo = widget::icon::from_name(LOGO).size(size).icon();
        let content: Element<'_, Message> = if applet.is_horizontal() {
            widget::row()
                .push(logo)
                .push(applet.text(BANNER).font(cosmic::iced::Font {
                    family: cosmic::iced::font::Family::Name(BANNER_FONT),
                    ..cosmic::iced::Font::DEFAULT
                }))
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
        // The applet-icon button class gives the hover highlight every
        // other panel button has.
        let button = widget::button::custom(content)
            .padding([0, pad])
            .class(cosmic::theme::Button::AppletIcon)
            .on_press(Message::OpenAppLibrary);
        applet.autosize_window(button).into()
    }
}

/// Starts the App Library, or toggles the one already open.
///
/// A failure is reported on stderr (the panel's journal) and otherwise
/// ignored: a click that does nothing must not take the banner down. The child
/// is waited for on a thread of its own, so it never lingers as a zombie.
fn open_app_library() {
    match std::process::Command::new(APP_LIBRARY).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => eprintln!("steelbore-cosmic-banner: cannot start {APP_LIBRARY}: {err}"),
    }
}

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Banner>(())
}
