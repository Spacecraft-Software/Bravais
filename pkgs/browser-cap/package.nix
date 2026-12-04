# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — browser-cap, lifts or restores the browsers' memory cap
# (modules/core/memory.nix, app-browsers.slice).
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "browser-cap";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # Pure Rust, nothing to link. `systemctl` is not wrapped onto PATH: it must
  # be the running systemd's own (the one on /run/current-system), since it
  # talks to the user manager over D-Bus and a pinned copy could be a version
  # the manager no longer speaks to after an upgrade.
  meta = {
    description = "Lift or restore the memory cap on web browsers";
    longDescription = ''
      Steelbore OS runs the Flatpak browsers in app-browsers.slice, capped at
      a share of RAM and swap so a runaway tab cannot starve the rest of the
      session. `browser-cap off` lifts the cap until the next login,
      `browser-cap on` restores it, and `browser-cap status` reports the
      limits in force and what the browsers use.
    '';
    license = lib.licenses.gpl3Plus;
    mainProgram = "browser-cap";
    platforms = lib.platforms.linux;
  };
}
