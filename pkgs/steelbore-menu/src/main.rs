// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-menu — one entry per application in every desktop's menu.
//
//   steelbore-menu duplicate list       names that some desktop shows twice
//   steelbore-menu duplicate apply      keep one of each, hide the rest
//   steelbore-menu entry keep ID        decide one yourself
//   steelbore-menu entry restore ID     take a decision back
//   steelbore-menu entry sync           put the decisions back after an update
//
// Duplicates come from installing an application twice (Nix and Flatpak),
// from launchers a removed browser left behind, and from AppImages that
// register themselves next to an AppImage manager. Nearly all of those files
// are read-only, so nothing is deleted: a file with the same ID and
// `NoDisplay=true` in `~/.local/share/applications` hides an entry from every
// menu that follows the Desktop Entry Specification, which is GNOME, Plasma,
// COSMIC and the launchers used under Niri, Margo and LeftWM (entry.rs).
//
// plan.rs decides what is a duplicate, store.rs changes files, cli.rs and
// schema.rs hold the command surface, output.rs, table.rs and explore.rs show
// the result. theme.rs and data/themes.json are preflight's, linked here so
// the palette is generated in one place.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; there is no
// `unsafe` code. Standard §3.2: single-threaded; a scan is a few hundred
// small files.
//
// Rust guideline compliant 2026-05-18

mod cli;
mod config;
mod entry;
#[cfg(feature = "tui")]
mod explore;
mod output;
mod plan;
mod schema;
mod shaped;
mod store;
mod table;
mod target;
#[cfg_attr(
    not(feature = "tui"),
    allow(dead_code, reason = "the canvas is painted by explore.rs only")
)]
mod theme;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::FromArgMatches;
use serde_json::{json, Value};

use cli::{Cli, DuplicateVerb, EntryVerb, Noun};
use config::{env_path, Config};
use entry::{Entry, Origin};
use output::{clean, quote, AppError, ColorWhen, Exit, Format, Level, Out, Request};
use plan::{Evidence, Group, Rules};
use schema::Records;
use store::{State, Step, Steps, Store};
use target::Places;

/// Store paths when packaged, bare names for a `cargo build` outside Nix.
const NOTIFY_SEND: &str = match option_env!("STEELBORE_NOTIFY_SEND") {
    Some(p) => p,
    None => "notify-send",
};
const UPDATE_DATABASE: &str = match option_env!("STEELBORE_UPDATE_DESKTOP_DATABASE") {
    Some(p) => p,
    None => "update-desktop-database",
};

/// The directories of this run.
struct World {
    store: Store,
    /// `applications` directories, the user's own first.
    dirs: Vec<PathBuf>,
    places: Places,
    defaults: BTreeSet<String>,
    /// Names the settings files allow.
    allowed: BTreeSet<String>,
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
    fn from_env(settings: &Config) -> Result<Self, String> {
        let home = env_path("HOME").ok_or("HOME is not set to an absolute path")?;
        let data = env_path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let config = config::home().unwrap_or_else(|| home.join(".config"));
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

        Ok(Self {
            store: Store::new(&data),
            dirs: dirs.into_iter().map(|d| d.join("applications")).collect(),
            places: Places { path, flatpak },
            defaults: default_handlers(&[
                config.join("mimeapps.list"),
                data.join("applications/mimeapps.list"),
            ]),
            allowed: settings.allow.iter().map(|n| plan::name_key(n)).collect(),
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

/// One run: the parsed flags, the settings, and where to report.
struct Run {
    cli: Cli,
    settings: Config,
    out: Out,
}

/// Boxed: the error object is large and the success value is nothing.
type Outcome = Result<(), Box<AppError>>;

fn main() -> ExitCode {
    let args = cli::expand(std::env::args_os().collect());
    let words: Vec<String> = args
        .iter()
        .skip(1)
        .map(|a| quote(&a.to_string_lossy()))
        .collect();
    output::set_command(
        format!("steelbore-menu {}", words.join(" "))
            .trim_end()
            .to_owned(),
    );

    // A panic is reported like any other error, not as a backtrace on a
    // stream that promises one JSON object per line.
    std::panic::set_hook(Box::new(|_| {}));
    std::panic::catch_unwind(|| start(&args)).unwrap_or_else(|panic| {
        let text = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("unknown");
        let error = AppError::new(
            "INTERNAL_ERROR",
            Exit::Failure,
            format!("unexpected failure: {text}"),
            "steelbore-menu describe --json",
        );
        ExitCode::from(before_parsing(&args).fail(&error))
    })
}

fn start(args: &[OsString]) -> ExitCode {
    let parsed = cli::command()
        .try_get_matches_from(args)
        .and_then(|m| Cli::from_arg_matches(&m));
    let cli = match parsed {
        Ok(cli) => cli,
        Err(e) => return usage_error(&e, args),
    };
    let (settings, broken) = match config::load() {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(e)),
    };
    let format = if cli.json {
        Some(Format::Json)
    } else if cli.explore {
        Some(Format::Explore)
    } else {
        cli.format
    };
    let out = Out::resolve(&Request {
        format,
        color: if cli.no_color {
            ColorWhen::Never
        } else {
            cli.color
        },
        verbose: cli.verbose,
        quiet: cli.quiet,
        print0: cli.print0,
        theme: cli.theme.clone(),
        accessible: match (cli.accessible, cli.no_accessible) {
            (true, _) => Some(true),
            (_, true) => Some(false),
            _ => None,
        },
        config_accessible: settings.accessibility.enabled,
    });
    let run = Run { cli, settings, out };
    let result = match (&run.cli.command, broken) {
        (Noun::Entry(_) | Noun::Duplicate(_), Some((path, why))) => Err(error(
            "INVALID_CONFIG",
            Exit::Failure,
            format!("cannot read `{}`: {why}", path.display()),
            format!("cat {}", quote(&path.to_string_lossy())),
        )),
        _ => run.dispatch(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => ExitCode::from(out.fail(&e)),
    }
}

/// The output policy when there are no parsed flags to read it from.
fn before_parsing(args: &[OsString]) -> Out {
    let args: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
    let asked = args.iter().enumerate().find_map(|(i, a)| {
        if a == "--json" {
            return Some("json");
        }
        a.strip_prefix("--format=")
            .or_else(|| (a == "--format").then(|| args.get(i + 1).map_or("", |v| v.as_ref())))
    });
    let never = args
        .iter()
        .any(|a| a == "--no-color" || a == "--color=never");
    Out::resolve(&Request {
        // Any other format is for a program.
        format: asked.map(|f| {
            if f == "human" {
                Format::Human
            } else {
                Format::Json
            }
        }),
        color: if never {
            ColorWhen::Never
        } else {
            ColorWhen::Auto
        },
        verbose: false,
        quiet: false,
        print0: false,
        theme: None,
        accessible: None,
        config_accessible: None,
    })
}

/// The command the arguments name, as far as they do: `steelbore-menu entry`.
fn named_command(args: &[OsString]) -> (String, Option<&'static schema::Command>) {
    let words: Vec<&str> = args.iter().skip(1).filter_map(|a| a.to_str()).collect();
    let found = schema::COMMANDS.iter().find(|c| {
        words
            .iter()
            .position(|w| *w == c.noun)
            .is_some_and(|i| c.verb.is_empty() || words.get(i + 1) == Some(&c.verb))
    });
    let path = found.map(schema::Command::path).or_else(|| {
        let noun = schema::COMMANDS.iter().find(|c| words.contains(&c.noun))?;
        Some(format!("steelbore-menu {}", noun.noun))
    });
    (path.unwrap_or_else(|| "steelbore-menu".to_owned()), found)
}

/// A parse failure. `--help` and `--version` print as clap renders them;
/// every real usage error becomes the structured error object in machine
/// mode, so an agent gets `hint` and exit 2 rather than prose.
fn usage_error(e: &clap::Error, args: &[OsString]) -> ExitCode {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        let _ = e.print();
        return ExitCode::SUCCESS;
    }
    let out = before_parsing(args);
    let (path, found) = named_command(args);
    let schema_hint = path.replacen("steelbore-menu", "steelbore-menu schema", 1);
    let missing =
        |what: String, hint: String| AppError::new("MISSING_ARGUMENT", Exit::Usage, what, hint);
    let error = match e.kind() {
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand | ErrorKind::MissingSubcommand => {
            if out.format == Format::Human {
                let _ = e.print();
                return ExitCode::from(2);
            }
            missing(format!("`{path}` needs a command"), schema_hint)
        }
        ErrorKind::MissingRequiredArgument => {
            let names = match e.get(ContextKind::InvalidArg) {
                Some(ContextValue::Strings(s)) => s.join(" "),
                Some(ContextValue::String(s)) => s.clone(),
                _ => String::new(),
            };
            // The whole call with its placeholder, never a guessed value.
            missing(
                format!("`{path}` needs `{names}`"),
                format!("{path} {names} --json"),
            )
        }
        _ => {
            let detail = e.to_string();
            let first = detail.lines().next().unwrap_or("invalid arguments");
            AppError::new(
                "INVALID_ARGUMENT",
                Exit::Usage,
                first.trim_start_matches("error: "),
                if found.is_some() || path != "steelbore-menu" {
                    schema_hint
                } else {
                    "steelbore-menu describe --json".to_owned()
                },
            )
        }
    };
    ExitCode::from(out.fail(&error))
}

fn error(
    code: &'static str,
    exit: Exit,
    msg: impl Into<String>,
    hint: impl Into<String>,
) -> Box<AppError> {
    Box::new(AppError::new(code, exit, msg, hint))
}

fn io_error(e: &std::io::Error, store: &Store) -> Box<AppError> {
    let (code, exit) = match e.kind() {
        std::io::ErrorKind::PermissionDenied => ("PERMISSION_DENIED", Exit::Permission),
        std::io::ErrorKind::InvalidData => ("DAMAGED_RECORD", Exit::Conflict),
        _ => ("FAILURE", Exit::Failure),
    };
    error(
        code,
        exit,
        format!("cannot use `{}`: {e}", store.dir.display()),
        format!("ls -la {}", quote(&store.dir.to_string_lossy())),
    )
}

fn not_found(id: &str) -> Box<AppError> {
    error(
        "NOT_FOUND",
        Exit::NotFound,
        format!("no menu entry `{id}`"),
        "steelbore-menu entry list --json --fields id,name",
    )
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

/// What a set of steps did, for the confirmation line.
fn summary(steps: &[Step]) -> String {
    let mut counts = [0usize; 2];
    for s in steps {
        match s {
            Step::Hide { .. } => counts[0] += 1,
            Step::Restore { .. } | Step::Uncover { .. } => counts[1] += 1,
            Step::Backup { .. } | Step::Show { .. } => {}
        }
    }
    let noun = |n: usize| if n == 1 { "entry" } else { "entries" };
    match counts {
        [0, 0] => "updated the menu".to_owned(),
        [h, 0] => format!("hid {h} {}", noun(h)),
        [0, r] => format!("brought back {r} {}", noun(r)),
        [h, r] => format!("hid {h} and brought back {r} {}", noun(r)),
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

impl Run {
    fn dispatch(&self) -> Outcome {
        let explore = self.out.format == Format::Explore;
        let lists = matches!(
            self.cli.command,
            Noun::Entry(EntryVerb::List { .. }) | Noun::Duplicate(DuplicateVerb::List)
        );
        if explore && !lists {
            return Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                "only `entry list` and `duplicate list` can be browsed",
                "steelbore-menu duplicate list --format explore",
            ));
        }
        if self.out.format.provider() && !matches!(self.cli.command, Noun::Schema { .. }) {
            return Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                "only `schema` has that format",
                "steelbore-menu schema --format mcp",
            ));
        }
        match &self.cli.command {
            Noun::Schema { noun, verb } => return self.schema(noun.as_deref(), verb.as_deref()),
            Noun::Describe => {
                let manifest = schema::describe();
                self.out.emit(&manifest, false, &shaped::yaml(&manifest));
                return Ok(());
            }
            Noun::Entry(_) | Noun::Duplicate(_) => {}
        }
        let world = World::from_env(&self.settings).map_err(|m| {
            error(
                "FAILURE",
                Exit::Failure,
                m,
                "steelbore-menu describe --json",
            )
        })?;
        // Reading takes no lock: a write is a rename, never a partial file.
        let _lock = if lists || self.cli.dry_run {
            None
        } else {
            Some(world.store.lock().map_err(|e| io_error(&e, &world.store))?)
        };
        let state = world.store.load().map_err(|e| io_error(&e, &world.store))?;
        let entries = world.scan(&state);

        match &self.cli.command {
            Noun::Entry(verb) => match verb {
                EntryVerb::List { broken, hidden } => {
                    self.list(&world, &state, &entries, *broken, *hidden)
                }
                EntryVerb::Keep { id } => self.keep(&world, &state, &entries, id),
                EntryVerb::Hide { ids } => self.hide(&world, &state, &entries, ids),
                EntryVerb::Restore { ids, all } => {
                    self.restore(&world, &state, &entries, ids, *all)
                }
                EntryVerb::Sync { notify } => self.sync(&world, &state, &entries, *notify),
            },
            Noun::Duplicate(verb) => match verb {
                DuplicateVerb::List => self.duplicates(&world, &state, &entries),
                DuplicateVerb::Apply { names, prefer } => {
                    self.apply(&world, &state, &entries, names, *prefer)
                }
                DuplicateVerb::Allow { names, remove } => {
                    self.allow(&world, &state, &entries, names, *remove)
                }
            },
            Noun::Schema { .. } | Noun::Describe => Ok(()),
        }
    }

    /// The schema is a document of its own, so it is printed without the
    /// envelope and can be handed to a validator or a model as it is.
    fn schema(&self, noun: Option<&str>, verb: Option<&str>) -> Outcome {
        let Some(doc) = schema::schema(noun, verb, self.out.format) else {
            let asked = [noun, verb].into_iter().flatten().collect::<Vec<_>>();
            return Err(error(
                "NOT_FOUND",
                Exit::NotFound,
                format!("no command `{}`", asked.join(" ")),
                "steelbore-menu describe --json",
            ));
        };
        Out::raw(&match self.out.format {
            Format::Human => format!("{doc:#}\n"),
            Format::Yaml => shaped::yaml(&doc),
            _ => format!("{doc}\n"),
        });
        Ok(())
    }

    /// Refuse an unknown field before anything is changed.
    fn check_fields(&self, kind: Records) -> Outcome {
        let known = kind.fields();
        match self
            .cli
            .fields
            .iter()
            .find(|f| !known.contains(&f.as_str()))
        {
            None => Ok(()),
            Some(bad) => Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                format!(
                    "unknown field `{bad}`; valid fields are {}",
                    known.join(", ")
                ),
                "steelbore-menu schema",
            )),
        }
    }

    /// Print records, trimmed to `--fields`. `usual` are the columns a person
    /// sees without it.
    fn print(&self, mut data: Value, kind: Records, usual: &[&str]) -> Outcome {
        self.check_fields(kind)?;
        let fields: Vec<&str> = self.cli.fields.iter().map(String::as_str).collect();
        if !fields.is_empty() {
            shaped::keep_fields(&mut data, &self.cli.fields);
        }
        let columns = if fields.is_empty() { usual } else { &fields };
        if self.out.format == Format::Explore {
            return self.explore(&data, columns);
        }
        let human = if self.out.format == Format::Human {
            table::render(&shaped::records(&data), columns, self.out)
        } else {
            String::new()
        };
        self.out.emit(&data, self.cli.dry_run, &human);
        Ok(())
    }

    #[cfg(feature = "tui")]
    fn explore(&self, data: &Value, columns: &[&str]) -> Outcome {
        let keys = explore::Keys::new(&self.settings.keys).map_err(|m| {
            error(
                "INVALID_CONFIG",
                Exit::Failure,
                m,
                "steelbore-menu duplicate list --json",
            )
        })?;
        let picked = explore::run(shaped::records(data), columns, &keys).map_err(|e| {
            error(
                "FAILURE",
                Exit::Failure,
                format!("the interactive view failed: {e}"),
                "steelbore-menu duplicate list --json",
            )
        })?;
        if let Some(records) = picked {
            let out = Out {
                format: Format::Json,
                ..self.out
            };
            out.emit(&Value::Array(records), false, "");
        }
        Ok(())
    }

    #[cfg(not(feature = "tui"))]
    #[expect(clippy::unused_self, reason = "same signature as with the feature")]
    fn explore(&self, _: &Value, _: &[&str]) -> Outcome {
        Err(error(
            "FEATURE_UNAVAILABLE",
            Exit::Usage,
            "this build has no interactive view",
            "steelbore-menu duplicate list --json",
        ))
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
        for e in entries.values() {
            let is_hidden = state.hidden.contains_key(&e.id);
            let works = world.works(e);
            // Entries that hide themselves (settings pages, URL handlers) are
            // not part of any menu.
            let in_menu = is_hidden || !e.desktops().is_empty();
            if !in_menu || (broken && (works || is_hidden)) || (hidden && !is_hidden) {
                continue;
            }
            records.push(json!({
                "id": e.id,
                "name": e.fields.name,
                "origin": e.origin,
                "state": if is_hidden { "hidden" } else { "visible" },
                "works": works,
                "desktops": if state.shown.contains_key(&e.id) { entry::DESKTOPS.to_vec() } else { e.desktops() },
                "path": e.path,
            }));
        }
        self.print(
            Value::Array(records),
            Records::Entries,
            &["name", "origin", "state", "works", "id"],
        )
    }

    fn duplicates(
        &self,
        world: &World,
        state: &State,
        entries: &BTreeMap<String, Entry>,
    ) -> Outcome {
        let groups = world.groups(entries, state, None, None);
        let mut records = Vec::new();
        for g in &groups {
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
                records.push(json!({
                    "name": g.name, "id": o.id, "role": role, "evidence": o.evidence,
                    "origin": o.origin, "works": o.works,
                }));
            }
        }
        self.print(
            Value::Array(records),
            Records::Duplicates,
            &["name", "role", "evidence", "works", "id"],
        )?;
        let certain = groups
            .iter()
            .filter(|g| g.certain().next().is_some())
            .count();
        if groups.is_empty() {
            self.out
                .say(Level::Ok, "NO_DUPLICATES", "no duplicate entries", None);
        } else if certain > 0 {
            self.out.say(
                Level::Ok,
                "DUPLICATES",
                &format!("applications that can be reduced to one entry: {certain}"),
                Some("steelbore-menu duplicate apply --dry-run"),
            );
        }
        self.mention_undecided(&groups);
        Ok(())
    }

    fn mention_undecided(&self, groups: &[Group]) {
        for g in groups {
            if let Some(o) = g.others.iter().find(|o| o.evidence == Evidence::NameOnly) {
                self.out.say(
                    Level::Warn,
                    "UNDECIDED",
                    &format!(
                        "`{}` and `{}` share the name `{}` and may be different programs",
                        g.keep, o.id, g.name
                    ),
                    // `--dry-run`: which one to keep is not for a hint to say.
                    Some(&format!(
                        "steelbore-menu entry keep --dry-run -- {}",
                        quote(&g.keep)
                    )),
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
        self.check_fields(Records::Steps)?;
        after.inherit_backups(before);
        let Steps { steps, warnings } =
            world
                .store
                .reconcile(before, &after, entries, &world.places, &world.defaults);
        for w in &warnings {
            self.out.say(
                Level::Warn,
                "LEFT_ALONE",
                w,
                Some("steelbore-menu entry list --hidden"),
            );
        }
        let usual = ["action", "id"];
        if self.cli.dry_run {
            return self.print(step_records(&steps, false), Records::Steps, &usual);
        }
        if ask && !steps.is_empty() && !self.cli.yes && !self.confirm(&steps, &usual)? {
            self.out
                .say(Level::Warn, "CANCELLED", "nothing was changed", None);
            return Ok(());
        }
        if !steps.is_empty() || after != *before {
            world
                .store
                .apply(&mut after, &steps)
                .map_err(|e| io_error(&e, &world.store))?;
        }
        if !steps.is_empty() {
            self.update_database(&world.store.apps);
        }
        self.print(step_records(&steps, true), Records::Steps, &usual)?;
        if !steps.is_empty() {
            self.out.say(
                Level::Ok,
                "CHANGED",
                &summary(&steps),
                Some("steelbore-menu entry list --hidden"),
            );
        }
        Ok(())
    }

    fn confirm(&self, steps: &[Step], columns: &[&str]) -> Result<bool, Box<AppError>> {
        let again = || {
            // Right after the program, where no `--` can come before it.
            output::command().replacen("steelbore-menu", "steelbore-menu --yes", 1)
        };
        if output::is_agent_env()
            || !std::io::stdin().is_terminal()
            || !std::io::stderr().is_terminal()
        {
            return Err(error(
                "CONFIRMATION_REQUIRED",
                Exit::Usage,
                "nobody is here to confirm the change",
                again(),
            ));
        }
        let on_stderr = Out {
            color: self.out.color_err,
            ..self.out
        };
        let records = shaped::records(&step_records(steps, false));
        eprint!(
            "{}\nMake these changes? Type y for yes or n for no (default: n): ",
            table::render(&records, columns, on_stderr)
        );
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map_err(|e| {
            error(
                "FAILURE",
                Exit::Failure,
                format!("cannot read the answer: {e}"),
                again(),
            )
        })?;
        Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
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

    fn apply(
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
        let entry = entries.get(id).ok_or_else(|| not_found(id))?;
        if !world.works(entry) {
            return Err(error(
                "CANNOT_KEEP",
                Exit::Failure,
                format!("`{id}` can no longer start, so nothing is hidden for it"),
                "steelbore-menu entry list --broken --json",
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
            let entry = entries.get(id).ok_or_else(|| not_found(id))?;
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

    fn restore(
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
                return Err(error(
                    "NOT_FOUND",
                    Exit::NotFound,
                    format!("`{id}` is not hidden by this tool"),
                    "steelbore-menu entry list --hidden --json --fields id,name",
                ));
            }
        }
        prune(&mut after);
        self.commit(world, state, after, entries, false)
    }

    fn sync(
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
            "{}. Run `steelbore-menu duplicate apply` to keep one of each.",
            names.join(", ")
        );
        let sent = Command::new(NOTIFY_SEND)
            .args(["--app-name=Menu", "--icon=view-app-grid-symbolic", "--"])
            .arg("Duplicate menu entries")
            // Notification bodies are markup; a name is not.
            .arg(clean(&body).replace('&', "&amp;").replace('<', "&lt;"))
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

#[cfg(test)]
mod tests {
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
