# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-brightness (screen brightness: CLI, TUI, bar popup) package
{
  lib,
  rustPlatform,
  eww,
}:

let
  # Packages get no specialArgs, so read the identity file directly.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-brightness";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # The OS name and URL (build.rs re-exports them), and the bar's own eww as a
  # store path for `popup`, and the theme table.
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
    STEELBORE_EWW = "${eww}/bin/eww";
    # The palette table, stored once with preflight (Standard §11.4).
    STEELBORE_THEMES = "${../preflight/data/themes.json}";
  };

  # The overflow canary (Standard §3.2.2) needs overflow checks on.
  checkType = "debug";

  meta = {
    description = "Read and set the laptop screen brightness from the command line, a terminal slider or the bar's popup";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-brightness";
    platforms = lib.platforms.linux;
  };
}
