# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-browser (the F12 browser key and its live picker) package
{
  lib,
  rustPlatform,
  libnotify,
  rofi,
  xdg-utils,
}:

let
  # Packages get no specialArgs, so read the identity file directly — the same
  # file flake.nix threads to modules as `steelboreIdentity`.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-browser";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # Run the tests in the dev profile, where overflow checks and debug
  # assertions are on (Standard §3.2.2): buildRustPackage defaults to the
  # release profile for checkPhase, which turns both off and makes the
  # overflow canary test fail, as it is meant to. The installed binary is
  # still the release build.
  checkType = "debug";

  # The project URL --version, --help and the JSON envelope print (build.rs
  # re-exports it for `env!`), and the three programs it runs as store paths,
  # so the key works in every session whatever its PATH holds: rofi is not
  # installed under GNOME, Plasma or COSMIC, which still get the picker.
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
    STEELBORE_NOTIFY_SEND = "${libnotify}/bin/notify-send";
    STEELBORE_ROFI = lib.getExe rofi;
    STEELBORE_XDG_MIME = "${xdg-utils}/bin/xdg-mime";
  };

  meta = {
    description = "Open the saved browser on a key, and pick which installed browser that is, live and in every desktop session";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-browser";
    platforms = lib.platforms.linux;
  };
}
