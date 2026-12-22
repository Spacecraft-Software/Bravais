// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-mime — audit which application opens each file and link type, and
// reassign one live, in every desktop session.
//
//   steelbore-mime audit [--all] [--mime T]   types whose default is risky:
//                                             a browser opening a PDF, an
//                                             unpinned type a browser claims,
//                                             a pin to an app that is gone
//   steelbore-mime apps [--browsers]          what each installed app claims
//                                             and what it is the default for
//   steelbore-mime get TYPE…                  default and claimants of a type
//   steelbore-mime set APP [TYPE…] [--web]    bind types to an app, live
//   steelbore-mime unset TYPE…                drop a live binding
//
// Applications are found by scanning desktop entries at run time, so an app
// installed by Nix, Flatpak or by hand shows up without touching this tool.
// A default is resolved the way the XDG MIME Applications specification says:
// the per-desktop and user `mimeapps.list` files, then the system ones, then
// the first app that claims the type. `~/.config/mimeapps.list` is a
// read-only Home Manager link, so `set` writes the per-desktop file the
// specification reads before it (the same one `app now` writes), and the next
// rebuild removes it: the durable choice is a role in default-apps.nix
// (`app set <role> <slug>`).
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; no `unsafe`.
// Standard §3.2: single-threaded; the whole run is a few directory reads.
//
// Rust guideline compliant 2026-12-22

mod desktop;
mod mimeapps;
mod output;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use desktop::App;
use mimeapps::MimeApps;
use output::{AppError, ColorWhen, Exit, Format, Level, Out};

const ABOUT: &str = "Audit which application opens each file and link type, and reassign one live, in every desktop session.";

/// The record fields of `audit` and `get`, in output order.
const TYPE_FIELDS: [&str; 7] = [
    "mime",
    "default",
    "source",
    "pinned",
    "claimants",
    "browsers",
    "findings",
];
/// The record fields of `apps`, in output order.
const APP_FIELDS: [&str; 6] = [
    "id",
    "name",
    "browser",
    "claims",
    "non_web_claims",
    "default_for",
];

/// Overrides for tests and `--help` examples.
const CONFIG_ENV: &str = "STEELBORE_MIME_CONFIG";
const DIRS_ENV: &str = "STEELBORE_MIME_APPLICATIONS";

/// What `set --web` binds: the types a browser exists for.
const WEB_TYPES: [&str; 4] = [
    "text/html",
    "application/xhtml+xml",
    "x-scheme-handler/http",
    "x-scheme-handler/https",
];

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-mime",
    version,
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "Copyright (C) 2026 Mohamed Hammad & Spacecraft Software  |  License: GPL-3.0-or-later\n",
        env!("STEELBORE_OS_URL")
    ),
    about = ABOUT,
    after_help = concat!(
        "EXAMPLES:\n",
        "  steelbore-mime audit                         Types whose default is risky\n",
        "  steelbore-mime audit --json --fields mime,default,findings\n",
        "  steelbore-mime apps --browsers --json        What each browser claims beyond the web\n",
        "  steelbore-mime get application/pdf           Default and every claimant of PDF\n",
        "  steelbore-mime set cosmic-reader application/pdf\n",
        "  steelbore-mime set brave --web --dry-run     Plan a browser switch, change nothing\n",
        "  steelbore-mime unset application/pdf         Drop the live binding\n",
        "  steelbore-mime schema                        JSON Schema of this command surface\n",
        "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        env!("STEELBORE_OS_URL")
    )
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "this IS the global flag surface the CLI Standard fixes; enums would only rename the same switches"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,

    /// Emit machine-readable JSON (alias for --format json)
    #[arg(long, global = true)]
    json: bool,

    /// Output format
    #[arg(long, global = true, value_enum)]
    format: Option<Format>,

    /// Restrict list records to these fields (comma-separated)
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Vec<String>,

    /// Colour policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(long, global = true)]
    no_color: bool,

    /// Lower the severity floor to info
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    quiet: bool,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// List the types whose default is risky (a browser opening a document,
    /// an unpinned type a browser claims, a pin to an app that is gone)
    Audit {
        /// Every claimed type, findings or not
        #[arg(long)]
        all: bool,
        /// Only these types
        #[arg(long, value_name = "TYPE")]
        mime: Vec<String>,
    },
    /// List the installed apps, what each claims and what it is the default for
    Apps {
        /// Only browsers
        #[arg(long)]
        browsers: bool,
    },
    /// Show the default and the claimants of each type
    Get {
        /// e.g. `application/pdf`, `x-scheme-handler/https`
        #[arg(required = true)]
        types: Vec<String>,
    },
    /// Bind types to an app, live, in every desktop session
    Set {
        /// Desktop id or name, e.g. `cosmic-reader` or `Brave Web Browser`
        app: String,
        /// Types to bind
        types: Vec<String>,
        /// Also bind text/html, xhtml and the http and https schemes
        #[arg(long)]
        web: bool,
        /// Bind even where the app does not claim the type
        #[arg(long)]
        force: bool,
        /// Report what would be written and write nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Drop the live binding of each type (the registry decides again)
    Unset {
        #[arg(required = true)]
        types: Vec<String>,
        /// Report what would be removed and remove nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Emit the JSON Schema of the command surface
    Schema,
    /// Emit a compact capability manifest
    Describe,
}

fn main() -> std::process::ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return usage_error(&e),
    };
    let color = if cli.no_color {
        ColorWhen::Never
    } else {
        cli.color
    };
    let format = if cli.json {
        Some(Format::Json)
    } else {
        cli.format
    };
    let out = Out::resolve(format, color, cli.verbose, cli.quiet);

    // Agent-invoked threat model: reject control characters in every string
    // argument at parse time, before any of them reaches a file name or path.
    if let Some(bad) = std::env::args().skip(1).find(|a| has_control(a)) {
        let code = out.fail(&AppError::new(
            "USAGE",
            Exit::Usage,
            format!("argument {bad:?} contains a control character"),
            "steelbore-mime schema --json   # lists every command and argument",
            "steelbore-mime",
        ));
        return exit_code(code);
    }

    let code = match &cli.command {
        Cmd::Audit { all, mime } => cmd_audit(out, &cli.fields, *all, mime),
        Cmd::Apps { browsers } => cmd_apps(out, &cli.fields, *browsers),
        Cmd::Get { types } => cmd_get(out, &cli.fields, types),
        Cmd::Set {
            app,
            types,
            web,
            force,
            dry_run,
        } => cmd_set(out, app, types, *web, *force, *dry_run),
        Cmd::Unset { types, dry_run } => cmd_unset(out, types, *dry_run),
        Cmd::Schema => cmd_schema(out),
        Cmd::Describe => cmd_describe(out),
    };
    exit_code(code)
}

fn exit_code(code: i32) -> std::process::ExitCode {
    // Exit codes are 0..=5 by construction; the enum has no other values.
    std::process::ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// A parse failure: clap's own text for `--help`/`--version` and for a human,
/// the structured error object (exit 2) for a machine.
fn usage_error(e: &clap::Error) -> std::process::ExitCode {
    use clap::error::ErrorKind;
    if matches!(
        e.kind(),
        ErrorKind::DisplayHelp
            | ErrorKind::DisplayVersion
            | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
    ) {
        let _ = e.print();
        return std::process::ExitCode::from(if e.use_stderr() { 2 } else { 0 });
    }
    let args: Vec<String> = std::env::args().collect();
    let asked = |f: &str| {
        args.iter().any(|a| a == &format!("--format={f}"))
            || args.windows(2).any(|w| w[0] == "--format" && w[1] == f)
    };
    let format = if args.iter().any(|a| a == "--json") || asked("json") {
        Some(Format::Json)
    } else if asked("jsonl") {
        Some(Format::Jsonl)
    } else if asked("human") {
        Some(Format::Human)
    } else {
        None
    };
    let out = Out::resolve(format, ColorWhen::Auto, false, false);
    if out.format == Format::Human {
        let _ = e.print();
        return std::process::ExitCode::from(2);
    }
    let detail = e.to_string();
    let first = detail.lines().next().unwrap_or("invalid arguments");
    out.fail(&AppError::new(
        "USAGE",
        Exit::Usage,
        first.trim_start_matches("error: "),
        "steelbore-mime schema --json   # lists every command, flag and bound",
        &args.join(" "),
    ));
    std::process::ExitCode::from(2)
}

/// Control characters other than tab and newline (0x00–0x08, 0x0B–0x0C,
/// 0x0E–0x1F, 0x7F).
fn has_control(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}'))
}

/// A well-formed `type/subtype`: ASCII letters, digits and `-+._`, no
/// wildcard, no path separators beyond the one slash.
fn valid_mime(s: &str) -> bool {
    let ok = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric())
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '.' | '_'))
    };
    s.len() <= 255 && s.split_once('/').is_some_and(|(a, b)| ok(a) && ok(b))
}

/// Types a browser is *for*; a browser claiming one of these is unremarkable.
fn is_web_type(mime: &str) -> bool {
    mime.starts_with("x-scheme-handler/")
        || matches!(
            mime,
            "text/html"
                | "application/xhtml+xml"
                | "application/xhtml_xml"
                | "application/vnd.mozilla.xul+xml"
                | "application/rss+xml"
                | "application/rdf+xml"
                | "application/atom+xml"
                | "application/x-xpinstall"
                | "application/x-opera-download"
        )
}

// ── the world: apps and mimeapps.list files ──────────────────────────────

struct World {
    apps: Vec<App>,
    files: Vec<(PathBuf, MimeApps)>,
    config_home: Option<PathBuf>,
    desktops: Vec<String>,
}

fn env_nonempty(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

fn config_home() -> Option<PathBuf> {
    env_nonempty(CONFIG_ENV)
        .or_else(|| env_nonempty("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| env_nonempty("HOME").map(|h| Path::new(&h).join(".config")))
}

fn load_world() -> World {
    let app_dirs: Vec<PathBuf> = if let Some(p) = std::env::var_os(DIRS_ENV) {
        std::env::split_paths(&p).collect()
    } else {
        desktop::data_dirs(
            std::env::var("XDG_DATA_HOME").ok().as_deref(),
            std::env::var("XDG_DATA_DIRS").ok().as_deref(),
            std::env::var("HOME").ok().as_deref(),
        )
    };
    let apps = desktop::scan(&app_dirs);
    let desktops = mimeapps::desktops(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref());
    let config_home = config_home();
    let config_dirs: Vec<PathBuf> = std::env::split_paths(
        &std::env::var_os("XDG_CONFIG_DIRS")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "/etc/xdg".into()),
    )
    .collect();
    let paths = mimeapps::search_paths(
        &desktops,
        config_home
            .as_deref()
            .unwrap_or_else(|| Path::new("/nonexistent")),
        &config_dirs,
        &app_dirs,
    );
    let files = paths
        .into_iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            Some((p, mimeapps::parse(&text)))
        })
        .collect();
    World {
        apps,
        files,
        config_home,
        desktops,
    }
}

/// How one type resolves.
#[derive(Debug, PartialEq, Eq)]
struct Resolved {
    app: Option<String>,
    /// The file that decided, or `fallback` (first claimant) or `none`.
    source: String,
    /// True only for an explicit `[Default Applications]` entry.
    pinned: bool,
    /// Pinned ids in `[Default Applications]` whose app is not installed.
    stale: Vec<String>,
}

/// The XDG order: explicit defaults across the files, then added
/// associations, then the first installed app that claims the type.
fn resolve(
    mime: &str,
    files: &[(PathBuf, MimeApps)],
    apps: &[App],
    user_dir: Option<&Path>,
) -> Resolved {
    let installed = |id: &str| apps.iter().any(|a| a.id == id);
    let mut stale = Vec::new();
    for (path, m) in files {
        for id in m.defaults.get(mime).into_iter().flatten() {
            if installed(id) {
                return Resolved {
                    app: Some(id.clone()),
                    source: path.display().to_string(),
                    pinned: true,
                    stale,
                };
            }
            // Only the user's own files can be mistaken: a system file
            // lists several candidates by design and few are installed.
            if user_dir.is_some_and(|d| path.starts_with(d)) {
                stale.push(id.clone());
            }
        }
    }
    for (path, m) in files {
        if let Some(id) = m
            .added
            .get(mime)
            .into_iter()
            .flatten()
            .find(|i| installed(i))
        {
            return Resolved {
                app: Some(id.clone()),
                source: path.display().to_string(),
                pinned: false,
                stale,
            };
        }
    }
    match apps.iter().find(|a| a.claims(mime)) {
        Some(a) => Resolved {
            app: Some(a.id.clone()),
            source: "fallback".to_owned(),
            pinned: false,
            stale,
        },
        None => Resolved {
            app: None,
            source: "none".to_owned(),
            pinned: false,
            stale,
        },
    }
}

/// Every type some app claims or some file pins, sorted.
fn universe(w: &World) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = w
        .apps
        .iter()
        .flat_map(|a| a.mimes.iter().cloned())
        .collect();
    for (_, m) in &w.files {
        all.extend(m.defaults.keys().cloned());
    }
    all
}

fn type_record(w: &World, mime: &str) -> Value {
    let r = resolve(mime, &w.files, &w.apps, w.config_home.as_deref());
    let claimants: Vec<&App> = w.apps.iter().filter(|a| a.claims(mime)).collect();
    let browsers: Vec<&str> = claimants
        .iter()
        .filter(|a| a.browser)
        .map(|a| a.id.as_str())
        .collect();
    let default_is_browser = r
        .app
        .as_deref()
        .and_then(|id| w.apps.iter().find(|a| a.id == id))
        .is_some_and(|a| a.browser);
    let mut findings: Vec<String> = Vec::new();
    if !is_web_type(mime) {
        if default_is_browser && r.pinned {
            findings.push("default-is-browser".to_owned());
        } else if !r.pinned && !browsers.is_empty() {
            findings.push("browser-hijack-risk".to_owned());
        }
    }
    if !r.stale.is_empty() {
        findings.push("stale-pin".to_owned());
    }
    json!({
        "mime": mime,
        "default": r.app,
        "source": r.source,
        "pinned": r.pinned,
        "claimants": claimants.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        "browsers": browsers,
        "findings": findings,
    })
}

fn bad_fields(out: Out, cmd: &str, bad: &str, known: &[&str]) -> i32 {
    out.fail(&AppError::new(
        "USAGE",
        Exit::Usage,
        format!("unknown field {bad:?}; valid fields: {}", known.join(",")),
        format!("{cmd} --json --fields {}", known.join(",")),
        cmd,
    ))
}

fn cell(r: &Value, k: &str) -> String {
    match r.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(true)) => k.to_owned(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Bool(false) | Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn table(records: &[Value], fields: &[String], default_cols: &[&str]) -> String {
    let cols: Vec<&str> = if fields.is_empty() {
        default_cols.to_vec()
    } else {
        fields.iter().map(String::as_str).collect()
    };
    records.iter().fold(String::new(), |mut acc, r| {
        let row: Vec<String> = cols.iter().map(|c| cell(r, c)).collect();
        acc.push_str(&row.join("\t"));
        acc.push('\n');
        acc
    })
}

fn cmd_audit(out: Out, fields: &[String], all: bool, only: &[String]) -> i32 {
    const CMD: &str = "steelbore-mime audit";
    if let Some(bad) = only.iter().find(|m| !valid_mime(m)) {
        return bad_mime(out, CMD, bad);
    }
    let w = load_world();
    let types: Vec<String> = if only.is_empty() {
        universe(&w).into_iter().collect()
    } else {
        only.to_vec()
    };
    let show_all = all || !only.is_empty();
    let records: Vec<Value> = types
        .iter()
        .map(|m| type_record(&w, m))
        .filter(|r| {
            show_all
                || r.get("findings")
                    .and_then(Value::as_array)
                    .is_some_and(|f| !f.is_empty())
        })
        .collect();
    let risky = records
        .iter()
        .filter(|r| {
            r.get("findings")
                .and_then(Value::as_array)
                .is_some_and(|f| !f.is_empty())
        })
        .count();
    let records = match output::select_fields(records, fields, &TYPE_FIELDS) {
        Ok(r) => r,
        Err(bad) => return bad_fields(out, CMD, &bad, &TYPE_FIELDS),
    };
    let human = table(&records, fields, &["mime", "default", "source", "findings"]);
    output::emit_list(out, CMD, &records, &human);
    if risky > 0 {
        out.say(
            Level::Warn,
            &format!(
                "{risky} type(s) with a risky default; pin one with `steelbore-mime set <app> <type>`"
            ),
        );
    } else {
        out.say(Level::Ok, "no risky defaults");
    }
    Exit::Success as i32
}

fn cmd_apps(out: Out, fields: &[String], browsers_only: bool) -> i32 {
    const CMD: &str = "steelbore-mime apps";
    let w = load_world();
    let mut defaults: BTreeMap<String, usize> = BTreeMap::new();
    for m in universe(&w) {
        if let Some(id) = resolve(&m, &w.files, &w.apps, w.config_home.as_deref()).app {
            *defaults.entry(id).or_default() += 1;
        }
    }
    let records: Vec<Value> = w
        .apps
        .iter()
        .filter(|a| !browsers_only || a.browser)
        .filter(|a| !a.mimes.is_empty())
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "browser": a.browser,
                "claims": a.mimes.len(),
                "non_web_claims": a.mimes.iter().filter(|m| !is_web_type(m)).count(),
                "default_for": defaults.get(&a.id).copied().unwrap_or(0),
            })
        })
        .collect();
    let records = match output::select_fields(records, fields, &APP_FIELDS) {
        Ok(r) => r,
        Err(bad) => return bad_fields(out, CMD, &bad, &APP_FIELDS),
    };
    let human = table(
        &records,
        fields,
        &["id", "name", "browser", "claims", "default_for"],
    );
    output::emit_list(out, CMD, &records, &human);
    Exit::Success as i32
}

fn bad_mime(out: Out, cmd: &str, bad: &str) -> i32 {
    out.fail(&AppError::new(
        "USAGE",
        Exit::Usage,
        format!("{bad:?} is not a MIME type (expected type/subtype, e.g. application/pdf)"),
        "steelbore-mime audit --all --json --fields mime   # every known type",
        cmd,
    ))
}

fn cmd_get(out: Out, fields: &[String], types: &[String]) -> i32 {
    const CMD: &str = "steelbore-mime get";
    if let Some(bad) = types.iter().find(|m| !valid_mime(m)) {
        return bad_mime(out, CMD, bad);
    }
    let w = load_world();
    let records: Vec<Value> = types.iter().map(|m| type_record(&w, m)).collect();
    let records = match output::select_fields(records, fields, &TYPE_FIELDS) {
        Ok(r) => r,
        Err(bad) => return bad_fields(out, CMD, &bad, &TYPE_FIELDS),
    };
    let human = table(&records, fields, &["mime", "default", "source", "findings"]);
    output::emit_list(out, CMD, &records, &human);
    Exit::Success as i32
}

// ── writing ──────────────────────────────────────────────────────────────

/// MIME type to desktop ids, as one `mimeapps.list` section holds them.
type Defaults = BTreeMap<String, Vec<String>>;

/// Why a per-desktop file cannot be changed.
#[derive(Debug)]
enum WriteError {
    /// A file this tool does not own sits at the path.
    Foreign(PathBuf),
    Io(std::io::Error),
}

impl From<std::io::Error> for WriteError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Apply `edit` to the defaults of the override file at `path`. Returns the
/// new defaults and whether anything changed; writes only when `write` and
/// something changed, through a temporary file and a rename so a reader
/// never sees half a file. An emptied file is removed.
fn edit_override(
    path: &Path,
    write: bool,
    edit: &dyn Fn(&mut Defaults),
) -> Result<bool, WriteError> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => {
            if !mimeapps::is_ours(&text) {
                return Err(WriteError::Foreign(path.to_owned()));
            }
            Some(text)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let before = existing
        .as_deref()
        .map(|t| mimeapps::parse(t).defaults)
        .unwrap_or_default();
    let mut after = before.clone();
    edit(&mut after);
    let changed = before != after;
    if write && changed {
        if after.is_empty() {
            std::fs::remove_file(path)?;
        } else {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("list.tmp");
            std::fs::write(&tmp, mimeapps::render_override(&after))?;
            std::fs::rename(&tmp, path)?;
        }
    }
    Ok(changed)
}

/// The per-desktop files to write: one per session desktop.
fn override_paths(w: &World) -> Vec<PathBuf> {
    let Some(home) = &w.config_home else {
        return Vec::new();
    };
    w.desktops
        .iter()
        .map(|d| home.join(format!("{d}-mimeapps.list")))
        .collect()
}

fn no_target(out: Out, cmd: &str) -> i32 {
    out.fail(&AppError::new(
        "USAGE",
        Exit::Usage,
        "no session desktop to write for: XDG_CURRENT_DESKTOP is empty or no config directory is known",
        format!("XDG_CURRENT_DESKTOP=COSMIC {cmd}"),
        cmd,
    ))
}

fn foreign(out: Out, cmd: &str, path: &Path) -> i32 {
    out.fail(&AppError::new(
        "CONFLICT",
        Exit::Conflict,
        format!(
            "{} exists and was not written by steelbore-mime or `app now`; it was left alone",
            path.display()
        ),
        format!(
            "steelbore-mime get application/pdf --json   # then move {} aside, or edit it by hand",
            path.display()
        ),
        cmd,
    ))
}

fn io_failure(out: Out, cmd: &str, e: &std::io::Error) -> i32 {
    out.fail(&AppError::new(
        "IO",
        Exit::Failure,
        format!("cannot write the override file: {e}"),
        "steelbore-mime set --dry-run   # shows the files it would write",
        cmd,
    ))
}

fn cmd_set(out: Out, app: &str, types: &[String], web: bool, force: bool, dry_run: bool) -> i32 {
    const CMD: &str = "steelbore-mime set";
    let mut wanted: Vec<String> = types.to_vec();
    if web {
        wanted.extend(WEB_TYPES.iter().map(|s| (*s).to_owned()));
    }
    wanted.sort();
    wanted.dedup();
    if wanted.is_empty() {
        return out.fail(&AppError::new(
            "USAGE",
            Exit::Usage,
            "no type given: name at least one MIME type, or pass --web",
            "steelbore-mime set <app> application/pdf",
            CMD,
        ));
    }
    if let Some(bad) = wanted.iter().find(|m| !valid_mime(m)) {
        return bad_mime(out, CMD, bad);
    }
    let w = load_world();
    let Some(target) = desktop::find(&w.apps, app) else {
        return out.fail(&AppError::new(
            "NOT_FOUND",
            Exit::NotFound,
            format!("no installed app matches {app:?}"),
            "steelbore-mime apps --json --fields id,name",
            CMD,
        ));
    };
    if !force {
        let missing: Vec<&str> = wanted
            .iter()
            .filter(|m| !target.claims(m))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            return out.fail(&AppError::new(
                "USAGE",
                Exit::Usage,
                format!("{} does not claim: {}", target.id, missing.join(", ")),
                format!("steelbore-mime set {app} {} --force", missing.join(" ")),
                CMD,
            ));
        }
    }
    let paths = override_paths(&w);
    if paths.is_empty() {
        return no_target(out, "steelbore-mime set");
    }
    let id = target.id.clone();
    let edit = |d: &mut BTreeMap<String, Vec<String>>| {
        for m in &wanted {
            d.insert(m.clone(), vec![id.clone()]);
        }
    };
    let mut changed_any = false;
    for p in &paths {
        match edit_override(p, !dry_run, &edit) {
            Ok(c) => changed_any |= c,
            Err(WriteError::Foreign(f)) => return foreign(out, CMD, &f),
            Err(WriteError::Io(e)) => return io_failure(out, CMD, &e),
        }
    }
    let record = json!({
        "app": target.id,
        "types": wanted,
        "files": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "changed": changed_any,
        "dry_run": dry_run,
        "lasts_until": "next rebuild",
    });
    let human = format!(
        "{} {} -> {}\n",
        if dry_run { "would bind" } else { "bound" },
        wanted.join(" "),
        target.id
    );
    out.emit(CMD, &record, &human);
    if !dry_run {
        out.say(
            Level::Info,
            "live until the next rebuild; a durable PDF viewer is `app set pdfViewer <slug>`",
        );
    }
    Exit::Success as i32
}

fn cmd_unset(out: Out, types: &[String], dry_run: bool) -> i32 {
    const CMD: &str = "steelbore-mime unset";
    if let Some(bad) = types.iter().find(|m| !valid_mime(m)) {
        return bad_mime(out, CMD, bad);
    }
    let w = load_world();
    let paths = override_paths(&w);
    if paths.is_empty() {
        return no_target(out, CMD);
    }
    let edit = |d: &mut BTreeMap<String, Vec<String>>| {
        for m in types {
            d.remove(m);
        }
    };
    let mut changed_any = false;
    for p in &paths {
        match edit_override(p, !dry_run, &edit) {
            Ok(c) => changed_any |= c,
            Err(WriteError::Foreign(f)) => return foreign(out, CMD, &f),
            Err(WriteError::Io(e)) => return io_failure(out, CMD, &e),
        }
    }
    let record = json!({
        "types": types,
        "files": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "changed": changed_any,
        "dry_run": dry_run,
    });
    let human = format!(
        "{} {}\n",
        if dry_run { "would drop" } else { "dropped" },
        types.join(" ")
    );
    out.emit(CMD, &record, &human);
    Exit::Success as i32
}

fn cmd_schema(out: Out) -> i32 {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "steelbore-mime",
        "description": ABOUT,
        "commands": {
            "steelbore-mime audit": {
                "description": "Types whose default is risky; --all lists every claimed type; read-only",
                "flags": { "--all": { "type": "boolean" }, "--mime": { "type": "array", "items": { "type": "string" } } },
                "record": { "mime": "string", "default": "string|null", "source": "string", "pinned": "boolean", "claimants": "array", "browsers": "array", "findings": "array" },
                "findings": {
                    "default-is-browser": "a browser is the default for a type that is not a web type",
                    "browser-hijack-risk": "nothing pins the type and a browser claims it, so a file manager may open the browser",
                    "stale-pin": "a mimeapps.list default names an app that is not installed"
                }
            },
            "steelbore-mime apps": {
                "description": "Installed apps with their claims; read-only",
                "flags": { "--browsers": { "type": "boolean" } },
                "record": { "id": "string", "name": "string", "browser": "boolean", "claims": "integer", "non_web_claims": "integer", "default_for": "integer" }
            },
            "steelbore-mime get": {
                "description": "Default and claimants of each type; read-only",
                "args": { "types": { "type": "array", "items": { "type": "string" }, "minItems": 1 } }
            },
            "steelbore-mime set": {
                "description": "Bind types to an app in every session desktop's override file; idempotent",
                "args": { "app": { "type": "string" }, "types": { "type": "array", "items": { "type": "string" } } },
                "flags": { "--web": { "type": "boolean" }, "--force": { "type": "boolean" }, "--dry-run": { "type": "boolean" } },
                "record": { "app": "string", "types": "array", "files": "array", "changed": "boolean", "dry_run": "boolean", "lasts_until": "string" }
            },
            "steelbore-mime unset": {
                "description": "Drop live bindings; idempotent",
                "args": { "types": { "type": "array", "items": { "type": "string" }, "minItems": 1 } },
                "flags": { "--dry-run": { "type": "boolean" } },
                "record": { "types": "array", "files": "array", "changed": "boolean", "dry_run": "boolean" }
            },
            "steelbore-mime schema": { "description": "This document" },
            "steelbore-mime describe": { "description": "Capability manifest" }
        },
        "global_flags": ["--json", "--format human|json|jsonl", "--fields", "--color", "--no-color", "--verbose", "--quiet"],
        "environment": {
            "STEELBORE_MIME_CONFIG": "config directory instead of $XDG_CONFIG_HOME (tests)",
            "STEELBORE_MIME_APPLICATIONS": "colon-separated applications directories to scan instead of the XDG ones (tests)",
            "XDG_CURRENT_DESKTOP": "the session desktops the override files are written for"
        },
        "exit_codes": {
            "0": "success",
            "1": "general failure (cannot write an override file)",
            "2": "usage error (bad type, unknown field, app does not claim the type, no session desktop)",
            "3": "not found (no installed app matches)",
            "5": "conflict (an override file exists that this tool does not own)"
        }
    });
    out.emit("steelbore-mime schema", &schema, &format!("{schema:#}\n"));
    Exit::Success as i32
}

fn cmd_describe(out: Out) -> i32 {
    let manifest = json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "summary": ABOUT,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": ["mime-audit", "app-claims", "default-lookup", "live-default-set", "live-default-unset"],
        "reads": ["$XDG_DATA_HOME/applications", "$XDG_DATA_DIRS/applications", "mimeapps.list files in the XDG config and data dirs"],
        "writes": ["$XDG_CONFIG_HOME/<desktop>-mimeapps.list (only files carrying the app-now marker)"],
        "privileges": "none",
    });
    out.emit(
        "steelbore-mime describe",
        &manifest,
        &format!("{manifest:#}\n"),
    );
    Exit::Success as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn app(id: &str, mimes: &[&str], browser: bool) -> App {
        App {
            id: id.to_owned(),
            name: id.to_owned(),
            exec: "x".to_owned(),
            mimes: mimes.iter().map(|m| (*m).to_owned()).collect(),
            browser,
        }
    }

    fn file(path: &str, text: &str) -> (PathBuf, MimeApps) {
        (PathBuf::from(path), mimeapps::parse(text))
    }

    fn world(files: Vec<(PathBuf, MimeApps)>, apps: Vec<App>) -> World {
        World {
            apps,
            files,
            config_home: None,
            desktops: vec![],
        }
    }

    #[test]
    fn the_flag_surface_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn an_explicit_default_beats_a_claimant_and_names_its_file() {
        let apps = vec![
            app("brave.desktop", &["application/pdf"], true),
            app("r.desktop", &["application/pdf"], false),
        ];
        let files = vec![file(
            "/c/mimeapps.list",
            "[Default Applications]\napplication/pdf=r.desktop;\n",
        )];
        let r = resolve("application/pdf", &files, &apps, Some(Path::new("/c")));
        assert_eq!(r.app.as_deref(), Some("r.desktop"));
        assert!(r.pinned);
        assert_eq!(r.source, "/c/mimeapps.list");
    }

    #[test]
    fn an_unpinned_type_falls_back_to_the_first_claimant() {
        let apps = vec![
            app("brave.desktop", &["application/pdf"], true),
            app("r.desktop", &["application/pdf"], false),
        ];
        let r = resolve("application/pdf", &[], &apps, None);
        assert_eq!(r.app.as_deref(), Some("brave.desktop"));
        assert!(!r.pinned);
        assert_eq!(r.source, "fallback");
    }

    #[test]
    fn a_pin_to_a_missing_app_is_stale_and_skipped() {
        let apps = vec![app("r.desktop", &["application/pdf"], false)];
        let files = vec![file(
            "/c/mimeapps.list",
            "[Default Applications]\napplication/pdf=gone.desktop;r.desktop;\n",
        )];
        let r = resolve("application/pdf", &files, &apps, Some(Path::new("/c")));
        assert_eq!(r.app.as_deref(), Some("r.desktop"));
        assert_eq!(r.stale, vec!["gone.desktop"]);
    }

    #[test]
    fn the_per_desktop_file_listed_first_wins() {
        let apps = vec![
            app("a.desktop", &["x/y"], false),
            app("b.desktop", &["x/y"], false),
        ];
        let files = vec![
            file(
                "/c/cosmic-mimeapps.list",
                "[Default Applications]\nx/y=b.desktop;\n",
            ),
            file(
                "/c/mimeapps.list",
                "[Default Applications]\nx/y=a.desktop;\n",
            ),
        ];
        assert_eq!(
            resolve("x/y", &files, &apps, None).app.as_deref(),
            Some("b.desktop")
        );
    }

    #[test]
    fn an_unpinned_browser_claim_on_a_document_is_flagged_and_a_pin_clears_it() {
        let apps = vec![
            app("brave.desktop", &["application/pdf", "text/html"], true),
            app("r.desktop", &["application/pdf"], false),
        ];
        let w = world(vec![], apps.clone());
        let f = type_record(&w, "application/pdf");
        assert_eq!(f["findings"], json!(["browser-hijack-risk"]));
        assert_eq!(type_record(&w, "text/html")["findings"], json!([]));
        let pinned = world(
            vec![file(
                "/c/m.list",
                "[Default Applications]\napplication/pdf=r.desktop;\n",
            )],
            apps,
        );
        assert_eq!(
            type_record(&pinned, "application/pdf")["findings"],
            json!([])
        );
    }

    #[test]
    fn a_browser_pinned_for_a_document_is_flagged() {
        let apps = vec![app("brave.desktop", &["application/pdf"], true)];
        let w = world(
            vec![file(
                "/c/m.list",
                "[Default Applications]\napplication/pdf=brave.desktop;\n",
            )],
            apps,
        );
        assert_eq!(
            type_record(&w, "application/pdf")["findings"],
            json!(["default-is-browser"])
        );
    }

    #[test]
    fn mime_syntax_is_checked() {
        assert!(valid_mime("application/pdf"));
        assert!(valid_mime("x-scheme-handler/https"));
        assert!(valid_mime("application/vnd.oasis.opendocument.text"));
        assert!(!valid_mime("pdf"));
        assert!(!valid_mime("../etc/passwd"));
        assert!(!valid_mime("a/b/c"));
        assert!(!valid_mime("text/*"));
        assert!(!valid_mime("a/b;c"));
        assert!(!valid_mime("../x"));
        assert!(!valid_mime("a/"));
    }

    #[test]
    fn control_characters_are_caught_and_plain_text_is_not() {
        assert!(has_control("a\u{0}b"));
        assert!(has_control("a\u{1b}[0m"));
        assert!(!has_control("application/pdf"));
    }

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("stb-mime-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap_or_default();
        d
    }

    #[test]
    fn set_is_idempotent_and_unset_removes_the_file() {
        let dir = scratch("rw");
        let p = dir.join("cosmic-mimeapps.list");
        let set = |d: &mut BTreeMap<String, Vec<String>>| {
            d.insert("application/pdf".to_owned(), vec!["r.desktop".to_owned()]);
        };
        assert!(matches!(edit_override(&p, true, &set), Ok(true)));
        assert!(
            matches!(edit_override(&p, true, &set), Ok(false)),
            "second run changes nothing"
        );
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        assert!(mimeapps::is_ours(&text));
        let unset = |d: &mut BTreeMap<String, Vec<String>>| {
            d.remove("application/pdf");
        };
        assert!(matches!(edit_override(&p, true, &unset), Ok(true)));
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let dir = scratch("dry");
        let p = dir.join("kde-mimeapps.list");
        let set = |d: &mut BTreeMap<String, Vec<String>>| {
            d.insert("a/b".to_owned(), vec!["r.desktop".to_owned()]);
        };
        assert!(matches!(edit_override(&p, false, &set), Ok(true)));
        assert!(!p.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hand_written_file_is_never_touched() {
        let dir = scratch("foreign");
        let p = dir.join("kde-mimeapps.list");
        std::fs::write(&p, "[Default Applications]\na/b=x.desktop;\n").unwrap_or_default();
        let set = |d: &mut BTreeMap<String, Vec<String>>| {
            d.insert("a/b".to_owned(), vec!["r.desktop".to_owned()]);
        };
        assert!(matches!(
            edit_override(&p, true, &set),
            Err(WriteError::Foreign(_))
        ));
        assert_eq!(
            std::fs::read_to_string(&p).unwrap_or_default(),
            "[Default Applications]\na/b=x.desktop;\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Standard §3.2.2: fails when this build has overflow checks off.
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
    fn an_unknown_subcommand_is_a_usage_error() {
        assert!(Cli::try_parse_from(["steelbore-mime", "frobnicate"]).is_err());
    }
}
