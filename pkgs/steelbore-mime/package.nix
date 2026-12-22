# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-mime (audit and reassign the default app of every file and link type) package
{
  lib,
  rustPlatform,
}:

let
  # Packages get no specialArgs, so read the identity file directly — the same
  # file flake.nix threads to modules as `steelboreIdentity`.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-mime";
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
  # re-exports it for `env!`).
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
  };

  meta = {
    description = "Audit which application opens each file and link type, and reassign one live, in every desktop session";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-mime";
    platforms = lib.platforms.linux;
  };
}
