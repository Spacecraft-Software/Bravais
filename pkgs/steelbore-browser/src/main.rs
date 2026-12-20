// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-browser — open the saved browser on a key, and change which one
// that is without a rebuild.
//
//   steelbore-browser open [URL…]     start the saved browser (what F12 runs)
//   steelbore-browser pick            choose from the installed browsers in rofi,
//                                     save the choice and open it (Shift+F12)
//   steelbore-browser set ID|default  save a choice from a script
//   steelbore-browser list            the installed browsers, as JSON for agents
//   steelbore-browser status          which one F12 would open
//
// The saved choice is one line, a desktop id, in
// `$XDG_CONFIG_HOME/steelbore/browser` (absent = follow the system default,
// the `x-scheme-handler/https` handler). The browsers themselves are found
// by scanning desktop entries (desktop.rs) at run time, so a browser installed
// by Nix, Flatpak or by hand shows up without touching this tool or the
// flake. No daemon: every key press is one short process.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; no `unsafe`.
// Standard §3.2: single-threaded.
//
// Rust guideline compliant 2026-12-20

mod desktop;
mod output;

use std::io::Write as _;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use desktop::Browser;
use output::{AppError, ColorWhen, Exit, Format, Level, Out};

const ABOUT: &str = "Open the saved browser on a key, and pick which installed browser that is, live and in every desktop session.";

/// The record fields of `list`, in output order.
const FIELDS: [&str; 5] = ["id", "name", "exec", "saved", "default"];

/// Store paths from Nix when packaged; bare names for a `cargo build`.
const ROFI: &str = match option_env!("STEELBORE_ROFI") {
    Some(p) => p,
    None => "rofi",
};
const NOTIFY_SEND: &str = match option_env!("STEELBORE_NOTIFY_SEND") {
    Some(p) => p,
    None => "notify-send",
};
const XDG_MIME: &str = match option_env!("STEELBORE_XDG_MIME") {
    Some(p) => p,
    None => "xdg-mime",
};

/// Overrides for tests and `--help` examples.
const CONFIG_ENV: &str = "STEELBORE_BROWSER_CONFIG";
const DIRS_ENV: &str = "STEELBORE_BROWSER_APPLICATIONS";

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-browser",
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
        "  steelbore-browser open                      Start the saved browser (F12)\n",
        "  steelbore-browser open https://example.org  Open a link in it\n",
        "  steelbore-browser pick                      Choose in rofi, save, open (Shift+F12)\n",
        "  steelbore-browser set opera                 Save by id or name; `set default` follows the system\n",
        "  steelbore-browser list --json               [{\"id\":\"brave-browser.desktop\",\"saved\":false,...}]\n",
        "  steelbore-browser status --json             {\"saved\":null,\"browser\":{...},\"default\":{...}}\n",
        "  steelbore-browser schema                    JSON Schema of this command surface\n",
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

    /// Restrict `list` records to these fields (comma-separated)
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
    /// Start the saved browser (the system default when none is saved)
    Open {
        /// Links to open in it
        urls: Vec<String>,
        /// Report what would start and start nothing
        #[arg(long)]
        dry_run: bool,
    },
    /// Choose an installed browser in rofi, save it and open it
    Pick {
        /// Save the choice but do not start the browser
        #[arg(long)]
        no_launch: bool,
        /// Do not send a desktop notification
        #[arg(long)]
        no_notify: bool,
        /// Report the choices and save nothing (no menu is shown)
        #[arg(long)]
        dry_run: bool,
    },
    /// Save a browser by desktop id or name, or `default` to follow the system
    Set {
        /// e.g. `opera`, `com.opera.Opera.desktop`, `BrowserOS`, or `default`
        browser: String,
        /// Report what would be saved and save nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not send a desktop notification
        #[arg(long)]
        no_notify: bool,
    },
    /// List the installed browsers
    List,
    /// Show which browser `open` would start
    Status,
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
    // argument at parse time, before any of them reaches argv or a file.
    if let Some(bad) = std::env::args().skip(1).find(|a| has_control(a)) {
        let code = out.fail(&AppError::new(
            "USAGE",
            Exit::Usage,
            format!("argument {bad:?} contains a control character"),
            "steelbore-browser schema --json   # lists every command and argument",
            "steelbore-browser",
        ));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "exit 2"
        )]
        return std::process::ExitCode::from(code as u8);
    }

    let code = match &cli.command {
        Cmd::Open { urls, dry_run } => cmd_open(out, urls, *dry_run),
        Cmd::Pick {
            no_launch,
            no_notify,
            dry_run,
        } => cmd_pick(out, *no_launch, *no_notify, *dry_run),
        Cmd::Set {
            browser,
            dry_run,
            no_notify,
        } => cmd_set(out, browser, *dry_run, *no_notify),
        Cmd::List => cmd_list(out, &cli.fields),
        Cmd::Status => cmd_status(out),
        Cmd::Schema => cmd_schema(out),
        Cmd::Describe => cmd_describe(out),
    };

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "exit codes are 0..=4 by construction; the enum has no other values"
    )]
    std::process::ExitCode::from(code as u8)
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
        "steelbore-browser schema --json   # lists every command, flag and bound",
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

/// Drop `null` members, so an absent value costs no tokens.
fn strip_nulls(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, strip_nulls(v)))
                .collect(),
        ),
        other => other,
    }
}

// ── state ────────────────────────────────────────────────────────────────

fn config_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(CONFIG_ENV) {
        return Some(PathBuf::from(p));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("steelbore").join("browser"))
}

/// The saved desktop id, if any.
fn saved_id() -> Option<String> {
    let text = std::fs::read_to_string(config_path()?).ok()?;
    let id = text.lines().next()?.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

fn save(id: Option<&str>) -> std::io::Result<()> {
    let Some(path) = config_path() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "neither XDG_CONFIG_HOME nor HOME is set",
        ));
    };
    match id {
        Some(id) => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // Write beside, then rename: a key press never reads half a line.
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, format!("{id}\n"))?;
            std::fs::rename(tmp, path)
        }
        None => match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

fn installed() -> Vec<Browser> {
    let dirs = if let Some(p) = std::env::var_os(DIRS_ENV) {
        std::env::split_paths(&p).collect()
    } else {
        desktop::data_dirs(
            std::env::var("XDG_DATA_HOME").ok().as_deref(),
            std::env::var("XDG_DATA_DIRS").ok().as_deref(),
            std::env::var("HOME").ok().as_deref(),
        )
    };
    desktop::scan(&dirs)
}

/// The desktop id the system opens `https:` links with.
fn system_default() -> Option<String> {
    let o = Command::new(XDG_MIME)
        .args(["query", "default", "x-scheme-handler/https"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let id = String::from_utf8_lossy(&o.stdout).trim().to_owned();
    (o.status.success() && !id.is_empty()).then_some(id)
}

/// Match `query` to an installed browser: the id with or without `.desktop`,
/// the name, or a unique name prefix, ignoring case.
fn find<'a>(list: &'a [Browser], query: &str) -> Option<&'a Browser> {
    let q = query.trim().to_lowercase();
    let q = q.trim_end_matches(".desktop");
    let key = |b: &Browser| b.id.trim_end_matches(".desktop").to_lowercase();
    list.iter()
        .find(|b| key(b) == q || b.name.to_lowercase() == q)
        .or_else(|| {
            let mut hits = list
                .iter()
                .filter(|b| b.name.to_lowercase().starts_with(q) || key(b).starts_with(q));
            let first = hits.next()?;
            hits.next().is_none().then_some(first)
        })
}

/// What `open` starts: the saved browser when it is still installed, else the
/// system default. The second value says why it is not the saved one.
struct Resolved {
    browser: Browser,
    from_default: bool,
    stale: Option<String>,
}

fn resolve(list: &[Browser]) -> Option<Resolved> {
    let saved = saved_id();
    let stale = match &saved {
        Some(id) => {
            if let Some(b) = find(list, id) {
                return Some(Resolved {
                    browser: b.clone(),
                    from_default: false,
                    stale: None,
                });
            }
            Some(id.clone())
        }
        None => None,
    };
    let id = system_default()?;
    let browser = find(list, &id)?.clone();
    Some(Resolved {
        browser,
        from_default: true,
        stale,
    })
}

fn browser_json(b: &Browser) -> Value {
    json!({ "id": b.id, "name": b.name, "exec": b.exec })
}

fn not_found(out: Out, command: &str) -> i32 {
    out.fail(&AppError::new(
        "NOT_FOUND",
        Exit::NotFound,
        "no browser to open: none is saved and the system default is not an installed browser",
        "steelbore-browser pick   # choose one; `steelbore-browser list --json` shows what is installed",
        command,
    ))
}

// ── commands ─────────────────────────────────────────────────────────────

fn spawn_detached(argv: &[String]) -> std::io::Result<()> {
    let Some((prog, rest)) = argv.split_first() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "empty Exec line",
        ));
    };
    // Its own process group, so it outlives the key binding that started it.
    Command::new(prog)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

fn launch(out: Out, b: &Browser, urls: &[String], command: &str) -> Result<Vec<String>, i32> {
    let argv = desktop::build_argv(&b.exec, urls);
    match spawn_detached(&argv) {
        Ok(()) => Ok(argv),
        Err(e) => Err(out.fail(&AppError::new(
            "FAILURE",
            Exit::Failure,
            format!("cannot start {} ({}): {e}", b.name, argv.join(" ")),
            "steelbore-browser list --json   # check the exec line, or pick another with `steelbore-browser pick`",
            command,
        ))),
    }
}

fn cmd_open(out: Out, urls: &[String], dry_run: bool) -> i32 {
    const CMD: &str = "steelbore-browser open";
    let list = installed();
    let Some(r) = resolve(&list) else {
        return not_found(out, CMD);
    };
    if let Some(id) = &r.stale {
        out.say(
            Level::Warn,
            &format!("saved browser {id} is not installed; using the system default"),
        );
    }
    let argv = if dry_run {
        desktop::build_argv(&r.browser.exec, urls)
    } else {
        match launch(out, &r.browser, urls, CMD) {
            Ok(a) => a,
            Err(code) => return code,
        }
    };
    let record = json!({
        "browser": browser_json(&r.browser),
        "from_default": r.from_default,
        "argv": argv,
        "started": !dry_run,
    });
    out.emit(CMD, &record, &format!("{}\n", r.browser.name));
    Exit::Success as i32
}

fn cmd_set(out: Out, query: &str, dry_run: bool, no_notify: bool) -> i32 {
    const CMD: &str = "steelbore-browser set";
    let list = installed();
    let (id, label): (Option<String>, String) = if query.eq_ignore_ascii_case("default") {
        (None, "the system default".to_owned())
    } else if let Some(b) = find(&list, query) {
        (Some(b.id.clone()), b.name.clone())
    } else {
        return out.fail(&AppError::new(
            "NOT_FOUND",
            Exit::NotFound,
            format!("no installed browser matches {query:?}"),
            list.first().map_or_else(
                || "steelbore-browser list --json   # no browser is installed".to_owned(),
                |first| {
                    format!(
                        "steelbore-browser set {}   # installed: {}",
                        first.id,
                        list.iter()
                            .map(|b| b.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                },
            ),
            CMD,
        ));
    };
    if !dry_run {
        if let Err(e) = save(id.as_deref()) {
            return out.fail(&AppError::new(
                "FAILURE",
                Exit::Failure,
                format!("cannot save the choice: {e}"),
                "steelbore-browser status --json",
                CMD,
            ));
        }
        if !no_notify {
            notify(out, &format!("Browser: {label}"));
        }
    }
    let record = strip_nulls(json!({ "saved": id, "changed": !dry_run }));
    out.emit(CMD, &record, &format!("{label}\n"));
    Exit::Success as i32
}

fn cmd_pick(out: Out, no_launch: bool, no_notify: bool, dry_run: bool) -> i32 {
    const CMD: &str = "steelbore-browser pick";
    let list = installed();
    if list.is_empty() {
        return not_found(out, CMD);
    }
    let current = resolve(&list).map(|r| r.browser.id);
    let saved = saved_id();
    let sys = system_default().and_then(|id| find(&list, &id).map(|b| b.name.clone()));

    // Row 0 follows the system; the rest are the browsers, the one in force
    // marked so it is plain which F12 opens now.
    let mut rows = vec![format!(
        "System default{}{}",
        sys.as_deref()
            .map(|n| format!(" ({n})"))
            .unwrap_or_default(),
        if saved.is_none() { "  ●" } else { "" }
    )];
    rows.extend(list.iter().map(|b| {
        if saved.as_deref().and_then(|s| find(&list, s)).map(|x| &x.id) == Some(&b.id) {
            format!("{}  ●", b.name)
        } else {
            b.name.clone()
        }
    }));
    if dry_run {
        let record = strip_nulls(json!({ "choices": rows, "current": current, "saved": saved }));
        out.emit(CMD, &record, &format!("{}\n", rows.join("\n")));
        return Exit::Success as i32;
    }

    let selected_row = saved
        .as_deref()
        .and_then(|s| {
            list.iter()
                .position(|b| find(&list, s).map(|x| &x.id) == Some(&b.id))
        })
        .map_or(0, |i| i + 1);
    let index = match run_rofi(&rows, selected_row) {
        Ok(Some(i)) => i,
        // Escape or a click outside is a normal way to leave: nothing changes.
        Ok(None) => {
            out.emit(
                CMD,
                &json!({ "cancelled": true, "changed": false }),
                "cancelled\n",
            );
            return Exit::Success as i32;
        }
        Err(e) => {
            return out.fail(&AppError::new(
                "FAILURE",
                Exit::Failure,
                format!("rofi failed: {e}"),
                "steelbore-browser set default --no-notify   # saves a choice without the menu",
                CMD,
            ))
        }
    };
    let chosen = if index == 0 {
        None
    } else {
        list.get(index - 1)
    };
    if let Err(e) = save(chosen.map(|b| b.id.as_str())) {
        return out.fail(&AppError::new(
            "FAILURE",
            Exit::Failure,
            format!("cannot save the choice: {e}"),
            "steelbore-browser status --json",
            CMD,
        ));
    }
    let label = chosen.map_or_else(|| "system default".to_owned(), |b| b.name.clone());
    if !no_notify {
        notify(out, &format!("Browser: {label}"));
    }
    let mut started = false;
    if !no_launch {
        if let Some(r) = resolve(&list) {
            if let Err(code) = launch(out, &r.browser, &[], CMD) {
                return code;
            }
            started = true;
        }
    }
    let record = strip_nulls(
        json!({ "cancelled": false, "changed": true, "saved": chosen.map(|b| b.id.clone()), "started": started }),
    );
    out.emit(CMD, &record, &format!("{label}\n"));
    Exit::Success as i32
}

/// Show `rows` in rofi with `selected` highlighted; the chosen row's index,
/// or `None` when the menu was dismissed.
fn run_rofi(rows: &[String], selected: usize) -> std::io::Result<Option<usize>> {
    let mut child = Command::new(ROFI)
        .args([
            "-dmenu",
            "-i",
            "-p",
            "Browser",
            "-no-custom",
            "-format",
            "i",
        ])
        .args(["-selected-row", &selected.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(rows.join("\n").as_bytes())?;
    }
    let result = child.wait_with_output()?;
    let index = String::from_utf8_lossy(&result.stdout).trim().parse().ok();
    Ok(index.filter(|_| result.status.success()))
}

fn cmd_list(out: Out, fields: &[String]) -> i32 {
    const CMD: &str = "steelbore-browser list";
    let list = installed();
    let saved = saved_id().and_then(|s| find(&list, &s).map(|b| b.id.clone()));
    let sys = system_default();
    let records: Vec<Value> = list
        .iter()
        .map(|b| {
            json!({
                "id": b.id,
                "name": b.name,
                "exec": b.exec,
                "saved": saved.as_deref() == Some(b.id.as_str()),
                "default": sys.as_deref() == Some(b.id.as_str()),
            })
        })
        .collect();
    let records = match output::select_fields(records, fields, &FIELDS) {
        Ok(r) => r,
        Err(bad) => {
            return out.fail(&AppError::new(
                "USAGE",
                Exit::Usage,
                format!("unknown field {bad:?}; valid fields: {}", FIELDS.join(",")),
                format!("{CMD} --json --fields {}", FIELDS.join(",")),
                CMD,
            ))
        }
    };
    let human: String = records.iter().fold(String::new(), |mut acc, r| {
        let cell = |k: &str| match r.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Bool(true)) => k.to_owned(),
            Some(Value::Bool(false)) | None => String::new(),
            Some(other) => other.to_string(),
        };
        let cols = if fields.is_empty() {
            vec![cell("id"), cell("name"), cell("saved"), cell("default")]
        } else {
            fields.iter().map(|f| cell(f)).collect()
        };
        acc.push_str(&cols.join("\t"));
        acc.push('\n');
        acc
    });
    output::emit_list(out, CMD, &records, &human);
    Exit::Success as i32
}

fn cmd_status(out: Out) -> i32 {
    const CMD: &str = "steelbore-browser status";
    let list = installed();
    let saved = saved_id();
    let sys = system_default().and_then(|id| find(&list, &id).cloned());
    let resolved = resolve(&list);
    let record = json!({
        "saved": saved,
        "browser": resolved.as_ref().map(|r| browser_json(&r.browser)),
        "from_default": resolved.as_ref().map(|r| r.from_default),
        "default": sys.as_ref().map(browser_json),
        "config": config_path().map(|p| p.display().to_string()),
    });
    let record = strip_nulls(record);
    let human = match &resolved {
        Some(r) => format!(
            "{}{}\n",
            r.browser.name,
            if r.from_default {
                " (system default)"
            } else {
                ""
            }
        ),
        None => "none\n".to_owned(),
    };
    out.emit(CMD, &record, &human);
    Exit::Success as i32
}

/// A desktop notification through `notify-send`. Never fatal.
fn notify(out: Out, summary: &str) {
    let sent = Command::new(NOTIFY_SEND)
        .args([
            "--app-name=Browser",
            "--expire-time=2000",
            "--hint=string:x-dunst-stack-tag:steelbore-browser",
            "--hint=string:synchronous:steelbore-browser",
            "--icon",
            "web-browser",
            summary,
        ])
        .status();
    match sent {
        Ok(s) if s.success() => {}
        Ok(s) => out.say(Level::Info, &format!("notify-send exited with {s}")),
        Err(e) => out.say(Level::Info, &format!("no notification sent: {e}")),
    }
}

fn cmd_schema(out: Out) -> i32 {
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "steelbore-browser",
        "description": ABOUT,
        "commands": {
            "steelbore-browser open": {
                "description": "Start the saved browser, or the system default when none is saved",
                "args": { "urls": { "type": "array", "items": { "type": "string" } } },
                "flags": { "--dry-run": { "type": "boolean" } },
                "record": { "browser": "object", "from_default": "boolean", "argv": "array", "started": "boolean" }
            },
            "steelbore-browser pick": {
                "description": "Choose an installed browser in rofi, save it and open it",
                "flags": { "--no-launch": { "type": "boolean" }, "--no-notify": { "type": "boolean" }, "--dry-run": { "type": "boolean" } },
                "record": { "cancelled": "boolean", "changed": "boolean", "saved": "string|null", "started": "boolean" }
            },
            "steelbore-browser set": {
                "description": "Save a browser by id or name; `default` follows the system",
                "args": { "browser": { "type": "string" } },
                "flags": { "--dry-run": { "type": "boolean" }, "--no-notify": { "type": "boolean" } },
                "record": { "saved": "string|null", "changed": "boolean" }
            },
            "steelbore-browser list": {
                "description": "The installed browsers; read-only",
                "record": { "id": "string", "name": "string", "exec": "string", "saved": "boolean", "default": "boolean" }
            },
            "steelbore-browser status": {
                "description": "Which browser `open` would start; read-only",
                "record": { "saved": "string|null", "browser": "object|null", "from_default": "boolean|null", "default": "object|null", "config": "string|null" }
            },
            "steelbore-browser schema": { "description": "This document" },
            "steelbore-browser describe": { "description": "Capability manifest" }
        },
        "global_flags": ["--json", "--format human|json|jsonl", "--fields", "--color", "--no-color", "--verbose", "--quiet"],
        "environment": {
            "STEELBORE_BROWSER_CONFIG": "file holding the saved desktop id, instead of $XDG_CONFIG_HOME/steelbore/browser",
            "STEELBORE_BROWSER_APPLICATIONS": "colon-separated applications directories to scan instead of the XDG ones (tests)"
        },
        "exit_codes": {
            "0": "success (a cancelled `pick` is success: nothing changed)",
            "1": "general failure (cannot save, rofi or the browser will not start)",
            "2": "usage error",
            "3": "not found (no browser matches, or none installed or default)"
        }
    });
    out.emit(
        "steelbore-browser schema",
        &schema,
        &format!("{schema:#}\n"),
    );
    Exit::Success as i32
}

fn cmd_describe(out: Out) -> i32 {
    let manifest = json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "summary": ABOUT,
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "capabilities": ["browser-open", "browser-pick", "browser-set", "browser-list", "browser-status", "notification"],
        "reads": ["$XDG_DATA_HOME/applications", "$XDG_DATA_DIRS/applications", "$XDG_CONFIG_HOME/steelbore/browser"],
        "writes": ["$XDG_CONFIG_HOME/steelbore/browser"],
        "privileges": "none",
    });
    out.emit(
        "steelbore-browser describe",
        &manifest,
        &format!("{manifest:#}\n"),
    );
    Exit::Success as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn b(id: &str, name: &str) -> Browser {
        Browser {
            id: id.to_owned(),
            name: name.to_owned(),
            exec: name.to_lowercase(),
        }
    }

    fn sample() -> Vec<Browser> {
        vec![
            b("brave-browser.desktop", "Brave"),
            b("com.opera.Opera.desktop", "Opera"),
            b("browseros.desktop", "BrowserOS neo"),
            b("firefox.desktop", "Firefox"),
        ]
    }

    #[test]
    fn the_flag_surface_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn find_takes_an_id_a_name_or_a_unique_prefix() {
        let l = sample();
        assert_eq!(
            find(&l, "com.opera.Opera.desktop").map(|x| x.name.as_str()),
            Some("Opera")
        );
        assert_eq!(find(&l, "opera").map(|x| x.name.as_str()), Some("Opera"));
        assert_eq!(
            find(&l, "BROWSEROS NEO").map(|x| x.id.as_str()),
            Some("browseros.desktop")
        );
        assert_eq!(
            find(&l, "browseros").map(|x| x.id.as_str()),
            Some("browseros.desktop")
        );
        assert_eq!(find(&l, "fire").map(|x| x.name.as_str()), Some("Firefox"));
    }

    #[test]
    fn an_ambiguous_prefix_matches_nothing() {
        // "br" starts both Brave and BrowserOS.
        assert!(find(&sample(), "br").is_none());
        assert!(find(&sample(), "chrome").is_none());
    }

    #[test]
    fn control_characters_are_caught_and_plain_text_is_not() {
        assert!(has_control("https://a\u{1b}[31m"));
        assert!(has_control("x\u{0}"));
        assert!(!has_control("BrowserOS neo"));
        assert!(!has_control("https://example.org/?q=a b"));
    }

    #[test]
    fn nulls_are_dropped_from_records() {
        let v = strip_nulls(json!({ "a": null, "b": { "c": null, "d": 1 } }));
        assert_eq!(v, json!({ "b": { "d": 1 } }));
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
        assert!(Cli::try_parse_from(["steelbore-browser", "frobnicate"]).is_err());
    }
}
