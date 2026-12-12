// SPDX-License-Identifier: GPL-3.0-or-later
//
// The Steelbore theme (Standard §11): which member of the palette family
// renders this run, resolved per §11.6, with every colour read from the
// palette contract `steelbore.toml` embedded at build time (§11.4: values are
// read, never retyped). Nothing in Cyclorama names a hex value; every colour is
// one of the §11.1 role tokens below.

use std::path::{Path, PathBuf};

use ratatui::style::Color;

/// The palette contract, copied into `OUT_DIR` by build.rs from the file Nix
/// names in `CYCLORAMA_PALETTE_TOML` (the `construct` input's steelbore.toml).
const PALETTE_TOML: &str = include_str!(concat!(env!("OUT_DIR"), "/steelbore.toml"));

/// The §11.1 role tokens, resolved to terminal colours.
#[derive(Debug, Clone)]
pub struct Theme {
    pub slug: String,
    /// Which §11.6 source decided the base palette (reported by `describe`
    /// and under `--verbose`).
    pub source: &'static str,
    pub background: Color,
    pub surface: Color,
    pub foreground: Color,
    pub accent: Color,
    pub success: Color,
    pub error: Color,
    pub warning: Color,
    pub info: Color,
    pub focus: Color,
    pub border: Color,
    /// `steelbore-mono` binds `focus` to reverse video rather than a hue.
    pub focus_reverse: bool,
    /// The `background` role as `#rrggbb`, when the theme binds it to a hex
    /// (every palette does; `steelbore-mono` does not).
    pub background_hex: Option<String>,
}

/// What the caller and the environment say, gathered so resolution itself is
/// a pure function (and testable).
#[derive(Debug, Default, Clone)]
pub struct Inputs {
    pub flag: Option<String>,
    pub user_file: Option<String>,
    pub env: Option<String>,
    pub system_file: Option<String>,
    pub no_color: bool,
    pub accessible: bool,
}

impl Inputs {
    /// Read the live sources: the per-user and system declarations, the
    /// environment variable, `NO_COLOR`.
    /// `no_color` is the caller's `--no-color` / `--color never`.
    pub fn from_system(flag: Option<String>, accessible: bool, no_color: bool) -> Self {
        let doc = palette();
        let res = doc.get("resolution");
        let text = |k: &str, d: &str| {
            res.and_then(|r| r.get(k))
                .and_then(toml::Value::as_str)
                .unwrap_or(d)
                .to_owned()
        };
        let env_var = text("env-var", "SPACECRAFT_THEME");
        let system = PathBuf::from(text("system-file", "/etc/steelbore/theme.toml"));
        Self {
            flag,
            user_file: user_declaration().as_deref().and_then(read_active),
            env: std::env::var(env_var).ok().filter(|s| !s.is_empty()),
            system_file: read_active(&system),
            // no-color.org: set *and non-empty*.
            no_color: no_color || std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
            accessible,
        }
    }
}

/// `$XDG_CONFIG_HOME/steelbore/theme.toml`, XDG's default `~/.config` when
/// the variable is unset.
fn user_declaration() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("steelbore/theme.toml"))
}

/// The `active` slug of a §11.6.4 declaration file, if it has one.
fn read_active(path: &Path) -> Option<String> {
    active_of(&std::fs::read_to_string(path).ok()?)
}

/// `[theme] active = "<slug>"`, the shape modules/theme/declaration.nix and
/// `theme now` write; a top-level `active` is accepted too.
fn active_of(text: &str) -> Option<String> {
    let doc: toml::Table = text.parse().ok()?;
    doc.get("theme")
        .and_then(toml::Value::as_table)
        .and_then(|t| t.get("active"))
        .or_else(|| doc.get("active"))?
        .as_str()
        .map(str::to_owned)
}

/// The embedded contract, parsed. A build that embeds an unparsable file is
/// a packaging bug, caught by the unit tests before it ships.
fn palette() -> toml::Table {
    PALETTE_TOML.parse().unwrap_or_default()
}

/// Resolve the theme from live sources.
pub fn resolve_live(flag: Option<String>, accessible: bool, no_color: bool) -> Theme {
    resolve(&palette(), &Inputs::from_system(flag, accessible, no_color))
}

/// §11.6 two-stage resolution. Stage 1 picks a base palette from the first
/// usable source; stage 2 picks a variant of it. An unusable slug (unknown,
/// unregistered, or a typo) falls through to the next source, never fails.
pub fn resolve(doc: &toml::Table, inputs: &Inputs) -> Theme {
    let themes = doc.get("themes").and_then(toml::Value::as_table);
    let meta = doc.get("meta").and_then(toml::Value::as_table);
    let listed = |key: &str, slug: &str| {
        meta.and_then(|m| m.get(key))
            .and_then(toml::Value::as_array)
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(slug)))
    };
    let usable = |slug: &str| {
        themes.is_some_and(|t| t.contains_key(slug))
            && (listed("registered-set", slug) || listed("palette-family", slug))
    };
    let default = meta
        .and_then(|m| m.get("default-theme"))
        .and_then(toml::Value::as_str)
        .unwrap_or("steelbore")
        .to_owned();

    let candidates = [
        (inputs.flag.clone(), "--theme"),
        (inputs.user_file.clone(), "per-user declaration"),
        (inputs.env.clone(), "SPACECRAFT_THEME"),
        (inputs.system_file.clone(), "system declaration"),
    ];
    let (base, source) = candidates
        .into_iter()
        .find_map(|(slug, src)| slug.filter(|s| usable(s)).map(|s| (s, src)))
        .unwrap_or((default, "default"));

    let pinned = base.ends_with("-high-contrast") || base.ends_with("-mono");
    let mono = meta
        .and_then(|m| m.get("mono-theme"))
        .and_then(toml::Value::as_str)
        .unwrap_or("steelbore-mono");
    let slug = if pinned {
        base
    } else if inputs.no_color && usable(mono) {
        mono.to_owned()
    } else if inputs.accessible && usable(&format!("{base}-high-contrast")) {
        format!("{base}-high-contrast")
    } else {
        base
    };

    let table = themes
        .and_then(|t| t.get(&slug))
        .and_then(toml::Value::as_table);
    build(slug, source, table)
}

/// Bind the roles of one `[themes.<slug>]` table, with the same fallbacks
/// lib/palette.nix applies (info → structure → accent, surface → background,
/// warning → error, focus → success, border → structure).
fn build(slug: String, source: &'static str, table: Option<&toml::Table>) -> Theme {
    let raw = |k: &str| table.and_then(|t| t.get(k)).and_then(toml::Value::as_str);
    let role = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| raw(k))
            .map_or(Color::Reset, to_color)
    };
    Theme {
        source,
        background: role(&["background"]),
        surface: role(&["surface", "background"]),
        foreground: role(&["foreground"]),
        accent: role(&["accent"]),
        success: role(&["success"]),
        error: role(&["error"]),
        warning: role(&["warning", "error"]),
        info: role(&["info", "structure", "accent"]),
        focus: role(&["focus", "success"]),
        border: role(&["border", "structure", "accent"]),
        focus_reverse: raw("focus") == Some("reverse-video"),
        background_hex: raw("background")
            .filter(|v| parse_hex(v).is_some())
            .map(str::to_owned),
        slug,
    }
}

/// `#rrggbb` → its three channels.
pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some((ch(0)?, ch(2)?, ch(4)?))
}

/// A role value: a hex, or (in `steelbore-mono`) an ANSI colour name that
/// defers the hue to the user's terminal palette (§11.1.1).
fn to_color(v: &str) -> Color {
    if let Some((r, g, b)) = parse_hex(v) {
        return Color::Rgb(r, g, b);
    }
    match v {
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "white" => Color::Gray,
        "bright-white" => Color::White,
        _ => Color::Reset,
    }
}

/// The SGR escape that sets `c` as the foreground, for line output outside
/// the TUI.
pub fn ansi_fg(c: Color) -> String {
    match c {
        Color::Rgb(r, g, b) => format!("\x1b[38;2;{r};{g};{b}m"),
        Color::Black => "\x1b[30m".to_owned(),
        Color::Red => "\x1b[31m".to_owned(),
        Color::Green => "\x1b[32m".to_owned(),
        Color::Yellow => "\x1b[33m".to_owned(),
        Color::Blue => "\x1b[34m".to_owned(),
        Color::Magenta => "\x1b[35m".to_owned(),
        Color::Cyan => "\x1b[36m".to_owned(),
        Color::Gray => "\x1b[37m".to_owned(),
        Color::White => "\x1b[97m".to_owned(),
        _ => "\x1b[39m".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A two-palette fixture with the contract's shape. The colour values are
    // test data, not UI colours.
    const FIXTURE: &str = r##"
        [meta]
        default-theme = "steelbore"
        mono-theme = "steelbore-mono"
        palette-family = ["steelbore", "steelbore-blackpinkpanther"]
        registered-set = ["steelbore", "steelbore-high-contrast",
                          "steelbore-blackpinkpanther", "steelbore-mono"]
        [themes.steelbore]
        background = "#000010"
        foreground = "#eeeeee"
        accent = "#ff8800"
        success = "#00ff00"
        error = "#ff0000"
        [themes.steelbore-high-contrast]
        background = "#000010"
        foreground = "#ffffff"
        accent = "#ffaa00"
        success = "#00ff00"
        error = "#ff4444"
        [themes.steelbore-blackpinkpanther]
        background = "#000000"
        foreground = "#ffffff"
        accent = "#f400a1"
        structure = "#ff46aa"
        success = "#5be49b"
        error = "#ff6b6b"
        focus = "#f400a1"
        [themes.steelbore-mono]
        background = "default"
        foreground = "default"
        accent = "bright-white"
        structure = "blue"
        success = "green"
        error = "red"
        focus = "reverse-video"
    "##;

    fn doc() -> toml::Table {
        FIXTURE.parse().unwrap_or_default()
    }

    #[test]
    fn the_embedded_contract_parses_and_has_the_default() {
        let d = palette();
        assert!(d.get("themes").and_then(|t| t.get("steelbore")).is_some());
    }

    #[test]
    fn falls_back_to_the_default() {
        let t = resolve(&doc(), &Inputs::default());
        assert_eq!(t.slug, "steelbore");
        assert_eq!(t.source, "default");
    }

    #[test]
    fn source_order_and_fall_through() {
        let i = Inputs {
            flag: Some("no-such-theme".into()),
            user_file: None,
            env: Some("steelbore-blackpinkpanther".into()),
            system_file: Some("steelbore".into()),
            ..Inputs::default()
        };
        let t = resolve(&doc(), &i);
        assert_eq!(t.slug, "steelbore-blackpinkpanther");
        assert_eq!(t.source, "SPACECRAFT_THEME");
        let i = Inputs {
            user_file: Some("steelbore".into()),
            ..i
        };
        assert_eq!(resolve(&doc(), &i).source, "per-user declaration");
    }

    #[test]
    fn no_color_selects_mono() {
        let i = Inputs {
            env: Some("steelbore-blackpinkpanther".into()),
            no_color: true,
            ..Inputs::default()
        };
        let t = resolve(&doc(), &i);
        assert_eq!(t.slug, "steelbore-mono");
        assert!(t.focus_reverse);
        assert_eq!(t.background_hex, None);
    }

    #[test]
    fn accessible_selects_the_high_contrast_sibling_when_registered() {
        let i = Inputs {
            accessible: true,
            ..Inputs::default()
        };
        assert_eq!(resolve(&doc(), &i).slug, "steelbore-high-contrast");
        // No sibling registered: the base stays.
        let i = Inputs {
            env: Some("steelbore-blackpinkpanther".into()),
            accessible: true,
            ..Inputs::default()
        };
        assert_eq!(resolve(&doc(), &i).slug, "steelbore-blackpinkpanther");
    }

    #[test]
    fn role_fallbacks_follow_palette_nix() {
        let t = resolve(&doc(), &Inputs::default());
        // steelbore in the fixture binds no focus/border/warning/surface.
        assert_eq!(t.focus, t.success);
        assert_eq!(t.warning, t.error);
        assert_eq!(t.surface, t.background);
        assert_eq!(t.border, t.accent);
        assert_eq!(t.background_hex.as_deref(), Some("#000010"));
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#0a0B0c"), Some((10, 11, 12)));
        assert_eq!(parse_hex("0a0b0c"), None);
        assert_eq!(parse_hex("#0a0b0"), None);
        assert_eq!(parse_hex("#zz0000"), None);
    }

    #[test]
    fn declarations_are_read_from_the_theme_table() {
        assert_eq!(
            active_of("[theme]\nactive = \"steelbore-hanzo\"\n").as_deref(),
            Some("steelbore-hanzo")
        );
        assert_eq!(
            active_of("active = \"steelbore\"\n").as_deref(),
            Some("steelbore")
        );
        assert_eq!(active_of("[other]\nactive = 1\n"), None);
    }
}

// Rust guideline compliant 2026-05-18
