// SPDX-License-Identifier: GPL-3.0-or-later
//
// steelbore-cosmic-theme — build COSMIC's dark and light themes from their
// Builder configuration, as COSMIC Settings does when a theme is applied.
//
// Why this exists: COSMIC keeps a theme in two layers. The Builder
// (`com.system76.CosmicTheme.{Dark,Light}.Builder`) holds the few chosen
// colors; the theme itself (`com.system76.CosmicTheme.{Dark,Light}`) holds
// every derived shade that applications actually read. Only COSMIC Settings
// turns the first into the second (cosmic-settings-daemon does so solely for
// the greeter), so a Builder written by Home Manager changed nothing on
// screen. This tool does that one step, and running COSMIC applications pick
// the new theme up live through cosmic-config's file watch.
//
// Design note (Standard §3.2): two small serial config writes; no concurrency.
// `mimalloc` (M-MIMALLOC-APPS) is omitted: the process runs for milliseconds
// and has no allocation hot path.
//
// Rust guideline compliant 2026-05-18

use anyhow::{Context as _, Result, anyhow};
use cosmic_config::CosmicConfigEntry as _;
use cosmic_theme::{Theme, ThemeBuilder};

fn main() -> Result<()> {
    build(Polarity::Dark)?;
    build(Polarity::Light)?;
    Ok(())
}

/// Which of COSMIC's two themes to build.
#[derive(Clone, Copy, Debug)]
enum Polarity {
    Dark,
    Light,
}

/// Read one Builder, derive the full theme from it and write that theme.
///
/// A Builder field that fails to parse keeps COSMIC's default for that field,
/// as COSMIC Settings itself does; the failures are reported on stderr.
fn build(polarity: Polarity) -> Result<()> {
    let (builder_config, theme_config) = match polarity {
        Polarity::Dark => (ThemeBuilder::dark_config(), Theme::dark_config()),
        Polarity::Light => (ThemeBuilder::light_config(), Theme::light_config()),
    };
    let builder_config = builder_config
        .map_err(|err| anyhow!("{err}"))
        .with_context(|| format!("opening the {polarity:?} theme builder"))?;
    let theme_config = theme_config
        .map_err(|err| anyhow!("{err}"))
        .with_context(|| format!("opening the {polarity:?} theme"))?;

    let builder = ThemeBuilder::get_entry(&builder_config).unwrap_or_else(|(errors, builder)| {
        for error in errors {
            eprintln!("steelbore-cosmic-theme: {polarity:?} builder: {error}");
        }
        builder
    });

    builder
        .build()
        .write_entry(&theme_config)
        .map_err(|err| anyhow!("{err}"))
        .with_context(|| format!("writing the {polarity:?} theme"))
}
