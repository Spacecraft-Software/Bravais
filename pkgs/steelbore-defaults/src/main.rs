// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-defaults — which application opens what, and changing it live.
//
//   steelbore-defaults type list        every type, its default, who claims it
//   steelbore-defaults type get T       the applications that can open T
//   steelbore-defaults type set T APP   open T with APP from now on
//   steelbore-defaults type reset T     back to what the system declares
//   steelbore-defaults type sync        drop choices a rebuild made obsolete
//   steelbore-defaults app list         applications and what they claim
//
// It exists because a type without a default does not stay unopened. Each
// program then picks for itself: COSMIC Files takes the first application by
// name, so PDF files opened in Brave, which claims them like every Chromium.
//
// The declared defaults are lib/default-apps.nix, and stay so (registry.rs).
// A choice made here is laid over them without a rebuild (store.rs).
//
// apps.rs reads the applications, mime.rs type names and the default lists;
// cli.rs and schema.rs hold the command surface. output.rs, table.rs,
// shaped.rs and explore.rs are steelbore-menu's and theme.rs and
// data/themes.json preflight's, linked here so each exists once.
//
// Standard §3.1: no `unwrap`/`expect` on a fallible runtime path; there is no
// `unsafe` code. Standard §3.2: single-threaded; a run reads a few hundred
// small files.
//
// Rust guideline compliant 2026-05-18

mod apps;
mod cli;
mod config;
#[cfg(feature = "tui")]
mod explore;
mod mime;
mod output;
mod registry;
mod schema;
mod shaped;
mod store;
mod table;
#[cfg_attr(
    not(feature = "tui"),
    allow(dead_code, reason = "the canvas is painted by explore.rs only")
)]
mod theme;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::FromArgMatches;
use serde_json::{json, Value};

use apps::Apps;
use cli::{AppVerb, Cli, Noun, TypeVerb};
use config::{env_list, env_path, Config};
use mime::{Database, Defaults, Named};
use output::{quote, AppError, ColorWhen, Exit, Format, Level, Out, Request};
use registry::Registry;
use schema::Records;
use store::{Choice, Edit, State, Store};

/// Everything one run reads.
struct World {
    store: Store,
    db: Database,
    apps: Apps,
    defaults: Defaults,
    registry: Registry,
    /// The running session, as its list files are named.
    desktops: Vec<String>,
    /// `$XDG_CONFIG_HOME`
    config: PathBuf,
}

impl World {
    fn from_env() -> Result<Self, Box<AppError>> {
        let home = env_path("HOME").ok_or_else(|| {
            error(
                "FAILURE",
                Exit::Failure,
                "HOME is not set to an absolute path",
                "steelbore-defaults describe --json",
            )
        })?;
        let data = env_path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let config = config::home().unwrap_or_else(|| home.join(".config"));
        let user = std::env::var("USER").unwrap_or_default();

        // A service starts with a shorter environment than a login shell, so
        // the places every Bravais session uses are always added.
        let mut data_dirs = vec![data.clone()];
        data_dirs.extend(env_list("XDG_DATA_DIRS"));
        data_dirs.extend([
            home.join(".local/share/flatpak/exports/share"),
            PathBuf::from("/var/lib/flatpak/exports/share"),
            home.join(".nix-profile/share"),
        ]);
        if !user.is_empty() && !user.contains('/') {
            data_dirs.push(
                Path::new("/etc/profiles/per-user")
                    .join(&user)
                    .join("share"),
            );
        }
        data_dirs.push(PathBuf::from("/run/current-system/sw/share"));

        let mut config_dirs = env_list("XDG_CONFIG_DIRS");
        if config_dirs.is_empty() {
            config_dirs.push(PathBuf::from("/etc/xdg"));
        }

        let app_dirs: Vec<PathBuf> = data_dirs.iter().map(|d| d.join("applications")).collect();
        let mut list_dirs = vec![config.clone()];
        list_dirs.extend(config_dirs);
        list_dirs.extend(app_dirs.iter().cloned());

        let desktops =
            mime::desktop_names(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default());
        let path = env_path(config::REGISTRY_ENV)
            .unwrap_or_else(|| config.join("steelbore/default-apps.json"));
        let registry = Registry::load(&path).map_err(|why| {
            error(
                "INVALID_CONFIG",
                Exit::Failure,
                format!("cannot read `{}`: {why}", path.display()),
                format!("cat {}", quote(&path.to_string_lossy())),
            )
        })?;
        let db = Database::load(&data_dirs);
        Ok(Self {
            store: Store::new(&config, &data),
            apps: apps::scan(&app_dirs, &db),
            defaults: Defaults::load(&mime::list_files(&list_dirs, &desktops), &db),
            db,
            registry,
            desktops,
            config,
        })
    }

    fn default_of(&self, kind: &str) -> Option<(&Named, bool)> {
        self.defaults.of(kind, |id| self.apps.contains_key(id))
    }

    /// The installed default.
    fn working_default(&self, kind: &str) -> Option<&str> {
        self.default_of(kind)
            .filter(|(_, works)| *works)
            .map(|(n, _)| n.app.as_str())
    }

    /// Whether the default of `kind` comes from a file `reset` can change.
    fn is_overridden(&self, kind: &str) -> bool {
        self.default_of(kind).is_some_and(|(n, _)| {
            n.source.parent() == Some(self.config.as_path()) && !n.source.ends_with("mimeapps.list")
        })
    }

    fn is_browser(&self, id: &str) -> bool {
        self.apps.get(id).is_some_and(apps::App::is_browser)
    }

    fn target(&self, text: &str) -> Result<Target, Box<AppError>> {
        let one = |kind: String| Target {
            role: None,
            types: vec![kind],
        };
        let unknown =
            |what: String, hint: &str| Err(error("NOT_FOUND", Exit::NotFound, what, hint));
        let bad = |what: &str| {
            Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                format!("`{text}` is not {what}"),
                "steelbore-defaults type list --json --fields type",
            ))
        };
        if let Some(ext) = text.strip_prefix('.') {
            return match self.db.of_extension(ext) {
                Some(kind) => Ok(one(self.db.canonical(kind))),
                None => unknown(
                    format!("no known type for files named `*.{ext}`"),
                    "steelbore-defaults type list --json --fields type",
                ),
            };
        }
        if let Some(scheme) = text.strip_suffix("://").or_else(|| text.strip_suffix(':')) {
            return mime::of_scheme(scheme).map_or_else(|| bad("a link scheme"), |k| Ok(one(k)));
        }
        if text.contains('/') {
            return if mime::valid_type(text) {
                Ok(one(self.db.canonical(text)))
            } else {
                bad("a type such as application/pdf")
            };
        }
        match self.registry.role(text) {
            Some((name, role)) if role.mime_types.is_empty() => Err(error(
                "NO_TYPES",
                Exit::Usage,
                format!(
                    "the role `{name}` opens no files; it is changed with `app set` and a rebuild"
                ),
                "steelbore-defaults type list --json --fields role,type",
            )),
            Some((name, role)) => Ok(Target {
                role: Some(name.to_owned()),
                types: role
                    .mime_types
                    .iter()
                    .map(|t| self.db.canonical(t))
                    .collect(),
            }),
            None => unknown(
                format!("no role `{text}`; a type looks like application/pdf, .pdf or mailto:"),
                "steelbore-defaults type list --json --fields role,type",
            ),
        }
    }

    /// The installed application a person means: an ID, a registry slug, or a
    /// name. A shared name is narrowed to those that claim one of `kinds`.
    fn find_app(&self, text: &str, kinds: &[String]) -> Result<String, Box<AppError>> {
        const HINT: &str = "steelbore-defaults app list --json --fields id,name";
        for id in [text.to_owned(), format!("{text}.desktop")] {
            if self.apps.contains_key(&id) {
                return Ok(id);
            }
        }
        let lower = text.to_lowercase();
        if let Some(c) = self.registry.catalog.get(&lower) {
            if self.apps.contains_key(&c.desktop_id) {
                return Ok(c.desktop_id.clone());
            }
        }
        let mut named: Vec<&String> = self
            .apps
            .iter()
            .filter(|(_, a)| a.name.to_lowercase() == lower)
            .map(|(id, _)| id)
            .collect();
        if named.len() > 1 {
            let claims = |id: &&String| kinds.iter().any(|k| self.claims(id, k));
            if named.iter().any(claims) {
                named.retain(claims);
            }
        }
        match named.as_slice() {
            [one] => Ok((*one).clone()),
            [] => Err(error(
                "NOT_FOUND",
                Exit::NotFound,
                format!("no installed application `{text}`"),
                HINT,
            )),
            many => {
                let ids: Vec<String> = many.iter().map(|id| format!("`{id}`")).collect();
                Err(error(
                    "AMBIGUOUS",
                    Exit::Conflict,
                    format!("`{text}` is the name of {}; use the ID", ids.join(" and ")),
                    HINT,
                ))
            }
        }
    }

    fn claims(&self, id: &str, kind: &str) -> bool {
        self.apps.get(id).is_some_and(|a| a.types.contains(kind))
    }
}

/// What a TARGET stands for.
struct Target {
    role: Option<String>,
    types: Vec<String>,
}

/// One reported change.
struct Step {
    action: &'static str,
    kind: String,
    /// What opens the type afterwards, if anything is set.
    app: Option<String>,
    was: Option<String>,
}

/// An object without its null members.
fn record(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            Value::Object(map.into_iter().filter(|(_, v)| !v.is_null()).collect())
        }
        other => other,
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
        format!("steelbore-defaults {}", words.join(" "))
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
            "steelbore-defaults describe --json",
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
        (Noun::Type(_) | Noun::App(_), Some((path, why))) => Err(error(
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

/// The command the arguments name, as far as they do: `steelbore-defaults entry`.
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
        Some(format!("steelbore-defaults {}", noun.noun))
    });
    (
        path.unwrap_or_else(|| "steelbore-defaults".to_owned()),
        found,
    )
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
    let schema_hint = path.replacen("steelbore-defaults", "steelbore-defaults schema", 1);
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
                if found.is_some() || path != "steelbore-defaults" {
                    schema_hint
                } else {
                    "steelbore-defaults describe --json".to_owned()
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
        format!("cannot use {e}"),
        format!("ls -la {}", quote(&store.record().to_string_lossy())),
    )
}

impl Run {
    fn dispatch(&self) -> Outcome {
        let lists = matches!(
            self.cli.command,
            Noun::Type(TypeVerb::List { .. } | TypeVerb::Get { .. }) | Noun::App(_)
        );
        if self.out.format == Format::Explore && !lists {
            return Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                "only `type list`, `type get` and `app list` can be browsed",
                "steelbore-defaults type list --format explore",
            ));
        }
        if self.out.format.provider() && !matches!(self.cli.command, Noun::Schema { .. }) {
            return Err(error(
                "INVALID_ARGUMENT",
                Exit::Usage,
                "only `schema` has that format",
                "steelbore-defaults schema --format mcp",
            ));
        }
        let verb = match &self.cli.command {
            Noun::Schema { noun, verb } => return self.schema(noun.as_deref(), verb.as_deref()),
            Noun::Describe => {
                let manifest = schema::describe();
                self.out.emit(&manifest, false, &shaped::yaml(&manifest));
                return Ok(());
            }
            Noun::App(AppVerb::List { browsers }) => {
                return self.apps(&World::from_env()?, *browsers);
            }
            Noun::Type(verb) => verb,
        };
        let world = World::from_env()?;
        match verb {
            TypeVerb::List {
                unset,
                browsers,
                role,
                app,
            } => {
                return self.list(&world, *unset, *browsers, role.as_deref(), app.as_deref());
            }
            TypeVerb::Get { target } => return self.get(&world, target),
            _ => self.check_fields(Records::Steps)?,
        }
        // Reading takes no lock: a write is a rename, never a partial file.
        let _lock = if self.cli.dry_run {
            None
        } else {
            Some(world.store.lock().map_err(|e| io_error(&e, &world.store))?)
        };
        let state = world.store.load().map_err(|e| io_error(&e, &world.store))?;
        match verb {
            TypeVerb::Set {
                target,
                app,
                temporary,
            } => self.set(&world, state, target, app, *temporary),
            TypeVerb::Reset {
                targets,
                all,
                temporary,
            } => self.reset(&world, state, targets, *all, *temporary),
            TypeVerb::Sync => self.sync(&world, state),
            TypeVerb::List { .. } | TypeVerb::Get { .. } => Ok(()),
        }
    }

    fn list(
        &self,
        world: &World,
        unset: bool,
        browsers: bool,
        role: Option<&str>,
        app: Option<&str>,
    ) -> Outcome {
        let only = role.map(|r| world.target(r)).transpose()?;
        let app = app.map(|a| world.find_app(a, &[])).transpose()?;
        let kinds: BTreeSet<&String> = world
            .apps
            .values()
            .flat_map(|a| &a.types)
            .chain(world.defaults.types())
            .collect();
        let mut records = Vec::new();
        let mut by_accident = 0usize;
        for kind in kinds {
            let claimed = apps::claimants(&world.apps, kind);
            let default = world.default_of(kind);
            let works = default.is_some_and(|(_, works)| works);
            let opens = world.working_default(kind).or(claimed.first().copied());
            let web: Vec<&str> = claimed
                .iter()
                .copied()
                .filter(|id| world.is_browser(id))
                .collect();
            let skip = (unset && works)
                || (browsers && web.is_empty())
                || only.as_ref().is_some_and(|t| !t.types.contains(kind))
                || app
                    .as_deref()
                    .is_some_and(|a| opens != Some(a) && !claimed.contains(&a));
            if skip {
                continue;
            }
            if !works && opens.is_some_and(|id| world.is_browser(id)) {
                by_accident += 1;
            }
            records.push(record(json!({
                "type": kind,
                "role": world.registry.owner(kind).map(|(role, _)| role),
                "state": match default { Some((_, true)) => "set", Some(_) => "missing", None => "unset" },
                "default": default.map(|(n, _)| &n.app),
                "opens": opens,
                "source": default.map(|(n, _)| &n.source),
                "apps": claimed,
                "browsers": web,
            })));
        }
        self.print(
            Value::Array(records),
            Records::Types,
            &["type", "state", "opens", "browsers"],
        )?;
        if by_accident > 0 {
            self.out.say(
                Level::Warn,
                "UNSET",
                &format!("types that COSMIC Files opens in a browser because no default is set: {by_accident}"),
                Some("steelbore-defaults type list --unset --browsers"),
            );
        }
        Ok(())
    }

    fn get(&self, world: &World, target: &str) -> Outcome {
        let target = world.target(target)?;
        let mut rows = Vec::new();
        for (id, app) in &world.apps {
            let claims: Vec<&String> = target
                .types
                .iter()
                .filter(|k| app.types.contains(*k))
                .collect();
            let default = target
                .types
                .iter()
                .any(|k| world.working_default(k) == Some(id));
            if default || !claims.is_empty() {
                rows.push((
                    (!default, app.name.to_lowercase()),
                    json!({
                        "id": id, "name": app.name, "default": default,
                        "browser": app.is_browser(), "types": claims,
                    }),
                ));
            }
        }
        // The default first, then the order COSMIC Files uses.
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        let records = rows.into_iter().map(|(_, r)| r).collect();
        self.print(
            records,
            Records::Candidates,
            &["name", "default", "browser", "id"],
        )
    }

    fn apps(&self, world: &World, browsers: bool) -> Outcome {
        let mut opened: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        for kind in world.defaults.types() {
            if let Some(id) = world.working_default(kind) {
                opened.entry(id).or_default().push(kind);
            }
        }
        let records = world
            .apps
            .iter()
            .filter(|(id, a)| {
                if browsers {
                    a.is_browser()
                } else {
                    !a.types.is_empty() || opened.contains_key(id.as_str())
                }
            })
            .map(|(id, a)| {
                json!({
                    "id": id, "name": a.name, "browser": a.is_browser(), "types": a.types,
                    "default_for": opened.get(id.as_str()).cloned().unwrap_or_default(),
                })
            })
            .collect();
        self.print(records, Records::Apps, &["name", "id", "default_for"])
    }

    fn set(
        &self,
        world: &World,
        mut state: State,
        target: &str,
        app: &str,
        temporary: bool,
    ) -> Outcome {
        let target = world.target(target)?;
        let app = world.find_app(app, &target.types)?;
        let kinds: Vec<String> = match target.role.as_deref().and_then(|r| world.registry.role(r)) {
            Some((name, role)) => world
                .registry
                .types_for(name, role, &app)
                .iter()
                .map(|t| world.db.canonical(t))
                .collect(),
            None => target.types,
        };
        let mut edits = BTreeMap::new();
        let mut steps = Vec::new();
        for kind in &kinds {
            let system = world.registry.owner(kind).map(|(_, id)| id.to_owned());
            // The declared application needs no choice, only no other one.
            let choice = (system.as_ref() != Some(&app)).then(|| Choice {
                app: app.clone(),
                system,
                temporary,
            });
            edits.insert(
                kind.clone(),
                choice
                    .as_ref()
                    .map_or(Edit::Clear, |c| Edit::Set(c.app.clone())),
            );
            let before = match &choice {
                Some(c) => state.types.insert(kind.clone(), c.clone()),
                None => state.types.remove(kind),
            };
            let was = world.default_of(kind).map(|(n, _)| n.app.clone());
            if before != choice || was.as_ref() != Some(&app) {
                steps.push(Step {
                    action: "set",
                    kind: kind.clone(),
                    app: Some(app.clone()),
                    was,
                });
            }
        }
        self.commit(world, &state, &edits, &steps)?;
        if !kinds.iter().any(|k| world.claims(&app, k)) {
            self.out.say(
                Level::Warn,
                "NOT_CLAIMED",
                &format!("`{app}` does not say that it can open this"),
                Some(&format!("steelbore-defaults type get {}", quote(&kinds[0]))),
            );
        }
        Ok(())
    }

    fn reset(
        &self,
        world: &World,
        mut state: State,
        targets: &[String],
        all: bool,
        temporary: bool,
    ) -> Outcome {
        let mut kinds: BTreeSet<String> = BTreeSet::new();
        if all {
            kinds.extend(state.types.keys().cloned());
        }
        for t in targets {
            kinds.extend(world.target(t)?.types);
        }
        if temporary {
            kinds.retain(|k| state.types.get(k).is_some_and(|c| c.temporary));
        }
        let mut edits = BTreeMap::new();
        let mut steps = Vec::new();
        for kind in kinds {
            let choice = state.types.remove(&kind);
            if choice.is_some() || world.is_overridden(&kind) {
                steps.push(Step {
                    action: "reset",
                    app: world.registry.owner(&kind).map(|(_, id)| id.to_owned()),
                    was: choice
                        .map(|c| c.app)
                        .or_else(|| world.default_of(&kind).map(|(n, _)| n.app.clone())),
                    kind: kind.clone(),
                });
            }
            edits.insert(kind, Edit::Clear);
        }
        self.commit(world, &state, &edits, &steps)
    }

    fn sync(&self, world: &World, mut state: State) -> Outcome {
        let mut edits = BTreeMap::new();
        let mut steps = Vec::new();
        state.types.retain(|kind, c| {
            let declared = world.registry.owner(kind).map(|(_, id)| id);
            let replaced = declared.is_some_and(|now| {
                now == c.app || c.system.as_deref().is_some_and(|then| then != now)
            });
            if !c.temporary && !replaced {
                return true;
            }
            edits.insert(kind.clone(), Edit::Drop(c.app.clone()));
            steps.push(Step {
                action: "reset",
                kind: kind.clone(),
                app: declared.map(str::to_owned),
                was: Some(c.app.clone()),
            });
            false
        });
        self.commit(world, &state, &edits, &steps)
    }

    /// Write, unless this is a dry run, and report.
    fn commit(
        &self,
        world: &World,
        state: &State,
        edits: &BTreeMap<String, Edit>,
        steps: &[Step],
    ) -> Outcome {
        let mut skipped = Vec::new();
        if !self.cli.dry_run && !edits.is_empty() {
            skipped = world
                .store
                .apply(state, edits, &world.desktops, &world.db)
                .map_err(|e| io_error(&e, &world.store))?;
        }
        let records = steps
            .iter()
            .map(|s| {
                record(json!({
                    "action": s.action, "type": s.kind, "app": s.app, "was": s.was,
                    "applied": !self.cli.dry_run,
                }))
            })
            .collect();
        self.print(records, Records::Steps, &["action", "type", "app", "was"])?;
        for path in skipped {
            self.out.say(
                Level::Warn,
                "LEFT_ALONE",
                &format!("`{}` is a link and was not changed", path.display()),
                Some(&format!("ls -l {}", quote(&path.to_string_lossy()))),
            );
        }
        if steps.is_empty() {
            self.out
                .say(Level::Ok, "NO_CHANGE", "nothing to change", None);
        } else if !self.cli.dry_run {
            let types = if steps.len() == 1 { "type" } else { "types" };
            self.out.say(
                Level::Ok,
                "CHANGED",
                &format!("changed {} {types} in every session", steps.len()),
                None,
            );
        }
        Ok(())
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
                "steelbore-defaults describe --json",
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
                "steelbore-defaults schema",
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
                "steelbore-defaults type list --json",
            )
        })?;
        let picked = explore::run(shaped::records(data), columns, &keys).map_err(|e| {
            error(
                "FAILURE",
                Exit::Failure,
                format!("the interactive view failed: {e}"),
                "steelbore-defaults type list --json",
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
            "steelbore-defaults type list --json",
        ))
    }
}
