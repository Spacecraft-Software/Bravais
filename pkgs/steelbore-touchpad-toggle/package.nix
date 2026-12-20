# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-touchpad-toggle (touchpad on/off for every session) package
{
  lib,
  rustPlatform,
  libnotify,
}:

let
  # Packages get no specialArgs, so read the identity file directly — the same
  # file flake.nix threads to modules as `steelboreIdentity`.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-touchpad-toggle";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # The project URL --version, --help, describe and the JSON envelope print
  # (build.rs re-exports it for `env!`), and the notification sender as a store
  # path, so a key bound in any session finds it whatever its PATH holds.
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
    STEELBORE_NOTIFY_SEND = "${libnotify}/bin/notify-send";
  };

  # No libraries: sysfs reads and one write.
  meta = {
    description = "Turn the laptop touchpad off and on in every desktop session, through the kernel's input inhibited flag";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-touchpad-toggle";
    platforms = lib.platforms.linux;
  };
}
