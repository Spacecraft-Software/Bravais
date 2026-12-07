# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — builds COSMIC's dark and light themes from their Builder.
#
# modules/desktops/cosmic.nix writes the palette into COSMIC's theme Builder
# (`com.system76.CosmicTheme.{Dark,Light}.Builder`), but applications read the
# derived theme (`com.system76.CosmicTheme.{Dark,Light}`), which only COSMIC
# Settings builds. This tool (src/main.rs) does that step; the module runs it
# on every Home Manager activation, so `theme set` recolours COSMIC too.
#
# It uses cosmic-theme and cosmic-config from libcosmic, pinned by Cargo.lock
# to the revision pkgs/steelbore-cosmic-banner builds against (the lock was
# copied from it). Bump the two together, with nixpkgs' COSMIC, then refresh
# `cargoHash`.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "steelbore-cosmic-theme";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
    ];
  };

  cargoHash = "sha256-xvP42IfQaBZil0b7xREorgabFpX0D2d5Qx9Wlxq+1Yc=";

  meta = {
    description = "Builds COSMIC's dark and light themes from their Builder configuration";
    license = lib.licenses.gpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "steelbore-cosmic-theme";
  };
}
