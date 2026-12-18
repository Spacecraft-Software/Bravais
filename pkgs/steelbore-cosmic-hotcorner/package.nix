# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-cosmic-hotcorner package
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "steelbore-cosmic-hotcorner";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # No buildInputs: wayland-client defaults to wayland-backend's pure-Rust
  # implementation, so neither libwayland nor pkg-config is needed.

  meta = {
    description = "Top-left hot corner for COSMIC that toggles the workspace overview";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-cosmic-hotcorner";
    platforms = lib.platforms.linux;
  };
}
