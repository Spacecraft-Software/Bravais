# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-idle-saver package
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "steelbore-idle-saver";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # No buildInputs: wayland-client defaults to wayland-backend's pure-Rust
  # implementation and zbus speaks D-Bus itself, so neither libwayland,
  # libdbus nor pkg-config is needed at build or run time.

  meta = {
    description = "Show the Steelbore screensaver after the user goes idle, under GNOME, Plasma and COSMIC";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-idle-saver";
    platforms = lib.platforms.linux;
  };
}
