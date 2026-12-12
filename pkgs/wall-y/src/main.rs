// SPDX-License-Identifier: GPL-3.0-or-later
//
// Wall-Y (`wall-y`): set the wallpaper on every Bravais desktop from one
// command, or pick it in a full-screen picker.
//
// `set` makes an image the wallpaper everywhere: it copies it into the
// library, names it in lib/wallpaper.nix (what Niri, Margo and LeftWM show at
// login, after the next rebuild), writes GNOME's, Plasma's and COSMIC's own
// settings, and shows it in the running session. `apply` does only the last
// step; the login start-up lines of Niri, Margo and LeftWM call it.
//
// Dual-mode per the Spacecraft Software CLI Standard: human output at a
// terminal, the JSON envelope for agents and pipes, structured errors on
// stderr, `schema` and `describe` for introspection.

mod apply;
mod config;
mod desktops;
mod library;
mod output;
mod theme;
mod tui;
mod x11;

use std::fmt::Write as _;
use std::io::IsTerminal as _;
use std::path::{Path, PathBuf};

use clap::{Args, CommandFactory as _, Parser, Subcommand};
use serde::Serialize;

use crate::desktops::Desktop;
use crate::library::{PlaceError, Placed};
use crate::output::{AppError, ColorWhen, Exit, Format, Level, MAINTAINER, Out, WEBSITE};

const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\nMaintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
    env!("STEELBORE_OS_URL"),
);

const AFTER_HELP: &str = concat!(
    "Examples:\n",
    "  wall-y                                  open the picker (at a terminal)\n",
    "  wall-y list --json                      the library, as JSON\n",
    "  wall-y set ~/Downloads/nebula.png       make an image the wallpaper everywhere\n",
    "  wall-y set nebula.png --desktop gnome   only GNOME (plus lib/wallpaper.nix)\n",
    "  wall-y apply --fill '#000027' x.jpeg    show an image in this session only\n",
    "\nMaintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
    env!("STEELBORE_OS_URL"),
);

/// Wall-Y: set the wallpaper on every Bravais desktop.
#[derive(Debug, Parser)]
#[command(name = "wall-y", version, long_version = LONG_VERSION, after_help = AFTER_HELP)]
struct Cli {
    #[command(flatten)]
    global: Global,
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent CLI Standard global flags"
)]
struct Global {
    /// Alias for `--format json`.
    #[arg(long, global = true)]
    json: bool,
    /// Output format: human, json, jsonl, or explore (the picker).
    #[arg(long, global = true, value_enum)]
    format: Option<Format>,
    /// Restrict JSON records to these comma-separated fields.
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Option<Vec<String>>,
    /// Report what would change; change nothing.
    #[arg(long, global = true)]
    dry_run: bool,
    /// Show info-level diagnostics too.
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    verbose: bool,
    /// Errors only.
    #[arg(short, long, global = true)]
    quiet: bool,
    /// Never colour output (same as `--color never`).
    #[arg(long, global = true)]
    no_color: bool,
    /// When to colour output.
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,
    /// Accepted for CLI Standard parity; Wall-Y never prompts.
    #[arg(long, global = true, alias = "force")]
    yes: bool,
    /// Linear accessible output, no full-screen redraw (also `SPACECRAFT_A11Y=1`).
    #[arg(long, global = true, overrides_with = "no_accessible")]
    accessible: bool,
    #[arg(long, global = true, hide = true)]
    no_accessible: bool,
    /// Palette slug for Wall-Y's own colours (default: the system theme).
    #[arg(long, global = true, value_name = "SLUG")]
    theme: Option<String>,
    /// The Bravais checkout holding lib/wallpaper.nix (also `BRAVAIS_CHECKOUT`).
    #[arg(long, global = true, value_name = "DIR")]
    repo: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// List the images in the library.
    #[command(
        after_help = "Examples:\n  wall-y list\n  wall-y list --json --fields name,configured"
    )]
    List,
    /// Show what every desktop is set to.
    #[command(after_help = "Examples:\n  wall-y get\n  wall-y get --json")]
    Get,
    /// Make an image the wallpaper on every desktop.
    #[command(
        after_help = "Examples:\n  wall-y set ~/Downloads/nebula.png\n  wall-y set nebula.png --desktop plasma --desktop cosmic --json\n  wall-y set nebula.png --dry-run"
    )]
    Set(SetArgs),
    /// Show an image in the running session only (used at login).
    #[command(
        after_help = "Examples:\n  wall-y apply\n  wall-y apply --fill '#000027' ~/Pictures/Wallpapers/Steelbore/x.jpeg --json"
    )]
    Apply(ApplyArgs),
    /// Open the full-screen picker.
    #[command(after_help = "Examples:\n  wall-y tui\n  wall-y tui --accessible")]
    Tui,
    /// Print the JSON Schema of every command (draft 2020-12).
    #[command(after_help = "Examples:\n  wall-y schema\n  wall-y schema | jaq '.commands.set'")]
    Schema,
    /// Describe this tool and how it resolved its environment.
    #[command(after_help = "Examples:\n  wall-y describe\n  wall-y describe --json")]
    Describe,
}

#[derive(Debug, Args)]
struct SetArgs {
    /// An image path, or the name of an image already in the library.
    image: PathBuf,
    /// Only these desktops' settings (repeatable; default: all three).
    #[arg(long, value_enum)]
    desktop: Vec<Desktop>,
    /// Leave lib/wallpaper.nix alone.
    #[arg(long)]
    no_repo: bool,
    /// Leave GNOME, Plasma and COSMIC alone.
    #[arg(long)]
    no_desktops: bool,
    /// Do not show it in the running session.
    #[arg(long)]
    no_apply: bool,
}

#[derive(Debug, Args)]
struct ApplyArgs {
    /// The image (default: the one lib/wallpaper.nix names).
    image: Option<PathBuf>,
    /// The colour shown when the image cannot be (default: the theme's
    /// `background` role).
    #[arg(long, value_name = "#RRGGBB")]
    fill: Option<String>,
    /// Paint only the fill colour.
    #[arg(long, conflicts_with = "image")]
    fill_only: bool,
}

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => return usage_error(&e),
    };
    let g = &cli.global;
    let a11y_flag = if g.accessible {
        Some(true)
    } else if g.no_accessible {
        Some(false)
    } else {
        None
    };
    let accessible = output::resolve_a11y(a11y_flag);
    let theme = theme::resolve_live(g.theme.clone(), accessible);
    let format = if g.json { Some(Format::Json) } else { g.format };
    let color = if g.no_color {
        ColorWhen::Never
    } else {
        g.color
    };
    let out = Out::resolve(
        format,
        color,
        g.verbose,
        g.quiet,
        accessible,
        g.fields.clone(),
        theme,
    );
    out.say(
        Level::Info,
        &format!("theme {} (from {})", out.theme.slug, out.theme.source),
    );

    let repo = config::checkout(g.repo.as_deref());
    let result = match &cli.command {
        None if out.format == Format::Explore || (out.format == Format::Human && !out.agent) => {
            cmd_tui(&out, &repo, g.dry_run)
        }
        None | Some(Cmd::List) => cmd_list(&out, &repo),
        Some(Cmd::Get) => cmd_get(&out, &repo),
        Some(Cmd::Set(a)) => cmd_set(&out, &repo, a, g.dry_run),
        Some(Cmd::Apply(a)) => cmd_apply(&out, &repo, a, g.dry_run),
        Some(Cmd::Tui) => cmd_tui(&out, &repo, g.dry_run),
        Some(Cmd::Schema) => {
            let s = schema();
            let pretty = serde_json::to_string_pretty(&s).unwrap_or_default() + "\n";
            out.emit("wall-y schema", &s, false, &pretty);
            Ok(())
        }
        Some(Cmd::Describe) => {
            cmd_describe(&out, &repo);
            Ok(())
        }
    };
    match result {
        Ok(()) => Exit::Success as i32,
        Err(e) => out.fail(&e),
    }
}

/// Clap's own errors: help and version print as usual; a usage error is a
/// structured error with exit 2 when a machine reads stderr.
fn usage_error(e: &clap::Error) -> i32 {
    use clap::error::ErrorKind;
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        let _ = e.print();
        return 0;
    }
    if output::is_agent_env() || !std::io::stderr().is_terminal() {
        let msg = e.to_string();
        let first = msg
            .lines()
            .next()
            .unwrap_or("invalid arguments")
            .trim_start_matches("error: ");
        let err = AppError::new("USAGE", Exit::Usage, first, "wall-y").with_hint("wall-y --help");
        eprintln!("{}", serde_json::json!({ "error": err }));
        return Exit::Usage as i32;
    }
    let _ = e.print();
    Exit::Usage as i32
}

// --- list / get ------------------------------------------------------------

fn configured_path(repo: &Path) -> Option<PathBuf> {
    config::configured(repo).ok().map(|c| c.path)
}

fn library_or_err(command: &str) -> Result<PathBuf, AppError> {
    config::library_dir()
        .map_err(|e| AppError::new("ENVIRONMENT", Exit::Failure, e.to_string(), command))
}

fn cmd_list(out: &Out, repo: &Path) -> Result<(), AppError> {
    let dir = library_or_err("wall-y list")?;
    let images = library::list(&dir, configured_path(repo).as_deref()).map_err(|e| {
        AppError::new("NOT_FOUND", Exit::NotFound, format!("{e:#}"), "wall-y list")
            .with_hint(format!("mkdir -p {} && wall-y set <image>", dir.display()))
    })?;
    let mut human = String::new();
    for i in &images {
        let mark = if i.configured { '*' } else { ' ' };
        let dims = match (i.width, i.height) {
            (Some(w), Some(h)) => format!("{w}x{h}"),
            _ => "?".into(),
        };
        let _ = writeln!(human, "{mark} {}\t{dims}", i.name);
    }
    if images.is_empty() {
        out.say_hint(
            Level::Info,
            "the library is empty",
            Some("wall-y set <path-to-image>"),
        );
    }
    out.emit("wall-y list", &images, false, &human);
    Ok(())
}

#[derive(Debug, Serialize)]
struct GetReport {
    library: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    login: Option<config::Configured>,
    #[serde(skip_serializing_if = "Option::is_none")]
    login_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<apply::Session>,
    desktops: Vec<desktops::Status>,
}

fn cmd_get(out: &Out, repo: &Path) -> Result<(), AppError> {
    let library = library_or_err("wall-y get")?;
    let (login, login_error) = match config::configured(repo) {
        Ok(c) => (Some(c), None),
        Err(e) => (None, Some(format!("{e:#}"))),
    };
    let report = GetReport {
        library,
        login,
        login_error,
        session: apply::detect(),
        desktops: Desktop::ALL.into_iter().map(desktops::status).collect(),
    };
    let mut human = String::new();
    match (&report.login, &report.login_error) {
        (Some(c), _) => {
            let missing = if c.exists { "" } else { "  (file missing)" };
            let _ = writeln!(
                human,
                "login (Niri, Margo, LeftWM)\t{}{missing}",
                c.path.display()
            );
        }
        (None, Some(e)) => {
            let _ = writeln!(human, "login (Niri, Margo, LeftWM)\tunknown: {e}");
        }
        (None, None) => {}
    }
    for s in &report.desktops {
        let shown = s
            .image
            .as_ref()
            .map_or_else(|| "-".to_owned(), |p| p.display().to_string());
        let note = s
            .note
            .as_ref()
            .map_or_else(String::new, |n| format!("  ({n})"));
        let _ = writeln!(human, "{}\t{shown}{note}", s.desktop.name());
    }
    out.emit("wall-y get", &report, false, &human);
    Ok(())
}

// --- set -------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct SetReport {
    image: PathBuf,
    /// `copied` into the library, or `already-there`.
    library: &'static str,
    changes: Vec<desktops::Change>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied: Option<apply::Applied>,
    /// lib/wallpaper.nix changed: Niri, Margo and LeftWM show the image at
    /// login only after a rebuild.
    rebuild_needed: bool,
}

/// An argument naming a library image or a file on disk.
fn resolve_image(arg: &Path, command: &str) -> Result<PathBuf, AppError> {
    if arg.is_file() {
        return std::fs::canonicalize(arg).map_err(|e| {
            AppError::new(
                "IO",
                Exit::Failure,
                format!("{}: {e}", arg.display()),
                command,
            )
        });
    }
    let lib = library_or_err(command)?;
    let in_lib = lib.join(arg);
    if arg.components().count() == 1 && in_lib.is_file() {
        return Ok(in_lib);
    }
    Err(AppError::new(
        "NOT_FOUND",
        Exit::NotFound,
        format!("no image at {}", arg.display()),
        command,
    )
    .with_hint("wall-y list"))
}

fn cmd_set(out: &Out, repo: &Path, a: &SetArgs, dry_run: bool) -> Result<(), AppError> {
    const CMD: &str = "wall-y set";
    let src = resolve_image(&a.image, CMD)?;
    if !library::is_image(&src) {
        return Err(AppError::new(
            "USAGE",
            Exit::Usage,
            format!("{} is not a JPEG, PNG or WebP file", src.display()),
            CMD,
        )
        .with_hint("wall-y list"));
    }
    apply::decode(&src)
        .map_err(|e| AppError::new("BAD_IMAGE", Exit::Failure, format!("{e:#}"), CMD))?;
    let lib = library_or_err(CMD)?;

    let (image, placed) = place_image(&src, &lib, dry_run)?;
    desktops::check_path(&image)
        .map_err(|e| AppError::new("USAGE", Exit::Usage, e.to_string(), CMD))?;
    let name = image
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut changes = Vec::new();
    let mut rebuild_needed = false;
    if !a.no_repo {
        let (change, repo_changed) = write_repo(repo, &name, dry_run);
        rebuild_needed = repo_changed;
        changes.push(change);
    }
    if !a.no_desktops {
        let which: Vec<Desktop> = if a.desktop.is_empty() {
            Desktop::ALL.to_vec()
        } else {
            a.desktop.clone()
        };
        changes.extend(
            which
                .into_iter()
                .map(|d| desktops::write(d, &image, dry_run)),
        );
    }
    let applied = if a.no_apply {
        None
    } else {
        apply_live(out, Some(&image), dry_run)
    };

    for c in &changes {
        let level = match c.outcome {
            "failed" => Level::Warn,
            "skipped" => Level::Info,
            _ => Level::Ok,
        };
        out.say(
            level,
            &format!("{}: {} — {}", c.target, c.outcome, c.detail),
        );
    }
    if rebuild_needed {
        out.say_hint(
            Level::Info,
            "Niri, Margo and LeftWM pick it up at login after a rebuild",
            Some("rebuild"),
        );
    }
    let report = SetReport {
        library: if placed == Placed::Copied {
            "copied"
        } else {
            "already-there"
        },
        image,
        changes,
        applied,
        rebuild_needed,
    };
    let human = format!("{}\n", report.image.display());
    out.emit(CMD, &report, dry_run, &human);
    if report.changes.iter().any(|c| c.outcome == "failed") {
        return Err(AppError::new(
            "PARTIAL",
            Exit::Failure,
            "some desktops could not be set",
            CMD,
        )
        .with_hint("wall-y get"));
    }
    Ok(())
}

/// Put `src` in the library (or, under `--dry-run`, say where it would go).
fn place_image(src: &Path, lib: &Path, dry_run: bool) -> Result<(PathBuf, Placed), AppError> {
    const CMD: &str = "wall-y set";
    if dry_run {
        let name = src
            .file_name()
            .map_or_else(|| src.to_path_buf(), |n| lib.join(n));
        let placed = if name == src {
            Placed::AlreadyThere
        } else {
            Placed::Copied
        };
        Ok((name, placed))
    } else {
        library::place(src, lib).map_err(|e| match e {
            PlaceError::Conflict(_) => {
                AppError::new("CONFLICT", Exit::Conflict, e.to_string(), CMD)
                    .with_hint("rename the new image, then run wall-y set again")
            }
            PlaceError::BadName(_) | PlaceError::NoName => {
                AppError::new("USAGE", Exit::Usage, e.to_string(), CMD)
            }
            PlaceError::Io(_) => AppError::new("IO", Exit::Failure, e.to_string(), CMD),
        })
    }
}

/// Name `name` in lib/wallpaper.nix. Returns the change record and whether
/// the file's content changed.
fn write_repo(repo: &Path, name: &str, dry_run: bool) -> (desktops::Change, bool) {
    let file = config::wallpaper_nix(repo);
    let change = |outcome: &'static str, detail: String| desktops::Change {
        target: "lib/wallpaper.nix".into(),
        outcome,
        detail,
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            return (
                change("skipped", format!("{}: {e} (use --repo)", file.display())),
                false,
            );
        }
    };
    if config::nix_string(&text, "name").as_deref() == Some(name) {
        return (change("written", "already names this image".into()), false);
    }
    let Some(new) = config::rewrite_name(&text, name) else {
        return (
            change(
                "failed",
                format!("{} has no `name = \"...\";` line", file.display()),
            ),
            false,
        );
    };
    if dry_run {
        return (
            change(
                "planned",
                format!("name = \"{name}\"; in {}", file.display()),
            ),
            true,
        );
    }
    match config::atomic_write(&file, &new) {
        Ok(()) => (change("written", file.display().to_string()), true),
        Err(e) => (change("failed", format!("{e:#}")), false),
    }
}

/// Show the image in the running session, if there is one Wall-Y drives
/// directly (GNOME, Plasma and COSMIC were already written above).
fn apply_live(out: &Out, image: Option<&Path>, dry_run: bool) -> Option<apply::Applied> {
    let session = apply::detect()?;
    if matches!(session, apply::Session::Desktop(_)) {
        return None;
    }
    let fill = out
        .theme
        .background_hex
        .clone()
        .unwrap_or_else(|| "#000000".into());
    match apply::apply(session, image, &fill, dry_run) {
        Ok(a) => Some(a),
        Err(e) => {
            out.say(
                Level::Warn,
                &format!("could not show it in this session: {e:#}"),
            );
            None
        }
    }
}

// --- apply -----------------------------------------------------------------

fn cmd_apply(out: &Out, repo: &Path, a: &ApplyArgs, dry_run: bool) -> Result<(), AppError> {
    const CMD: &str = "wall-y apply";
    let session = apply::detect().ok_or_else(|| {
        AppError::new(
            "NO_SESSION",
            Exit::NotFound,
            "not running inside a graphical session",
            CMD,
        )
        .with_hint("run it from a terminal inside Niri, Margo, LeftWM, GNOME, Plasma or COSMIC")
    })?;
    let image = if a.fill_only {
        None
    } else if let Some(p) = &a.image {
        Some(resolve_image(p, CMD)?)
    } else {
        let c = config::configured(repo).map_err(|e| {
            AppError::new("NOT_FOUND", Exit::NotFound, format!("{e:#}"), CMD)
                .with_hint("wall-y apply <image>")
        })?;
        Some(c.path)
    };
    let fill = match &a.fill {
        Some(f) => f.clone(),
        None => out
            .theme
            .background_hex
            .clone()
            .unwrap_or_else(|| "#000000".into()),
    };
    let applied = apply::apply(session, image.as_deref(), &fill, dry_run).map_err(|e| {
        AppError::new("APPLY_FAILED", Exit::Failure, format!("{e:#}"), CMD)
            .with_hint("wall-y describe")
    })?;
    if applied.shown == "fill" && image.is_some() {
        out.say(Level::Warn, &applied.detail);
    }
    let human = format!("{} ({})\n", applied.shown, applied.detail);
    out.emit(CMD, &applied, dry_run, &human);
    Ok(())
}

// --- tui -------------------------------------------------------------------

fn cmd_tui(out: &Out, repo: &Path, dry_run: bool) -> Result<(), AppError> {
    const CMD: &str = "wall-y tui";
    if out.agent || !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        out.say_hint(
            Level::Warn,
            "the picker needs an interactive terminal; listing instead",
            Some("wall-y list --json"),
        );
        return cmd_list(out, repo);
    }
    let dir = library_or_err(CMD)?;
    let images = library::list(&dir, configured_path(repo).as_deref()).map_err(|e| {
        AppError::new("NOT_FOUND", Exit::NotFound, format!("{e:#}"), CMD)
            .with_hint("wall-y set <path-to-image>")
    })?;
    if images.is_empty() {
        return Err(AppError::new(
            "NOT_FOUND",
            Exit::NotFound,
            format!("no images in {}", dir.display()),
            CMD,
        )
        .with_hint("wall-y set <path-to-image>"));
    }
    let picked = if out.accessible {
        tui::linear(&images)
    } else {
        tui::run(&images, &out.theme)
    };
    let picked = picked.map_err(|e| AppError::new("TUI", Exit::Failure, format!("{e:#}"), CMD))?;
    match picked {
        None => Ok(()),
        Some((tui::Action::Set, path)) => {
            let args = SetArgs {
                image: path,
                desktop: Vec::new(),
                no_repo: false,
                no_desktops: false,
                no_apply: false,
            };
            cmd_set(out, repo, &args, dry_run)
        }
        Some((tui::Action::Apply, path)) => {
            let args = ApplyArgs {
                image: Some(path),
                fill: None,
                fill_only: false,
            };
            cmd_apply(out, repo, &args, dry_run)
        }
    }
}

// --- describe / schema -----------------------------------------------------

fn cmd_describe(out: &Out, repo: &Path) {
    let data = serde_json::json!({
        "tool": "wall-y",
        "display_name": "Wall-Y",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Set the wallpaper on every desktop of ".to_owned() + env!("STEELBORE_OS_NAME"),
        "maintainer": MAINTAINER,
        "website": WEBSITE,
        "profile": if out.agent { "agent" } else { "human" },
        "format": format!("{:?}", out.format).to_ascii_lowercase(),
        "color": out.color,
        "interactive": !out.agent && std::io::stdin().is_terminal(),
        "accessible": out.accessible,
        "theme": { "slug": out.theme.slug, "source": out.theme.source },
        "session": apply::detect(),
        "library": config::library_dir().ok(),
        "checkout": repo,
        "commands": ["list", "get", "set", "apply", "tui", "schema", "describe"],
        "exit_codes": exit_codes(),
    });
    let human = format!(
        "Wall-Y {} — {}\nprofile {}, theme {} (from {})\nlibrary {}\ncheckout {}\n",
        env!("CARGO_PKG_VERSION"),
        WEBSITE,
        data["profile"].as_str().unwrap_or_default(),
        out.theme.slug,
        out.theme.source,
        data["library"].as_str().unwrap_or("-"),
        repo.display(),
    );
    out.emit("wall-y describe", &data, false, &human);
}

fn exit_codes() -> serde_json::Value {
    serde_json::json!({
        "0": "success",
        "1": "failure (including a partial set: some desktops failed)",
        "2": "usage error",
        "3": "not found: image, library, checkout entry, or graphical session",
        "5": "conflict: a different image already has that name in the library",
    })
}

/// The schema payload. Commands' arguments are taken from clap itself, so
/// the schema cannot drift from the parser.
fn schema() -> serde_json::Value {
    let cmd = Cli::command();
    let mut commands = serde_json::Map::new();
    for sub in cmd.get_subcommands() {
        let mut props = serde_json::Map::new();
        let mut required = Vec::new();
        for arg in sub
            .get_arguments()
            .filter(|a| !a.is_global_set() && a.get_id() != "help")
        {
            let id = arg.get_id().as_str().to_owned();
            let takes = arg.get_num_args().is_some_and(|n| n.takes_values());
            let multiple = matches!(arg.get_action(), clap::ArgAction::Append);
            let possible: Vec<String> = arg
                .get_possible_values()
                .iter()
                .map(|v| v.get_name().to_owned())
                .collect();
            let mut item = if !takes {
                serde_json::json!({ "type": "boolean" })
            } else if possible.is_empty() {
                serde_json::json!({ "type": "string" })
            } else {
                serde_json::json!({ "type": "string", "enum": possible })
            };
            if multiple {
                item = serde_json::json!({ "type": "array", "items": item });
            }
            if let Some(help) = arg.get_help() {
                item["description"] = serde_json::Value::from(help.to_string());
            }
            if arg.is_required_set() {
                required.push(id.clone());
            }
            props.insert(id, item);
        }
        commands.insert(
            sub.get_name().to_owned(),
            serde_json::json!({
                "description": sub.get_about().map(ToString::to_string),
                "input_schema": {
                    "$schema": "https://json-schema.org/draft/2020-12/schema",
                    "type": "object",
                    "properties": props,
                    "required": required,
                    "additionalProperties": false,
                },
            }),
        );
    }
    serde_json::json!({
        "tool": "wall-y",
        "global_flags": ["--json", "--format", "--fields", "--dry-run", "--verbose", "--quiet",
            "--no-color", "--color", "--yes", "--accessible", "--theme", "--repo"],
        "commands": commands,
        "exit_codes": exit_codes(),
        "examples": [
            "wall-y list --json",
            "wall-y get --json",
            "wall-y set ~/Downloads/nebula.png --json",
            "wall-y set nebula.png --desktop gnome --dry-run --json",
            "wall-y apply --fill '#000027' --json",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_checks_are_on() {
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
        assert!(
            wrapped.is_err(),
            "overflow checks are off in this build (Standard §3.2.2)"
        );
    }

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn schema_covers_every_command() {
        let s = schema();
        for c in ["list", "get", "set", "apply", "tui", "schema", "describe"] {
            assert!(s["commands"][c].is_object(), "{c}");
        }
        assert_eq!(s["commands"]["set"]["input_schema"]["required"][0], "image");
    }
}

// Rust guideline compliant 2026-05-18
