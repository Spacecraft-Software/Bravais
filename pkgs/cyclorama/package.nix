# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Cyclorama (`cyc`), the wallpaper setter for every desktop
{
  lib,
  rustPlatform,
  # The palette contract (steelborePalette.tomlFile, the construct input's
  # steelbore.toml). Cyclorama embeds it and resolves the system theme from it at
  # run time, so its colours are read, never retyped (Standard §11.4).
  steelboreToml ? null,
}:

let
  # Packages get no specialArgs, so read these files directly — the same ones
  # flake.nix threads to modules.
  identity = import ../../lib/identity.nix;
  wallpaper = import ../../lib/wallpaper.nix;
in
assert lib.assertMsg (
  steelboreToml != null
) "cyclorama needs steelboreToml: pass steelborePalette.tomlFile to pkgs/default.nix";
rustPlatform.buildRustPackage {
  pname = "cyclorama";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # build.rs re-exports these for `env!`; its fallbacks serve a `cargo build`
  # outside Nix only. The library directory comes from lib/wallpaper.nix so
  # the tool and the login lines can never disagree on where images live.
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
    CYCLORAMA_LIBRARY = wallpaper.dir;
    CYCLORAMA_PALETTE_TOML = "${steelboreToml}";
  };

  # No nativeBuildInputs and no buildInputs: every dependency is pure Rust
  # (x11rb speaks the X protocol itself, without libX11 or libxcb).

  # `wallpaper` is the name a user guesses first.
  postInstall = ''
    ln -s cyc $out/bin/cyclorama
    ln -s cyc $out/bin/wallpaper
  '';

  # The tools Cyclorama drives -- awww/swww, gsettings and
  # plasma-apply-wallpaperimage -- are deliberately NOT wrapped onto PATH:
  # each belongs to a desktop that may not be enabled, and pinning them here
  # would pull every desktop's tooling into the closure. They are resolved at
  # run time, and a missing one is reported as a skipped desktop.
  meta = {
    description = "Cyclorama: set the wallpaper on every ${identity.name} desktop";
    license = lib.licenses.gpl3Plus;
    mainProgram = "cyc";
    platforms = lib.platforms.linux;
  };
}
