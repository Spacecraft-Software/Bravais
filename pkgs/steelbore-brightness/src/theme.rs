// SPDX-License-Identifier: GPL-3.0-or-later
//
// The `steelbore` theme binding and system theme resolution (Standard §11.1,
// §11.6). Role tokens come from `data/themes.json`, generated from the palette
// contract (`data/gen-themes.py`); no colour value is typed anywhere else in
// the crate.
//
// Resolution is two-stage so an accessibility signal chooses a variant of the
// palette, never a different palette:
//
//   stage 1, base palette:  --theme  >  per-user declaration  >
//                           SPACECRAFT_THEME  >  system declaration  >  default
//   stage 2, variant:       a pinned variant slug  >  NO_COLOR (mono)  >
//                           cvd = true  >  accessible mode (high contrast)
//
// The resolver is pkgs/preflight/src/theme.rs; build.rs points at preflight's
// generated table, so the values are stored once.
//
// An unusable slug is skipped, never fatal: resolution falls one source lower.
// The platform light/dark preference (source 5) is GUI-only and not read here.
//
// Rust guideline compliant 2026-05-18

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

const DATA: &str = include_str!(env!("STEELBORE_THEMES"));
const ENV_VAR: &str = "SPACECRAFT_THEME";
const SYSTEM_FILE: &str = "/etc/steelbore/theme.toml";

pub type Rgb = (u8, u8, u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Background,
    Foreground,
    Accent,
    Structure,
    Success,
    Error,
    Warning,
    Focus,
}

#[derive(Debug, Deserialize)]
struct Tokens {
    background: String,
    foreground: String,
    accent: String,
    structure: String,
    success: String,
    error: String,
    warning: String,
    focus: String,
}

#[derive(Debug, Deserialize)]
struct Table {
    default: String,
    mono: String,
    variants: Vec<String>,
    themes: std::collections::BTreeMap<String, Tokens>,
    cvd: std::collections::BTreeMap<String, String>,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    // The data is embedded and checked by a unit test; an unparseable table is
    // a build defect, and the fallback below keeps the tool running mono.
    T.get_or_init(|| {
        serde_json::from_str(DATA).unwrap_or_else(|_| Table {
            default: String::new(),
            mono: "steelbore-mono".to_owned(),
            variants: Vec::new(),
            themes: std::collections::BTreeMap::new(),
            cvd: std::collections::BTreeMap::new(),
        })
    })
}

/// How many colours the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    True,
    Indexed,
    Basic,
}

impl Depth {
    pub fn detect() -> Self {
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        if colorterm.contains("truecolor") || colorterm.contains("24bit") {
            Self::True
        } else if term.contains("256color") {
            Self::Indexed
        } else {
            Self::Basic
        }
    }
}

/// What resolution decided, kept for the process lifetime.
#[derive(Debug)]
pub struct Active {
    pub slug: String,
    /// Which source decided the base palette (reported under `--verbose`).
    pub source: String,
    /// `None` is `steelbore-mono`: the terminal's own 4-bit palette.
    roles: Option<Tokens>,
    pub depth: Depth,
}

/// Inputs to resolution; everything the environment contributes, so tests can
/// supply their own.
#[derive(Debug, Default)]
pub struct Inputs {
    pub flag: Option<String>,
    pub env: Option<String>,
    pub user_file: Option<PathBuf>,
    pub system_file: Option<PathBuf>,
    pub no_color: bool,
    pub accessible: bool,
}

impl Inputs {
    pub fn from_env(flag: Option<String>, accessible: bool) -> Self {
        let user = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
            .map(|d| d.join("steelbore/theme.toml"));
        Self {
            flag,
            env: std::env::var(ENV_VAR).ok(),
            user_file: user,
            system_file: Some(PathBuf::from(SYSTEM_FILE)),
            no_color: std::env::var_os("NO_COLOR").is_some(),
            accessible,
        }
    }
}

#[derive(Debug, Default)]
struct Declaration {
    active: Option<String>,
    cvd: Option<bool>,
}

/// The two keys read here from a declaration file: `active = "<slug>"`
/// and `cvd = true|false`. A declaration carries slugs, never colours.
fn read_declaration(path: Option<&Path>) -> Declaration {
    let mut d = Declaration::default();
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
        return d;
    };
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim().trim_matches('"');
        match k.trim() {
            "active" if !v.is_empty() => d.active = Some(v.to_owned()),
            "cvd" => d.cvd = Some(v == "true"),
            _ => {}
        }
    }
    d
}

fn known(slug: &str) -> bool {
    let t = table();
    slug == t.mono || t.themes.contains_key(slug)
}

fn is_variant(slug: &str) -> bool {
    let t = table();
    slug == t.mono || t.variants.iter().any(|v| v == slug)
}

/// Stage 1 then stage 2. Returns the slug and the source that chose the base.
pub fn resolve_slug(i: &Inputs) -> (String, String) {
    let user = read_declaration(i.user_file.as_deref());
    let system = read_declaration(i.system_file.as_deref());
    let candidates = [
        (i.flag.clone(), "--theme"),
        (user.active.clone(), "per-user theme.toml"),
        (i.env.clone(), ENV_VAR),
        (system.active.clone(), "system theme.toml"),
    ];
    let (base, source) = candidates
        .into_iter()
        .find_map(|(slug, src)| slug.filter(|s| known(s)).map(|s| (s, src.to_owned())))
        .unwrap_or_else(|| (table().default.clone(), "default".to_owned()));

    let t = table();
    // A pinned variant is already its own reading; no overlay applies.
    if is_variant(&base) {
        return (base, source);
    }
    if i.no_color {
        return (t.mono.clone(), format!("{source}, NO_COLOR"));
    }
    let cvd = user.cvd.or(system.cvd).unwrap_or(false);
    let mut slug = base;
    if cvd {
        if let Some(sib) = t.cvd.get(&slug).filter(|s| known(s)) {
            slug = sib.clone();
        }
    }
    if i.accessible {
        let hc = format!("{slug}-high-contrast");
        if known(&hc) {
            slug = hc;
        }
    }
    (slug, source)
}

fn parse_hex(h: &str) -> Option<Rgb> {
    let h = h
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.is_ascii())?;
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((c(0)?, c(2)?, c(4)?))
}

impl Active {
    pub fn resolve(i: &Inputs) -> Self {
        let (slug, source) = resolve_slug(i);
        let roles = table().themes.get(&slug).map(|t| Tokens {
            background: t.background.clone(),
            foreground: t.foreground.clone(),
            accent: t.accent.clone(),
            structure: t.structure.clone(),
            success: t.success.clone(),
            error: t.error.clone(),
            warning: t.warning.clone(),
            focus: t.focus.clone(),
        });
        Self {
            slug,
            source,
            roles,
            depth: Depth::detect(),
        }
    }

    #[cfg(test)]
    pub fn is_mono(&self) -> bool {
        self.roles.is_none()
    }

    /// The role's colour, or `None` under `steelbore-mono`.
    pub fn rgb(&self, role: Role) -> Option<Rgb> {
        let t = self.roles.as_ref()?;
        let hex = match role {
            Role::Background => &t.background,
            Role::Foreground => &t.foreground,
            Role::Accent => &t.accent,
            Role::Structure => &t.structure,
            Role::Success => &t.success,
            Role::Error => &t.error,
            Role::Warning => &t.warning,
            Role::Focus => &t.focus,
        };
        parse_hex(hex)
    }

    /// The theme's canvas, when the terminal can show it exactly: truecolor
    /// only, never mono. On a 256-colour or 4-bit terminal the nearest
    /// substitute changes the hue and voids the palette's measured contrast,
    /// so the terminal keeps its own background (Mohamed's choice, PR #393).
    pub fn canvas(&self) -> Option<Rgb> {
        if self.depth == Depth::True {
            self.rgb(Role::Background)
        } else {
            None
        }
    }

    /// SGR foreground sequence for a role at this terminal's colour depth.
    /// Mono maps the roles onto the terminal's own 4-bit slots (§11.1.1).
    pub fn sgr(&self, role: Role) -> String {
        match (self.rgb(role), self.depth) {
            (Some((r, g, b)), Depth::True) => format!("\x1b[38;2;{r};{g};{b}m"),
            (Some(rgb), Depth::Indexed) => format!("\x1b[38;5;{}m", nearest_256(rgb)),
            _ => format!("\x1b[{}m", basic_slot(role)),
        }
    }
}

/// The 4-bit slot a role takes under `steelbore-mono` and on a terminal with no
/// 256-colour support.
pub const fn basic_slot(role: Role) -> u8 {
    match role {
        Role::Background => 49,
        Role::Foreground => 39,
        Role::Accent => 97,
        Role::Structure => 34,
        Role::Success | Role::Focus => 32,
        Role::Error => 31,
        Role::Warning => 33,
    }
}

/// Nearest xterm-256 index (colour cube or grey ramp) by squared RGB distance.
pub fn nearest_256((r, g, b): Rgb) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let near = |c: u8| {
        STEPS
            .iter()
            .enumerate()
            .min_by_key(|(_, s)| (i32::from(**s) - i32::from(c)).abs())
            .map_or(0, |(i, _)| u8::try_from(i).unwrap_or(0))
    };
    let (ri, gi, bi) = (near(r), near(g), near(b));
    let cube = (
        STEPS[usize::from(ri)],
        STEPS[usize::from(gi)],
        STEPS[usize::from(bi)],
    );
    let cube_idx = 16 + 36 * ri + 6 * gi + bi;
    let avg = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
    let grey_i = ((avg.saturating_sub(8)) / 10).min(23) as u8;
    let grey_v = 8 + 10 * grey_i;
    let grey = (grey_v, grey_v, grey_v);
    let d = |a: Rgb| {
        let dr = i32::from(a.0) - i32::from(r);
        let dg = i32::from(a.1) - i32::from(g);
        let db = i32::from(a.2) - i32::from(b);
        dr * dr + dg * dg + db * db
    };
    if d(grey) < d(cube) {
        232 + grey_i
    } else {
        cube_idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> Inputs {
        Inputs::default()
    }

    #[test]
    fn the_table_parses_and_holds_the_default() {
        let t = table();
        assert_eq!(t.default, "steelbore");
        assert!(t.themes.contains_key("steelbore"));
        assert!(t.themes.contains_key("steelbore-high-contrast"));
        assert!(t.themes.len() > 60);
        for (slug, tok) in &t.themes {
            assert!(parse_hex(&tok.foreground).is_some(), "{slug}");
            assert!(parse_hex(&tok.accent).is_some(), "{slug}");
        }
    }

    #[test]
    fn modern_roles_are_the_contract_values() {
        let a = Active::resolve(&inputs());
        assert_eq!(a.slug, "steelbore");
        assert_eq!(a.rgb(Role::Accent), Some((0xFF, 0x5E, 0x00)));
        assert_eq!(a.rgb(Role::Error), Some((0xFF, 0x3B, 0x3B)));
    }

    #[test]
    fn flag_beats_environment_and_unknown_slugs_fall_through() {
        let i = Inputs {
            flag: Some("steelbore-blue".into()),
            env: Some("steelbore-green".into()),
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-blue");
        let i = Inputs {
            flag: Some("no-such-theme".into()),
            env: Some("steelbore-green".into()),
            ..inputs()
        };
        assert_eq!(
            resolve_slug(&i),
            ("steelbore-green".into(), "SPACECRAFT_THEME".into())
        );
        let i = Inputs {
            env: Some("typo".into()),
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore");
    }

    #[test]
    fn accessible_mode_picks_the_high_contrast_sibling_of_the_same_palette() {
        let i = Inputs {
            flag: Some("steelbore-blue".into()),
            accessible: true,
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-blue-high-contrast");
    }

    #[test]
    fn no_color_resolves_to_mono_and_a_pinned_variant_is_left_alone() {
        let i = Inputs {
            no_color: true,
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-mono");
        let i = Inputs {
            flag: Some("steelbore-high-contrast".into()),
            no_color: true,
            accessible: true,
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-high-contrast");
        assert!(Active::resolve(&Inputs {
            no_color: true,
            ..inputs()
        })
        .is_mono());
    }

    #[test]
    fn cvd_declaration_selects_the_sibling_then_accessible_lifts_it() {
        let dir = std::env::temp_dir().join(format!("brightness-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let f = dir.join("theme.toml");
        std::fs::write(&f, "active = \"steelbore\"\ncvd = true\n").expect("write");
        let i = Inputs {
            user_file: Some(f.clone()),
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-cvd");
        let i = Inputs {
            user_file: Some(f),
            accessible: true,
            ..inputs()
        };
        assert_eq!(resolve_slug(&i).0, "steelbore-cvd-high-contrast");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_canvas_is_painted_on_truecolor_only() {
        let mut a = Active::resolve(&inputs());
        a.depth = Depth::True;
        assert_eq!(a.canvas(), Some((0x00, 0x00, 0x27)));
        a.depth = Depth::Indexed;
        assert_eq!(a.canvas(), None);
        let mut m = Active::resolve(&Inputs {
            no_color: true,
            ..inputs()
        });
        m.depth = Depth::True;
        assert_eq!(m.canvas(), None);
    }

    #[test]
    fn nearest_256_hits_the_cube_and_grey_ramp() {
        assert_eq!(nearest_256((0xFF, 0x5F, 0x00)), 202);
        assert_eq!(nearest_256((0x80, 0x80, 0x80)), 244);
    }

    #[test]
    fn sgr_follows_depth() {
        let mut a = Active::resolve(&inputs());
        a.depth = Depth::True;
        assert_eq!(a.sgr(Role::Accent), "\x1b[38;2;255;94;0m");
        a.depth = Depth::Basic;
        assert_eq!(a.sgr(Role::Error), "\x1b[31m");
    }
}
