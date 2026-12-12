// SPDX-License-Identifier: GPL-3.0-or-later
//
// Re-export build-time facts into the compile as `env!`-readable variables,
// and embed the palette contract.
//
// Nix supplies (pkgs/cyclorama/package.nix):
// - STEELBORE_OS_NAME / STEELBORE_OS_URL from lib/identity.nix;
// - CYCLORAMA_LIBRARY, the image directory under $HOME, from lib/wallpaper.nix;
// - CYCLORAMA_PALETTE_TOML, the `construct` input's steelbore.toml (Standard
//   §11.4: palette values are read from that file, never retyped).
//
// The fallbacks serve a plain `cargo build` outside Nix only. The palette has
// none: a Cyclorama that cannot read the contract would have to invent colours,
// so the build stops instead and says which variable to set.

// Rust guideline compliant 2026-05-18

use std::path::PathBuf;

/// `(variable, fallback for a build outside Nix)`.
const FACTS: [(&str, &str); 4] = [
    ("STEELBORE_OS_NAME", "Steelbore OS"),
    (
        "STEELBORE_OS_URL",
        "https://Bravais.SpacecraftSoftware.org/",
    ),
    ("CYCLORAMA_LIBRARY", "Pictures/Wallpapers/Steelbore"),
    ("CYCLORAMA_CHECKOUT", "/spacecraft-software/bravais"),
];

fn main() {
    for (var, fallback) in FACTS {
        println!("cargo:rerun-if-env-changed={var}");
        let value = std::env::var(var).unwrap_or_else(|_| fallback.to_owned());
        println!("cargo:rustc-env={var}={value}");
    }

    println!("cargo:rerun-if-env-changed=CYCLORAMA_PALETTE_TOML");
    let Some(src) = std::env::var_os("CYCLORAMA_PALETTE_TOML").map(PathBuf::from) else {
        eprintln!(
            "error: CYCLORAMA_PALETTE_TOML is not set. Build through Nix (nix build .#cyclorama), or point it\n\
             at the construct input's steelbore-color-palette/assets/steelbore.toml for cargo"
        );
        std::process::exit(1);
    };
    println!("cargo:rerun-if-changed={}", src.display());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("steelbore.toml");
    // Read and write rather than `fs::copy`, which would carry over the
    // store file's read-only mode and make the next build's copy fail.
    let _ = std::fs::remove_file(&out);
    if let Err(e) = std::fs::read(&src).and_then(|bytes| std::fs::write(&out, bytes)) {
        eprintln!(
            "error: cannot copy {} to {}: {e}",
            src.display(),
            out.display()
        );
        std::process::exit(1);
    }
}
