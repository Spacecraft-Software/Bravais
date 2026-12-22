// SPDX-License-Identifier: GPL-3.0-or-later
//
// Self-description: `schema` (JSON Schema Draft 2020-12, and the same in the
// shape each model provider's function calling expects) and `describe`.
//
// Parameters, their types and their help come from the clap definitions in
// cli.rs. COMMANDS adds only what clap cannot know: what a command returns,
// which exit codes it has, and examples. A test fails when the two disagree.

use serde_json::{json, Map, Value};

use crate::cli::{self, ABOUT, MAX_ARG};
use crate::config;
use crate::output::{Format, MAINTAINER, WEBSITE};

/// What a command returns, by its record fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Records {
    Types,
    Candidates,
    Apps,
    Steps,
    /// One document, not records.
    Document,
}

pub const TYPE_FIELDS: [&str; 8] = [
    "type", "role", "state", "default", "opens", "source", "apps", "browsers",
];
pub const CANDIDATE_FIELDS: [&str; 5] = ["id", "name", "default", "browser", "types"];
pub const APP_FIELDS: [&str; 5] = ["id", "name", "browser", "types", "default_for"];
pub const STEP_FIELDS: [&str; 5] = ["action", "type", "app", "was", "applied"];

impl Records {
    pub const fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Types => &TYPE_FIELDS,
            Self::Candidates => &CANDIDATE_FIELDS,
            Self::Apps => &APP_FIELDS,
            Self::Steps => &STEP_FIELDS,
            Self::Document => &[],
        }
    }

    fn schema(self) -> Value {
        let text = json!({ "type": "string" });
        let flag = json!({ "type": "boolean" });
        let list = json!({ "type": "array", "items": text });
        let properties = match self {
            Self::Types => json!({
                "type": text, "role": text,
                "state": { "type": "string", "enum": ["set", "unset", "missing"],
                           "description": "whether a default is set, and installed" },
                "default": text,
                "opens": { "type": "string", "description": "what opens it: the default, or without one the first claimant by name, which is what COSMIC Files starts" },
                "source": text, "apps": list, "browsers": list
            }),
            Self::Candidates => json!({
                "id": text, "name": text, "default": flag, "browser": flag, "types": list
            }),
            Self::Apps => json!({
                "id": text, "name": text, "browser": flag, "types": list, "default_for": list
            }),
            Self::Steps => json!({
                "action": { "type": "string", "enum": ["set", "reset"] },
                "type": text, "app": text, "was": text, "applied": flag
            }),
            Self::Document => return json!({ "type": "object" }),
        };
        json!({ "type": "array", "items": {
            "type": "object", "properties": properties, "additionalProperties": false
        } })
    }
}

/// One command, beyond what clap knows about it.
#[derive(Debug)]
pub struct Command {
    pub noun: &'static str,
    pub verb: &'static str,
    pub records: Records,
    pub writes: bool,
    pub exits: &'static [u8],
    pub examples: &'static [(&'static str, &'static str)],
}

pub const COMMANDS: &[Command] = &[
    Command {
        noun: "type",
        verb: "list",
        records: Records::Types,
        writes: false,
        exits: &[0, 1, 2, 3],
        examples: &[
            (
                "steelbore-defaults type list --unset --browsers",
                "What a browser may open because nothing is set",
            ),
            (
                "steelbore-defaults type list --json --fields type,opens",
                "Every type and what opens it, as JSON",
            ),
        ],
    },
    Command {
        noun: "type",
        verb: "get",
        records: Records::Candidates,
        writes: false,
        exits: &[0, 1, 2, 3],
        examples: &[
            (
                "steelbore-defaults type get .pdf",
                "Which applications can open PDF files",
            ),
            (
                "steelbore-defaults type get mailto: --json",
                "The same for e-mail links, as JSON",
            ),
        ],
    },
    Command {
        noun: "type",
        verb: "set",
        records: Records::Steps,
        writes: true,
        exits: &[0, 1, 2, 3, 4, 5],
        examples: &[
            (
                "steelbore-defaults type set .pdf okular --dry-run",
                "What this would change",
            ),
            (
                "steelbore-defaults type set browser firefox --json",
                "Use Firefox for every type of the browser role",
            ),
        ],
    },
    Command {
        noun: "type",
        verb: "reset",
        records: Records::Steps,
        writes: true,
        exits: &[0, 1, 2, 3, 4, 5],
        examples: &[
            (
                "steelbore-defaults type reset .pdf",
                "Go back to what the system declares",
            ),
            (
                "steelbore-defaults type reset --all --json",
                "Take every choice back",
            ),
        ],
    },
    Command {
        noun: "type",
        verb: "sync",
        records: Records::Steps,
        writes: true,
        exits: &[0, 1, 2, 4, 5],
        examples: &[
            (
                "steelbore-defaults type sync --dry-run",
                "Which choices a rebuild has made obsolete",
            ),
            ("steelbore-defaults type sync --json", "Drop them"),
        ],
    },
    Command {
        noun: "app",
        verb: "list",
        records: Records::Apps,
        writes: false,
        exits: &[0, 1, 2, 3],
        examples: &[
            (
                "steelbore-defaults app list --browsers",
                "The browsers, and what each is the default for",
            ),
            (
                "steelbore-defaults app list --json --fields id,name",
                "Every application, as compact JSON",
            ),
        ],
    },
    Command {
        noun: "schema",
        verb: "",
        records: Records::Document,
        writes: false,
        exits: &[0, 2, 3],
        examples: &[
            (
                "steelbore-defaults schema type set",
                "The schema of one command",
            ),
            (
                "steelbore-defaults schema --json",
                "The schema of every command",
            ),
        ],
    },
    Command {
        noun: "describe",
        verb: "",
        records: Records::Document,
        writes: false,
        exits: &[0, 2],
        examples: &[
            ("steelbore-defaults describe", "What this tool can do"),
            (
                "steelbore-defaults describe --json",
                "The same, as compact JSON",
            ),
        ],
    },
];

const fn exit_text(code: u8) -> &'static str {
    match code {
        0 => "SUCCESS",
        1 => "FAILURE, INVALID_CONFIG or INTERNAL_ERROR",
        2 => "INVALID_ARGUMENT, MISSING_ARGUMENT, NO_TYPES (the role opens no files) or FEATURE_UNAVAILABLE",
        3 => "NOT_FOUND: no such type, role, application or command",
        4 => "PERMISSION_DENIED: a file cannot be written",
        5 => "AMBIGUOUS (several applications have that name) or DAMAGED_RECORD (choices.json cannot be read; nothing was changed)",
        _ => "",
    }
}

/// Every `diagnostic.code` this tool emits.
const DIAGNOSTIC_CODES: [&str; 8] = [
    "ACCESSIBILITY",
    "CHANGED",
    "LEFT_ALONE",
    "NOT_CLAIMED",
    "NO_CHANGE",
    "THEME",
    "TUI_FALLBACK",
    "UNSET",
];

impl Command {
    pub fn path(&self) -> String {
        let path = format!("steelbore-defaults {} {}", self.noun, self.verb);
        path.trim_end().to_owned()
    }

    /// The name a model calls it by.
    fn tool_name(&self) -> String {
        self.path().replace([' ', '-'], "_")
    }

    fn clap<'a>(&self, root: &'a clap::Command) -> Option<&'a clap::Command> {
        let noun = root.find_subcommand(self.noun)?;
        if self.verb.is_empty() {
            Some(noun)
        } else {
            noun.find_subcommand(self.verb)
        }
    }

    fn about(&self, root: &clap::Command) -> String {
        self.clap(root)
            .and_then(clap::Command::get_about)
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    /// The accepted input as a JSON Schema object.
    fn parameters(&self, root: &clap::Command) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for arg in self
            .clap(root)
            .into_iter()
            .flat_map(clap::Command::get_arguments)
        {
            let id = arg.get_id().as_str();
            if id == "help" || id == "version" || arg.is_global_set() {
                continue;
            }
            properties.insert(id.to_owned(), parameter(arg));
            if arg.is_required_set() {
                required.push(Value::from(id));
            }
        }
        // The global flags that change what this command does or returns.
        if self.records != Records::Document {
            properties.insert(
                "fields".to_owned(),
                json!({ "type": "array", "items": { "type": "string", "enum": self.records.fields() },
                        "description": "Return only these fields (--fields a,b)" }),
            );
        }
        if self.writes {
            properties.insert(
                "dry_run".to_owned(),
                json!({ "type": "boolean", "default": false, "description": "Report what would change and change nothing" }),
            );
        }
        json!({
            "type": "object", "properties": properties, "required": required, "additionalProperties": false
        })
    }

    fn document(&self, root: &clap::Command) -> Value {
        let exits: Map<String, Value> = self
            .exits
            .iter()
            .map(|c| (c.to_string(), Value::from(exit_text(*c))))
            .collect();
        let examples: Vec<Value> = self
            .examples
            .iter()
            .map(|(c, d)| json!({ "command": c, "description": d, "expected_exit_code": 0 }))
            .collect();
        // `schema` prints the bare document; everything else is enveloped.
        let output = if self.noun == "schema" {
            json!({ "type": "object" })
        } else {
            json!({ "type": "object", "required": ["metadata", "data"], "properties": {
                "metadata": { "$ref": "#/$defs/metadata" }, "data": self.records.schema()
            } })
        };
        json!({
            "command": self.path(),
            "name": self.tool_name(),
            "description": self.about(root),
            "parameters": self.parameters(root),
            "output_schema": output,
            "exit_codes": exits,
            "examples": examples,
            "supports_json": true,
            "supports_dry_run": self.writes,
            "idempotent": true,
            "destructive": false
        })
    }
}

fn parameter(arg: &clap::Arg) -> Value {
    let mut one = json!({ "type": "string", "minLength": 1, "maxLength": MAX_ARG });
    let choices: Vec<String> = arg
        .get_possible_values()
        .iter()
        .map(|v| v.get_name().to_owned())
        .collect();
    let mut out = if matches!(arg.get_action(), clap::ArgAction::SetTrue) {
        json!({ "type": "boolean", "default": false })
    } else if !choices.is_empty() {
        json!({ "type": "string", "enum": choices })
    } else if matches!(arg.get_action(), clap::ArgAction::Append) {
        json!({ "type": "array", "items": one.take() })
    } else {
        one
    };
    if let Some(help) = arg.get_help() {
        out["description"] = Value::from(help.to_string());
    }
    out
}

/// The shapes every command shares.
fn definitions() -> Value {
    let text = json!({ "type": "string" });
    let time = json!({ "type": "string", "format": "date-time" });
    json!({
        "metadata": { "type": "object",
            "required": ["tool", "version", "command", "timestamp"],
            "properties": {
                "tool": text, "version": text, "command": text, "timestamp": time, "tool_agent": text,
                "dry_run": { "type": "boolean" }, "maintainer": text, "website": text
            } },
        "error": { "type": "object",
            "required": ["code", "exit_code", "message", "hint", "timestamp", "command"],
            "properties": {
                "code": text, "exit_code": { "type": "integer" }, "message": text, "hint": text,
                "timestamp": time, "command": text, "docs_url": text
            } },
        "diagnostic": { "type": "object",
            "required": ["severity", "code", "message", "timestamp", "command"],
            "properties": {
                "severity": { "type": "string", "enum": ["ok", "warn", "info"] },
                "code": { "type": "string", "enum": DIAGNOSTIC_CODES },
                "message": text, "hint": text, "reason": text, "timestamp": time, "command": text
            } }
    })
}

/// Long names of the global flags, from clap.
fn global_flags(root: &clap::Command) -> Vec<String> {
    let mut out: Vec<String> = root
        .get_arguments()
        .flat_map(|a| {
            let short = a.get_short().filter(|_| a.get_long().is_none());
            a.get_long_and_visible_aliases()
                .unwrap_or_default()
                .into_iter()
                .map(|l| format!("--{l}"))
                .chain(short.map(|s| format!("-{s}")))
        })
        .collect();
    out.extend(["--help".to_owned(), "--version".to_owned()]);
    out
}

/// Strict function calling wants every property listed as required, and an
/// optional one marked by also accepting null.
fn strict(mut schema: Value) -> Value {
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    let mut names = Vec::new();
    if let Some(properties) = schema["properties"].as_object_mut() {
        for (name, p) in properties {
            names.push(Value::from(name.as_str()));
            // Keywords strict mode does not take.
            strip(p);
            if !required.iter().any(|r| r == name.as_str()) {
                let kind = p["type"].clone();
                p["type"] = json!([kind, "null"]);
                if let Some(choices) = p.get_mut("enum").and_then(Value::as_array_mut) {
                    choices.push(Value::Null);
                }
            }
        }
    }
    schema["required"] = Value::Array(names);
    schema
}

fn strip(p: &mut Value) {
    if let Some(map) = p.as_object_mut() {
        for key in ["default", "minLength", "maxLength", "additionalProperties"] {
            map.remove(key);
        }
        if let Some(items) = map.get_mut("items") {
            strip(items);
        }
    }
}

/// Gemini spells types in capitals and ignores the rest.
fn gemini(mut schema: Value) -> Value {
    fn walk(v: &mut Value) {
        strip(v);
        let Some(map) = v.as_object_mut() else { return };
        if let Some(Value::String(t)) = map.get_mut("type") {
            *t = t.to_uppercase();
        }
        if let Some(items) = map.get_mut("items") {
            walk(items);
        }
        if let Some(Value::Object(properties)) = map.get_mut("properties") {
            properties.values_mut().for_each(walk);
        }
    }
    walk(&mut schema);
    schema
}

/// The schema of the commands under `noun` and `verb`, or `None` when there
/// is no such command.
pub fn schema(noun: Option<&str>, verb: Option<&str>, format: Format) -> Option<Value> {
    let root = cli::command();
    let picked: Vec<&Command> = COMMANDS
        .iter()
        .filter(|c| noun.is_none_or(|n| n == c.noun) && verb.is_none_or(|v| v == c.verb))
        .collect();
    if picked.is_empty() {
        return None;
    }
    let tools = |key: &str| -> Value {
        picked
            .iter()
            .map(|c| {
                let mut tool = json!({ "name": c.tool_name(), "description": c.about(&root) });
                tool[key] = c.parameters(&root);
                tool
            })
            .collect()
    };
    Some(match format {
        Format::Anthropic => tools("input_schema"),
        Format::Mcp => json!({ "tools": tools("inputSchema") }),
        Format::Openai => picked
            .iter()
            .map(|c| {
                json!({ "type": "function", "function": {
                    "name": c.tool_name(), "description": c.about(&root),
                    "parameters": strict(c.parameters(&root)), "strict": true
                } })
            })
            .collect(),
        Format::Gemini => {
            let list: Vec<Value> = picked
                .iter()
                .map(|c| json!({ "name": c.tool_name(), "description": c.about(&root), "parameters": gemini(c.parameters(&root)) }))
                .collect();
            json!({ "function_declarations": list })
        }
        _ => {
            let mut out = if let ([one], Some(_)) = (picked.as_slice(), noun) {
                one.document(&root)
            } else {
                let exits: Map<String, Value> = (0..=5u8)
                    .map(|c| (c.to_string(), Value::from(exit_text(c))))
                    .collect();
                json!({
                    "title": "steelbore-defaults",
                    "description": ABOUT,
                    "commands": picked.iter().map(|c| c.document(&root)).collect::<Vec<_>>(),
                    "global_flags": global_flags(&root),
                    "exit_codes": exits,
                    "environment": config::environment()
                })
            };
            out["$schema"] = Value::from("https://json-schema.org/draft/2020-12/schema");
            out["$defs"] = definitions();
            out
        }
    })
}

pub fn describe() -> Value {
    let root = cli::command();
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|c| {
            json!({
                "name": c.path(), "description": c.about(&root), "supports_json": true,
                "supports_dry_run": c.writes, "idempotent": true, "destructive": false
            })
        })
        .collect();
    let mut formats = vec!["json", "jsonl", "yaml", "csv"];
    if cfg!(feature = "tui") {
        formats.push("explore");
    }
    json!({
        "tool": env!("CARGO_PKG_NAME"),
        "version": env!("CARGO_PKG_VERSION"),
        "description": ABOUT,
        "license": "GPL-3.0-or-later",
        "homepage": WEBSITE,
        "maintainer": MAINTAINER,
        "commands": commands,
        "global_flags": global_flags(&root),
        "output_formats": formats,
        "schema_formats": ["json", "anthropic", "openai", "gemini", "mcp"],
        "mcp_available": false,
        "schema_command": "steelbore-defaults schema",
        "context_files": ["AGENTS.md", "pkgs/steelbore-defaults/SKILL.md", "CONTRIBUTING.md"],
        "reads": ["$XDG_DATA_HOME/applications", "$XDG_DATA_DIRS/*/applications", "$XDG_DATA_DIRS/*/mime",
                  "mimeapps.list", "$XDG_CONFIG_HOME/steelbore/default-apps.json",
                  "$XDG_CONFIG_HOME/steelbore/defaults.json"],
        "writes": ["$XDG_CONFIG_HOME/<desktop>-mimeapps.list", "$XDG_DATA_HOME/steelbore-defaults"],
        "privileges": "none"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_and_the_parser_name_the_same_commands() {
        let root = cli::command();
        let mut parsed = Vec::new();
        for noun in root.get_subcommands() {
            let verbs: Vec<_> = noun.get_subcommands().collect();
            if verbs.is_empty() {
                parsed.push(format!("steelbore-defaults {}", noun.get_name()));
            }
            for v in verbs {
                parsed.push(format!(
                    "steelbore-defaults {} {}",
                    noun.get_name(),
                    v.get_name()
                ));
            }
        }
        let table: Vec<String> = COMMANDS.iter().map(Command::path).collect();
        assert_eq!(parsed, table);
        for c in COMMANDS {
            assert!(c.examples.len() >= 2, "{}", c.path());
            assert!(c.examples.iter().any(|(e, _)| e.contains("--json")));
        }
    }

    #[test]
    fn parameters_come_from_the_parser() {
        let s = schema(Some("type"), Some("set"), Format::Json).unwrap();
        assert_eq!(s["parameters"]["required"], json!(["target", "app"]));
        let s = schema(Some("type"), Some("reset"), Format::Json).unwrap();
        assert_eq!(s["parameters"]["properties"]["targets"]["type"], "array");
        assert!(schema(Some("nope"), None, Format::Json).is_none());
    }

    #[test]
    fn provider_shapes() {
        let one = |f| schema(Some("type"), Some("set"), f).unwrap();
        assert_eq!(
            one(Format::Anthropic)[0]["name"],
            "steelbore_defaults_type_set"
        );
        assert_eq!(
            one(Format::Mcp)["tools"][0]["inputSchema"]["type"],
            "object"
        );
        let f = &one(Format::Openai)[0]["function"];
        assert_eq!(f["parameters"]["additionalProperties"], false);
        assert_eq!(
            f["parameters"]["required"].as_array().map(Vec::len),
            f["parameters"]["properties"].as_object().map(Map::len)
        );
        assert_eq!(f["parameters"]["properties"]["app"]["type"], "string");
        assert_eq!(
            f["parameters"]["properties"]["dry_run"]["type"],
            json!(["boolean", "null"])
        );
        let g = &one(Format::Gemini)["function_declarations"][0]["parameters"];
        assert_eq!(g["properties"]["app"]["type"], "STRING");
        assert_eq!(g["properties"]["fields"]["items"]["type"], "STRING");
    }
}
