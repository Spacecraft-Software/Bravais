// SPDX-License-Identifier: GPL-3.0-or-later
// Rust guideline compliant 2026-05-18
//
// steelbore-idle-saver — show the Steelbore screensaver after the user goes
// idle, under the desktop environments: GNOME, Plasma (Wayland) and COSMIC.
//
// Why this exists: the bare compositors (Niri, Margo) run swayidle, which
// starts `steelbore-screensaver` there. swayidle cannot serve the desktop
// environments: it speaks `ext-idle-notify-v1`, which KWin and cosmic-comp
// implement but Mutter does not. GNOME publishes idle time on the session
// bus instead (`org.gnome.Mutter.IdleMonitor`). This daemon picks whichever
// idle source the session has and runs `<saver> start` when the user goes
// idle and `<saver> stop` when they come back. The saver itself, its
// Caffeine check and its PID file stay in the one shell script.
//
// It never locks anything: each desktop keeps its own lock timer, which
// fires after this one (GNOME and Plasma lock at five minutes, the saver
// shows at four). A start is skipped while the screen is already locked or
// while GNOME's session is inhibited for idle (a video playing).
//
// Design note (Standard §3.2): one low-rate event stream (two events per
// idle cycle) consumed in order — a single-threaded blocking loop.
// `mimalloc` (M-MIMALLOC-APPS) is omitted: there is no allocation hot path.
//
// Accessibility (Standard §18): N/A-with-rationale — no interactive surface;
// output is linear, append-only plain text on stderr for journald.

//! Show the screensaver after the user goes idle, under GNOME, Plasma and
//! COSMIC. See the file header for the design.

#![forbid(unsafe_code)]

mod gnome;
mod saver;
mod session;
mod wayland;

use std::path::PathBuf;
use std::process::ExitCode;

/// The longest accepted idle timeout: one day, in seconds. Longer values are
/// almost certainly a typo (milliseconds passed as seconds).
const MAX_TIMEOUT_SECS: u32 = 86_400;

/// Exit status for bad usage, as in the Spacecraft CLI standard.
const EXIT_USAGE: u8 = 2;

const USAGE: &str = "\
usage: steelbore-idle-saver --timeout <SECONDS> --saver <PATH>

Runs `<PATH> start` once the session has been idle for SECONDS
(1..=86400), and `<PATH> stop` when the user comes back.
Idle sources: ext-idle-notify-v1 (Plasma, COSMIC), then GNOME's
org.gnome.Mutter.IdleMonitor. Exits 0 when the session has neither.";

/// Parsed command line.
#[derive(Debug, PartialEq, Eq)]
struct Args {
    /// Idle time before the saver starts, in seconds.
    timeout_secs: u32,
    /// The `steelbore-screensaver` script, called with `start` or `stop`.
    saver: PathBuf,
}

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    /// Run the daemon.
    Run(Args),
    /// Print the usage text and exit 0.
    Help,
}

/// Parses the arguments after the program name.
fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Parsed, String> {
    let mut timeout_secs = None;
    let mut saver = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "--timeout" => {
                let value = args.next().ok_or("--timeout needs a value")?;
                let secs: u32 = value
                    .parse()
                    .map_err(|_| format!("--timeout: not a whole number of seconds: {value}"))?;
                if !(1..=MAX_TIMEOUT_SECS).contains(&secs) {
                    return Err(format!(
                        "--timeout: {secs} is outside 1..={MAX_TIMEOUT_SECS} seconds"
                    ));
                }
                timeout_secs = Some(secs);
            }
            "--saver" => {
                let value = args.next().ok_or("--saver needs a path")?;
                saver = Some(PathBuf::from(value));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Parsed::Run(Args {
        timeout_secs: timeout_secs.ok_or("--timeout is required")?,
        saver: saver.ok_or("--saver is required")?,
    }))
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(Parsed::Run(args)) => args,
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("steelbore-idle-saver: {message}\n\n{USAGE}");
            return ExitCode::from(EXIT_USAGE);
        }
    };
    let saver = std::rc::Rc::new(saver::Saver::new(args.saver));
    let timeout_ms = args.timeout_secs.saturating_mul(1_000);

    let result = match wayland::run(timeout_ms, std::rc::Rc::clone(&saver)) {
        Ok(wayland::Outcome::Unavailable(why)) => match gnome::run(timeout_ms, &saver) {
            Ok(gnome::Outcome::Unavailable(gnome_why)) => {
                eprintln!("no idle source in this session: {why}; {gnome_why}");
                return ExitCode::SUCCESS;
            }
            other => other.map(|_| ()),
        },
        other => other.map(|_| ()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("steelbore-idle-saver: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Parsed, String> {
        parse_args(args.iter().map(ToString::to_string))
    }

    #[test]
    fn valid_arguments_parse() {
        assert_eq!(
            parse(&["--timeout", "240", "--saver", "/bin/saver"]),
            Ok(Parsed::Run(Args {
                timeout_secs: 240,
                saver: PathBuf::from("/bin/saver"),
            }))
        );
    }

    #[test]
    fn help_parses() {
        assert_eq!(parse(&["--help"]), Ok(Parsed::Help));
        assert_eq!(parse(&["--timeout", "240", "-h"]), Ok(Parsed::Help));
    }

    #[test]
    fn missing_flags_are_errors() {
        assert!(parse(&["--saver", "/bin/saver"]).is_err());
        assert!(parse(&["--timeout", "240"]).is_err());
        assert!(parse(&["--timeout"]).is_err());
    }

    #[test]
    fn timeout_bounds() {
        assert!(parse(&["--timeout", "0", "--saver", "s"]).is_err());
        assert!(parse(&["--timeout", "86401", "--saver", "s"]).is_err());
        assert!(parse(&["--timeout", "86400", "--saver", "s"]).is_ok());
    }

    #[test]
    fn non_numeric_timeout_is_an_error() {
        assert!(parse(&["--timeout", "4m", "--saver", "s"]).is_err());
        assert!(parse(&["--timeout", "-1", "--saver", "s"]).is_err());
    }

    #[test]
    fn unknown_argument_is_an_error() {
        assert!(parse(&["--timeout", "1", "--saver", "s", "--bogus"]).is_err());
    }
}
