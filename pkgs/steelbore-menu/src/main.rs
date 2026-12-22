// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-menu — one entry per application in every desktop's menu.
//
//   steelbore-menu duplicates       names that some desktop shows twice
//   steelbore-menu fix              keep one of each, hide the rest
//   steelbore-menu keep ID          decide one yourself
//   steelbore-menu undo ID          take a decision back
//   steelbore-menu refresh          put the decisions back after an update
//
// Duplicates come from installing an application twice (Nix and Flatpak),
// from launchers a removed browser left behind, and from AppImages that
// register themselves next to an AppImage manager. Nearly all of those files
// are read-only, so nothing is deleted: a file with the same ID and
// `NoDisplay=true` in `~/.local/share/applications` hides an entry from every
// menu that follows the Desktop Entry Specification, which is GNOME, Plasma,
// COSMIC and the launchers used under Niri, Margo and LeftWM (entry.rs).
//
// plan.rs decides what is a duplicate, store.rs changes files.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; there is no
// `unsafe` code. Standard §3.2: single-threaded; a scan is a few hundred
// small files.
//
// Rust guideline compliant 2026-05-18

mod entry;
mod output;
mod plan;
mod shaped;
mod store;
mod target;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use entry::{Entry, Origin};
use output::{AppError, ColorWhen, Exit, Format, Level, Out};
use plan::{Evidence, Group, Rules};
use store::{State, Step, Steps, Store};
use target::Places;

const ABOUT: &str = "Find duplicate application-menu entries and keep one of each, in every desktop session, reversibly.";

/// Names the system configuration keeps twice on purpose
/// (`steelbore.menu.allow`), as `{"allow": ["Name"]}`.
const SYSTEM_CONFIG: &str = "/etc/steelbore/menu.json";
/// Overrides [`SYSTEM_CONFIG`]; the tests use it.
const CONFIG_ENV: &str = "STEELBORE_MENU_CONFIG";

/// Longest name or ID accepted on the command line (a file name's limit).
const MAX_ARG: usize = 255;

/// Store paths when packaged, bare names for a `cargo build` outside Nix.
const NOTIFY_SEND: &str = match option_env!("STEELBORE_NOTIFY_SEND") {
    Some(p) => p,
    None => "notify-send",
};
const UPDATE_DATABASE: &str = match option_env!("STEELBORE_UPDATE_DESKTOP_DATABASE") {
    Some(p) => p,
    None => "update-desktop-database",
};

const LIST_FIELDS: [&str; 7] = ["id", "name", "origin", "state", "works", "desktops", "path"];
const DUPLICATE_FIELDS: [&str; 6] = ["name", "id", "role", "evidence", "origin", "works"];
const STEP_FIELDS: [&str; 6] = ["action", "id", "path", "from", "to", "applied"];

fn argument(s: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > MAX_ARG {
        Err(format!("must be 1 to {MAX_ARG} bytes long"))
    } else if s.chars().any(char::is_control) {
        Err("control characters are not allowed".to_owned())
    } else {
        Ok(s.to_owned())
    }
}

/// An entry ID, with or without its `.desktop` ending.
fn entry_id(s: &str) -> Result<String, String> {
    let s = argument(s)?;
    let id = if s.ends_with(".desktop") {
        s
    } else {
        format!("{s}.desktop")
    };
    if entry::valid_id(&id) {
        Ok(id)
    } else {
        Err("not a desktop entry ID (a file name such as `codium.desktop`)".to_owned())
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "steelbore-menu",
    version,
    // §15.2: --version carries the maintainer and the project URL.
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), "\n",
        "Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>\n",
        "Copyright (C) 2026 Mohamed Hammad & Spacecraft Software  |  License: GPL-3.0-or-later\n",
        env!("STEELBORE_OS_URL")
    ),
    about = ABOUT,
    after_help = concat!(
        "EXAMPLES:\n",
        "  steelbore-menu duplicates                      What shows twice, and why\n",
        "  steelbore-menu fix --dry-run                   What fix would change\n",
        "  steelbore-menu fix                             Keep one of each (asks first)\n",
        "  steelbore-menu keep 'Ion Fury.desktop'         Keep this one, hide its namesakes\n",
        "  steelbore-menu allow VSCodium                  Leave both of these alone\n",
        "  steelbore-menu undo fury.desktop               Bring a hidden entry back\n",
        "  steelbore-menu list --hidden --json            Hidden entries, as JSON\n",
        "\n",
        "Nothing is deleted: hidden entries stay installed, and your own launcher files are\n",
        "backed up in ~/.local/share/steelbore-menu/backup.\n",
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

    /// Restrict the records to these fields (comma-separated)
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Vec<String>,

    /// End records with NUL instead of a newline
    #[arg(long, short = '0', global = true)]
    print0: bool,

    /// Report what would change and change nothing
    #[arg(long, global = true)]
    dry_run: bool,

    /// Do not ask before changing anything
    #[arg(long, visible_alias = "force", global = true)]
    yes: bool,

    /// Colour policy
    #[arg(long, global = true, value_enum, default_value = "auto")]
    color: ColorWhen,

    /// Disable colour (equivalent to --color never)
    #[arg(long, global = true)]
    no_color: bool,

    /// Accepted for the CLI Standard; every time shown is already absolute UTC
    #[arg(long, global = true)]
    absolute_time: bool,

    /// Lower the severity floor to info
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,

    /// Raise the severity floor to errors only
    #[arg(long, short, global = true)]
    quiet: bool,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Show menu entries
    List {
        /// Only entries that can no longer start
        #[arg(long)]
        broken: bool,
        /// Only entries this tool has hidden
        #[arg(long)]
        hidden: bool,
    },
    /// Show the names that some desktop lists more than once
    Duplicates,
    /// Keep one entry of each application and hide its duplicates
    ///
    /// Entries that share only a name are listed by `duplicates` and left
    /// alone here, because they may be different programs; decide those with
    /// `keep`.
    Fix {
        /// Only these names (default: every duplicate)
        #[arg(value_parser = argument)]
        names: Vec<String>,
        /// Keep the copy from this source when there is a working one
        #[arg(long, value_enum)]
        prefer: Option<Origin>,
    },
    /// Keep this entry and hide every other one with its name
    Keep {
        #[arg(value_parser = entry_id)]
        id: String,
    },
    /// Hide entries, whether or not they have a duplicate
    Hide {
        #[arg(required = true, value_parser = entry_id)]
        ids: Vec<String>,
    },
    /// Leave the duplicates of these names alone
    Allow {
        #[arg(required = true, value_parser = argument)]
        names: Vec<String>,
        /// Stop allowing them
        #[arg(long)]
        remove: bool,
    },
    /// Bring hidden entries back
    Undo {
        #[arg(value_parser = entry_id, required_unless_present = "all", conflicts_with = "all")]
        ids: Vec<String>,
        /// Every hidden entry
        #[arg(long)]
        all: bool,
    },
    /// Put earlier decisions back in place after updates; decides nothing new
    Refresh {
        /// Send a desktop notification when there are new duplicates
        #[arg(long)]
        notify: bool,
    },
    /// Emit the JSON Schema of the command surface
    Schema,
    /// Emit a compact capability manifest
    Describe,
}

impl Cmd {
    const fn path(&self) -> &'static str {
        match self {
            Self::List { .. } => "steelbore-menu list",
            Self::Duplicates => "steelbore-menu duplicates",
            Self::Fix { .. } => "steelbore-menu fix",
            Self::Keep { .. } => "steelbore-menu keep",
            Self::Hide { .. } => "steelbore-menu hide",
            Self::Allow { .. } => "steelbore-menu allow",
            Self::Undo { .. } => "steelbore-menu undo",
            Self::Refresh { .. } => "steelbore-menu refresh",
            Self::Schema => "steelbore-menu schema",
            Self::Describe => "steelbore-menu describe",
        }
    }
}

/// The directories of this run.
struct World {
    store: Store,
    /// `applications` directories, the user's own first.
    dirs: Vec<PathBuf>,
    places: Places,
    defaults: BTreeSet<String>,
    /// Names the system configuration allows.
    allowed: BTreeSet<String>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn env_list(name: &str) -> Vec<PathBuf> {
    std::env::var_os(name).map_or_else(Vec::new, |v| {
        std::env::split_paths(&v)
            .filter(|p| p.is_absolute())
            .collect()
    })
}

/// The IDs that are a default handler in a `mimeapps.list`.
fn default_handlers(files: &[PathBuf]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for text in files.iter().filter_map(|f| std::fs::read_to_string(f).ok()) {
        let mut in_defaults = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_defaults = line == "[Default Applications]";
            } else if let (true, Some((_, ids))) = (in_defaults, line.split_once('=')) {
                // Only the first existing handler is used; the rest are fallbacks.
                out.extend(ids.split(';').next().map(|s| s.trim().to_owned()));
            }
        }
    }
    out
}

impl World {
    fn from_env() -> Result<Self, String> {
        let home = env_path("HOME").ok_or("HOME is not set to an absolute path")?;
        let data = env_path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let config = env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let user = std::env::var("USER").unwrap_or_default();

        // A service starts with a shorter environment than a login shell. The
        // places every Bravais session uses are always added, so a kept entry
        // never looks uninstalled just because a variable was missing.
        let mut profiles = vec![home.join(".nix-profile")];
        if !user.is_empty() && !user.contains('/') {
            profiles.push(Path::new("/etc/profiles/per-user").join(&user));
        }
        profiles.push(PathBuf::from("/run/current-system/sw"));

        let flatpak = vec![
            home.join(".local/share/flatpak"),
            PathBuf::from("/var/lib/flatpak"),
        ];

        let mut dirs = vec![data.clone()];
        dirs.extend(env_list("XDG_DATA_DIRS"));
        dirs.extend(flatpak.iter().map(|f| f.join("exports/share")));
        dirs.extend(profiles.iter().map(|p| p.join("share")));

        let mut path = env_list("PATH");
        path.push(PathBuf::from("/run/wrappers/bin"));
        path.extend(profiles.iter().map(|p| p.join("bin")));
        path.extend([home.join(".local/bin"), home.join(".cargo/bin")]);

        let system = env_path(CONFIG_ENV).unwrap_or_else(|| PathBuf::from(SYSTEM_CONFIG));
        let allowed = match std::fs::read_to_string(&system) {
            Ok(text) => {
                let v: Value = serde_json::from_str(&text)
                    .map_err(|e| format!("cannot read {}: {e}", system.display()))?;
                v.get("allow")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(plan::name_key)
                    .collect()
            }
            Err(_) => BTreeSet::new(),
        };

        Ok(Self {
            store: Store::new(&data),
            dirs: dirs.into_iter().map(|d| d.join("applications")).collect(),
            places: Places { path, flatpak },
            defaults: default_handlers(&[
                config.join("mimeapps.list"),
                data.join("applications/mimeapps.list"),
            ]),
            allowed,
        })
    }

    fn scan(&self, state: &State) -> BTreeMap<String, Entry> {
        entry::scan(&self.dirs, &state.backups())
    }

    fn groups(
        &self,
        entries: &BTreeMap<String, Entry>,
        state: &State,
        prefer: Option<Origin>,
        picked: Option<&str>,
    ) -> Vec<Group> {
        let hidden = state.hidden.keys().cloned().collect();
        let mut entries = entries.clone();
        for id in state.shown.keys() {
            if let Some(e) = entries.get_mut(id) {
                e.fields.only_show_in.clear();
                e.fields.not_show_in.clear();
            }
        }
        let rules = Rules {
            // An explicit choice overrides "leave these alone".
            allowed: if picked.is_some() {
                BTreeSet::new()
            } else {
                self.allowed.union(&state.allowed).cloned().collect()
            },
            defaults: self.defaults.clone(),
            prefer,
            picked: picked.into_iter().map(str::to_owned).collect(),
        };
        plan::groups(&entries, &hidden, &self.places, &rules)
    }

    fn works(&self, e: &Entry) -> bool {
        target::works(&e.fields.exec, e.fields.try_exec.as_deref(), &self.places)
    }
}

/// One run: the parsed flags and where to report.
struct Run<'a> {
    cli: &'a Cli,
    out: Out,
    command: &'static str,
}

/// Boxed: the error object is large and the success value is nothing.
type Outcome = Result<(), Box<AppError>>;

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
    let out = Out::resolve(format, color, cli.verbose, cli.quiet, cli.print0);
    let run = Run {
        cli: &cli,
        out,
        command: cli.command.path(),
    };
    match run.dispatch() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => std::process::ExitCode::from(u8::try_from(out.fail(&e)).unwrap_or(1)),
    }
}

/// A parse failure. `--help` and `--version` print as clap renders them;
/// every real usage error becomes the structured error object in machine
/// mode, so an agent gets `hint` and exit 2 rather than prose.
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
    // The flags were not parsed, so read the format request off argv.
    let args: Vec<String> = std::env::args().collect();
    let human = args.iter().any(|a| a == "--format=human")
        || args
            .windows(2)
            .any(|w| w[0] == "--format" && w[1] == "human");
    let machine = args
        .iter()
        .any(|a| a == "--json" || a == "--format" || a.starts_with("--format="));
    let format = if human {
        Some(Format::Human)
    } else {
        machine.then_some(Format::Json)
    };
    let out = Out::resolve(format, ColorWhen::Auto, false, false, false);
    if out.format == Format::Human {
        let _ = e.print();
        return std::process::ExitCode::from(2);
    }
    let detail = e.to_string();
    let first = detail.lines().next().unwrap_or("invalid arguments");
    out.fail(&AppError::new(
        "INVALID_ARGUMENT",
        Exit::Usage,
        first.trim_start_matches("error: "),
        "steelbore-menu schema --json",
        &args.join(" "),
    ));
    std::process::ExitCode::from(2)
}

const fn evidence_text(e: Evidence) -> &'static str {
    match e {
        Evidence::SameTarget => "starts the same thing",
        Evidence::SameApp => "same application",
        Evidence::Broken => "can no longer start",
        Evidence::NameOnly => "same name only",
    }
}

/// Steps as records. `to_value` cannot fail on these types; a failure would
/// drop a record rather than stop a run half way.
fn step_records(steps: &[Step], applied: bool) -> Value {
    steps
        .iter()
        .filter_map(|s| serde_json::to_value(s).ok())
        .map(|mut v| {
            v["applied"] = Value::from(applied);
            v
        })
        .collect()
}

fn step_text(step: &Step) -> String {
    match step {
        Step::Backup { id, to, .. } => format!("back up  {id}  ->  {}", to.display()),
        Step::Hide { id, .. } => format!("hide     {id}"),
        Step::Show { id, .. } => format!("show     {id}  in every desktop"),
        Step::Restore { id, .. } => format!("restore  {id}"),
        Step::Uncover { id, .. } => format!("unhide   {id}"),
    }
}

/// Record a group's decision: hide `losers`, keep `group.keep`.
fn decide(state: &mut State, group: &Group, losers: impl Iterator<Item = String>) {
    for id in losers {
        let entry = state.hidden.entry(id).or_default();
        entry.name.clone_from(&group.name);
        entry.keep = Some(group.keep.clone());
    }
    if group.widen {
        state.shown.entry(group.keep.clone()).or_default();
    }
}

/// Drop `shown` records no decision needs any more.
fn prune(state: &mut State) {
    let kept: BTreeSet<&String> = state
        .hidden
        .values()
        .filter_map(|h| h.keep.as_ref())
        .collect();
    state.shown.retain(|id, _| kept.contains(id));
}

impl Run<'_> {
    fn error(
        &self,
        code: &'static str,
        exit: Exit,
        msg: String,
        hint: impl Into<String>,
    ) -> Box<AppError> {
        Box::new(AppError::new(code, exit, msg, hint, self.command))
    }

    fn io_error(&self, e: &std::io::Error, store: &Store) -> Box<AppError> {
        let (code, exit) = match e.kind() {
            std::io::ErrorKind::PermissionDenied => ("PERMISSION_DENIED", Exit::Permission),
            std::io::ErrorKind::InvalidData => ("DAMAGED_RECORD", Exit::Conflict),
            _ => ("FAILURE", Exit::Failure),
        };
        self.error(
            code,
            exit,
            format!("cannot use {}: {e}", store.dir.display()),
            format!("ls -la '{}'", store.dir.display()),
        )
    }

    fn dispatch(&self) -> Outcome {
        match &self.cli.command {
            Cmd::Schema => {
                let schema = schema();
                self.out
                    .emit(self.command, &schema, &format!("{schema:#}\n"));
                return Ok(());
            }
            Cmd::Describe => {
                let manifest = describe();
                self.out
                    .emit(self.command, &manifest, &format!("{manifest:#}\n"));
                return Ok(());
            }
            _ => {}
        }
        let world = World::from_env().map_err(|m| {
            self.error(
                "FAILURE",
                Exit::Failure,
                m,
                "steelbore-menu describe --json",
            )
        })?;
        // Reading takes no lock: a write is a rename, never a partial file.
        let reads =
            self.cli.dry_run || matches!(self.cli.command, Cmd::List { .. } | Cmd::Duplicates);
        let _lock = if reads {
            None
        } else {
            Some(
                world
                    .store
                    .lock()
                    .map_err(|e| self.io_error(&e, &world.store))?,
            )
        };
        let state = world
            .store
            .load()
            .map_err(|e| self.io_error(&e, &world.store))?;
        let entries = world.scan(&state);

        match &self.cli.command {
            Cmd::List { broken, hidden } => self.list(&world, &state, &entries, *broken, *hidden),
            Cmd::Duplicates => self.duplicates(&world, &state, &entries),
            Cmd::Fix { names, prefer } => self.fix(&world, &state, &entries, names, *prefer),
            Cmd::Keep { id } => self.keep(&world, &state, &entries, id),
            Cmd::Hide { ids } => self.hide(&world, &state, &entries, ids),
            Cmd::Allow { names, remove } => self.allow(&world, &state, &entries, names, *remove),
            Cmd::Undo { ids, all } => self.undo(&world, &state, &entries, ids, *all),
            Cmd::Refresh { notify } => self.refresh(&world, &state, &entries, *notify),
            Cmd::Schema | Cmd::Describe => Ok(()),
        }
    }

    /// Print records, trimmed to `--fields`.
    fn print(&self, mut data: Value, known: &[&str], human: &str) -> Outcome {
        let fields = &self.cli.fields;
        if let Some(bad) = fields.iter().find(|f| !known.contains(&f.as_str())) {
            return Err(self.error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                format!("unknown field `{bad}`; valid fields: {}", known.join(",")),
                format!("{} --json --fields {}", self.command, known.join(",")),
            ));
        }
        if fields.is_empty() {
            self.out.emit(self.command, &data, human);
            return Ok(());
        }
        shaped::keep_fields(&mut data, fields);
        let mut table = String::new();
        for r in shaped::records(&data) {
            let cells: Vec<String> = fields
                .iter()
                .map(|f| match r.get(f.as_str()) {
                    Some(Value::String(s)) => s.clone(),
                    Some(v) => v.to_string(),
                    None => String::new(),
                })
                .collect();
            table.push_str(&cells.join("\t"));
            table.push('\n');
        }
        self.out.emit(self.command, &data, &table);
        Ok(())
    }

    fn list(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        broken: bool,
        hidden: bool,
    ) -> Outcome {
        let mut records = Vec::new();
        let mut human = String::new();
        for e in entries.values() {
            let is_hidden = state.hidden.contains_key(&e.id);
            let works = world.works(e);
            // Entries that hide themselves (settings pages, URL handlers) are
            // not part of any menu.
            let in_menu = is_hidden || !e.desktops().is_empty();
            if !in_menu || (broken && (works || is_hidden)) || (hidden && !is_hidden) {
                continue;
            }
            let status = if is_hidden { "hidden" } else { "visible" };
            let _ = writeln!(
                human,
                "{:<32} {:<8} {:<8} {}{}",
                e.fields.name,
                serde_json::to_value(e.origin)
                    .ok()
                    .as_ref()
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
                status,
                e.id,
                if works { "" } else { "  (can no longer start)" },
            );
            records.push(json!({
                "id": e.id,
                "name": e.fields.name,
                "origin": e.origin,
                "state": status,
                "works": works,
                "desktops": if state.shown.contains_key(&e.id) { entry::DESKTOPS.to_vec() } else { e.desktops() },
                "path": e.path,
            }));
        }
        self.print(Value::Array(records), &LIST_FIELDS, &human)
    }

    fn duplicates(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
    ) -> Outcome {
        let groups = world.groups(entries, state, None, None);
        let mut records = Vec::new();
        let mut human = String::new();
        for g in &groups {
            let _ = write!(human, "{}\n  keep  {}\n", g.name, g.keep);
            records.push(json!({
                "name": g.name, "id": g.keep, "role": "keep", "origin": g.keep_origin,
                "works": entries.get(&g.keep).is_some_and(|e| world.works(e)),
            }));
            for o in &g.others {
                let role = if o.evidence == Evidence::NameOnly {
                    "undecided"
                } else {
                    "hide"
                };
                let mark = if role == "hide" { "hide" } else { "?   " };
                let _ = writeln!(human, "  {mark}  {}  ({})", o.id, evidence_text(o.evidence));
                records.push(json!({
                    "name": g.name, "id": o.id, "role": role, "evidence": o.evidence,
                    "origin": o.origin, "works": o.works,
                }));
            }
        }
        self.print(Value::Array(records), &DUPLICATE_FIELDS, &human)?;
        if groups.is_empty() {
            self.out
                .say(Level::Ok, "NO_DUPLICATES", "no duplicate entries", None);
        } else if groups.iter().any(|g| g.certain().next().is_some()) {
            self.out.say(
                Level::Ok,
                "DUPLICATES",
                "`fix` hides the entries marked `hide`",
                Some("steelbore-menu fix --dry-run"),
            );
        }
        self.mention_undecided(&groups);
        Ok(())
    }

    fn mention_undecided(&self, groups: &[Group]) {
        for g in groups {
            if let Some(o) = g.others.iter().find(|o| o.evidence == Evidence::NameOnly) {
                self.out.say(
                    Level::Ok,
                    "UNDECIDED",
                    &format!(
                        "`{}` and `{}` share the name `{}` and may be different programs; choose one with `keep`, or `allow` both",
                        g.keep, o.id, g.name
                    ),
                    Some(&format!("steelbore-menu keep '{}'", g.keep)),
                );
            }
        }
    }

    /// Reconcile, ask when asked to, apply, and report.
    fn commit(
        &self,
        world: &World,
        before: &State,
        mut after: State,
        entries: &BTreeMap<String, Entry>,
        ask: bool,
    ) -> Outcome {
        let Steps { steps, warnings } =
            world
                .store
                .reconcile(before, &after, entries, &world.places, &world.defaults);
        for w in &warnings {
            self.out.say(
                Level::Warn,
                "LEFT_ALONE",
                w,
                Some("steelbore-menu list --hidden"),
            );
        }
        let mut human = String::new();
        for s in &steps {
            human.push_str(&step_text(s));
            human.push('\n');
        }
        if self.cli.dry_run {
            return self.print(step_records(&steps, false), &STEP_FIELDS, &human);
        }
        if ask && !steps.is_empty() && !self.cli.yes && !self.confirm(&human)? {
            self.out
                .say(Level::Warn, "CANCELLED", "nothing was changed", None);
            return Ok(());
        }
        if !steps.is_empty() || after != *before {
            world
                .store
                .apply(&mut after, &steps)
                .map_err(|e| self.io_error(&e, &world.store))?;
        }
        if !steps.is_empty() {
            self.update_database(&world.store.apps);
        }
        self.print(step_records(&steps, true), &STEP_FIELDS, &human)
    }

    fn confirm(&self, plan: &str) -> Result<bool, Box<AppError>> {
        if output::is_agent_env()
            || !std::io::stdin().is_terminal()
            || !std::io::stderr().is_terminal()
        {
            return Err(self.error(
                "CONFIRMATION_REQUIRED",
                Exit::Usage,
                "nobody is here to confirm the change".to_owned(),
                format!("{} --yes", self.command),
            ));
        }
        eprint!("{plan}Go ahead? [y/N] ");
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map_err(|e| {
            self.error(
                "FAILURE",
                Exit::Failure,
                format!("cannot read the answer: {e}"),
                format!("{} --yes", self.command),
            )
        })?;
        Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
    }

    /// File associations are read from a cache beside the entries. Never
    /// fatal: the menus do not use it.
    fn update_database(&self, apps: &Path) {
        let failed = match Command::new(UPDATE_DATABASE).arg("-q").arg(apps).status() {
            Ok(s) if s.success() => return,
            Ok(s) => s.to_string(),
            Err(e) => e.to_string(),
        };
        self.out.say(
            Level::Warn,
            "DATABASE",
            &format!("the file-association cache was not updated: {failed}"),
            None,
        );
    }

    fn not_found(&self, id: &str) -> Box<AppError> {
        self.error(
            "NOT_FOUND",
            Exit::NotFound,
            format!("no menu entry `{id}`"),
            "steelbore-menu list --json --fields id,name",
        )
    }

    fn fix(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        names: &[String],
        prefer: Option<Origin>,
    ) -> Outcome {
        let mut groups = world.groups(entries, state, prefer, None);
        if !names.is_empty() {
            let wanted: BTreeSet<String> = names.iter().map(|n| plan::name_key(n)).collect();
            groups.retain(|g| wanted.contains(&plan::name_key(&g.name)));
        }
        let mut after = state.clone();
        for g in &groups {
            decide(&mut after, g, g.certain().map(|o| o.id.clone()));
        }
        self.commit(world, state, after, entries, true)?;
        self.mention_undecided(&groups);
        Ok(())
    }

    fn keep(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        id: &str,
    ) -> Outcome {
        let entry = entries.get(id).ok_or_else(|| self.not_found(id))?;
        if !world.works(entry) {
            return Err(self.error(
                "CANNOT_KEEP",
                Exit::Failure,
                format!("`{id}` can no longer start, so nothing is hidden for it"),
                "steelbore-menu list --broken --json",
            ));
        }
        let key = plan::name_key(&entry.fields.name);
        let mut after = state.clone();
        // A new choice replaces an earlier one for the same name.
        after
            .hidden
            .retain(|_, h| h.keep.is_none() || plan::name_key(&h.name) != key);
        after.hidden.remove(id);
        prune(&mut after);
        after.allowed.remove(&key);
        for g in world.groups(entries, &after, None, Some(id)) {
            if g.keep == id {
                decide(&mut after, &g, g.others.iter().map(|o| o.id.clone()));
            }
        }
        self.commit(world, state, after, entries, false)
    }

    fn hide(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        ids: &[String],
    ) -> Outcome {
        let mut after = state.clone();
        for id in ids {
            let entry = entries.get(id).ok_or_else(|| self.not_found(id))?;
            let h = after.hidden.entry(id.clone()).or_default();
            h.name.clone_from(&entry.fields.name);
            h.keep = None;
        }
        prune(&mut after);
        self.commit(world, state, after, entries, false)
    }

    fn allow(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        names: &[String],
        remove: bool,
    ) -> Outcome {
        let mut after = state.clone();
        for key in names.iter().map(|n| plan::name_key(n)) {
            if remove {
                after.allowed.remove(&key);
            } else {
                after
                    .hidden
                    .retain(|_, h| h.keep.is_none() || plan::name_key(&h.name) != key);
                after.allowed.insert(key);
            }
        }
        prune(&mut after);
        self.commit(world, state, after, entries, false)
    }

    fn undo(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        ids: &[String],
        all: bool,
    ) -> Outcome {
        let mut after = state.clone();
        if all {
            after.hidden.clear();
        }
        for id in ids {
            if after.hidden.remove(id).is_none() {
                return Err(self.error(
                    "NOT_FOUND",
                    Exit::NotFound,
                    format!("`{id}` is not hidden by this tool"),
                    "steelbore-menu list --hidden --json --fields id,name",
                ));
            }
        }
        prune(&mut after);
        self.commit(world, state, after, entries, false)
    }

    fn refresh(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
        notify: bool,
    ) -> Outcome {
        let mut after = state.clone();
        let mut fresh = Vec::new();
        if notify && !self.cli.dry_run {
            let names: BTreeMap<String, String> = world
                .groups(entries, state, None, None)
                .into_iter()
                .filter(|g| g.certain().next().is_some())
                .map(|g| (plan::name_key(&g.name), g.name))
                .collect();
            fresh = names
                .iter()
                .filter(|(k, _)| !state.notified.contains(*k))
                .map(|(_, n)| n.clone())
                .collect();
            // A name that stops being double is announced again if it returns.
            after.notified = names.into_keys().collect();
        }
        self.commit(world, state, after, entries, false)?;
        if !fresh.is_empty() {
            self.notify(&fresh);
        }
        Ok(())
    }

    fn notify(&self, names: &[String]) {
        let body = format!(
            "{}. Run `steelbore-menu fix` to keep one of each.",
            names.join(", ")
        );
        let sent = Command::new(NOTIFY_SEND)
            .args(["--app-name=Menu", "--icon=view-app-grid-symbolic", "--"])
            .arg("Duplicate menu entries")
            // Notification bodies are markup; a name is not.
            .arg(body.replace('&', "&amp;").replace('<', "&lt;"))
            .status();
        if !matches!(&sent, Ok(s) if s.success()) {
            self.out.say(
                Level::Info,
                "NOT_NOTIFIED",
                &format!("no notification sent: {sent:?}"),
                None,
            );
        }
    }
}

fn schema() -> Value {
    let ids = json!({ "type": "array", "items": { "type": "string", "maxLength": MAX_ARG }, "minItems": 1, "description": "desktop entry IDs, from `list`" });
    let names = json!({ "type": "array", "items": { "type": "string", "maxLength": MAX_ARG }, "description": "application names, case-insensitive" });
    let origin = json!({ "type": "string", "enum": ["nix", "guix", "flatpak", "user", "other"], "description": "where the entry comes from" });
    let entry_record = json!({ "type": "array", "items": { "type": "object", "properties": {
        "id": { "type": "string" }, "name": { "type": "string" }, "origin": origin,
        "state": { "type": "string", "enum": ["visible", "hidden"] }, "works": { "type": "boolean" },
        "desktops": { "type": "array", "items": { "type": "string" } }, "path": { "type": "string" }
    } } });
    let duplicate_record = json!({ "type": "array", "items": { "type": "object", "properties": {
        "name": { "type": "string" }, "id": { "type": "string" },
        "role": { "type": "string", "enum": ["keep", "hide", "undecided"] },
        "evidence": { "type": "string", "enum": ["same-target", "same-app", "broken", "name-only"] },
        "origin": origin, "works": { "type": "boolean" }
    } } });
    let step_record = json!({ "type": "array", "items": { "type": "object", "properties": {
        "action": { "type": "string", "enum": ["backup", "hide", "show", "restore", "uncover"] },
        "id": { "type": "string" }, "path": { "type": "string" }, "from": { "type": "string" },
        "to": { "type": "string" }, "applied": { "type": "boolean" }
    } } });
    let command = |name: &str,
                   about: &str,
                   required: Value,
                   properties: Value,
                   output: &Value,
                   writes: bool,
                   example: &str| {
        json!({
            "command": format!("steelbore-menu {name}"),
            "description": about,
            "parameters": { "type": "object", "required": required, "properties": properties },
            "output_schema": output,
            "examples": [{ "command": example, "description": about }],
            "supports_json": true, "supports_dry_run": writes, "idempotent": true, "destructive": false
        })
    };
    let object = json!({ "type": "object" });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "steelbore-menu",
        "description": ABOUT,
        "commands": [
            command("list", "Show menu entries", json!([]), json!({ "broken": { "type": "boolean", "description": "only entries that cannot start" }, "hidden": { "type": "boolean", "description": "only entries this tool hid" } }), &entry_record, false, "steelbore-menu list --broken --json"),
            command("duplicates", "Show names some desktop lists more than once", json!([]), json!({}), &duplicate_record, false, "steelbore-menu duplicates --json"),
            command("fix", "Keep one entry of each application and hide its duplicates", json!([]), json!({ "names": names, "prefer": origin }), &step_record, true, "steelbore-menu fix --yes --json"),
            command("keep", "Keep one entry and hide every other one with its name", json!(["id"]), json!({ "id": { "type": "string", "maxLength": MAX_ARG, "description": "desktop entry ID, from `duplicates`" } }), &step_record, true, "steelbore-menu keep codium.desktop --json"),
            command("hide", "Hide entries that need not have a duplicate", json!(["ids"]), json!({ "ids": ids }), &step_record, true, "steelbore-menu hide fury.desktop --json"),
            command("allow", "Leave the duplicates of these names alone", json!(["names"]), json!({ "names": names, "remove": { "type": "boolean", "description": "stop allowing them" } }), &step_record, true, "steelbore-menu allow VSCodium --json"),
            command("undo", "Bring hidden entries back", json!([]), json!({ "ids": ids, "all": { "type": "boolean", "description": "every hidden entry; give this or ids" } }), &step_record, true, "steelbore-menu undo --all --json"),
            command("refresh", "Put earlier decisions back in place; decides nothing new", json!([]), json!({ "notify": { "type": "boolean", "description": "desktop notification about new duplicates" } }), &step_record, true, "steelbore-menu refresh --json"),
            command("schema", "This document", json!([]), json!({}), &object, false, "steelbore-menu schema --json"),
            command("describe", "Capability manifest", json!([]), json!({}), &object, false, "steelbore-menu describe --json")
        ],
        "global_flags": GLOBAL_FLAGS,
        "environment": { CONFIG_ENV: format!("read instead of {SYSTEM_CONFIG}") },
        "diagnostic_codes": ["NO_DUPLICATES", "DUPLICATES", "UNDECIDED", "LEFT_ALONE", "CANCELLED", "DATABASE", "NOT_NOTIFIED"],
        "exit_codes": {
            "0": "SUCCESS",
            "1": "FAILURE, CANNOT_KEEP: the entry to keep cannot start",
            "2": "INVALID_ARGUMENT, CONFIRMATION_REQUIRED: `fix` without --yes and nobody to ask",
            "3": "NOT_FOUND: no such entry",
            "4": "PERMISSION_DENIED: the data directory is not writable",
            "5": "DAMAGED_RECORD: menu.json cannot be read; nothing was changed"
        }
    })
}

const GLOBAL_FLAGS: [&str; 12] = [
    "--json",
    "--format human|json|jsonl|yaml|csv",
    "--fields",
    "--print0",
    "--dry-run",
    "--yes",
    "--color",
    "--no-color",
    "--absolute-time",
    "--verbose",
    "--quiet",
    "--version",
];

fn describe() -> Value {
    json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "description": ABOUT,
        "license": "GPL-3.0-or-later",
        "maintainer": output::MAINTAINER,
        "website": output::WEBSITE,
        "commands": ["list", "duplicates", "fix", "keep", "hide", "allow", "undo", "refresh", "schema", "describe"],
        "global_flags": GLOBAL_FLAGS,
        "reads": ["$XDG_DATA_HOME/applications", "$XDG_DATA_DIRS/*/applications", "mimeapps.list", SYSTEM_CONFIG],
        "writes": ["$XDG_DATA_HOME/applications", "$XDG_DATA_HOME/steelbore-menu"],
        "privileges": "none"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn the_flag_surface_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn the_schema_names_every_command() {
        let schema = schema().to_string();
        for sub in Cli::command().get_subcommands() {
            assert!(schema.contains(&format!("steelbore-menu {}\"", sub.get_name())));
        }
    }

    #[test]
    fn an_id_may_leave_out_its_ending() {
        assert_eq!(entry_id("codium").as_deref(), Ok("codium.desktop"));
        assert!(entry_id("../x").is_err());
        assert!(argument("a\u{1b}[31m").is_err());
    }

    /// Standard §3.2.2 canary: fails when this build has overflow checks off.
    #[test]
    fn overflow_checks_are_on() {
        let wrapped =
            std::panic::catch_unwind(|| std::hint::black_box(u8::MAX) + std::hint::black_box(1u8));
        assert!(
            wrapped.is_err(),
            "overflow checks are off in this build (Standard §3.2.2)"
        );
    }
}
