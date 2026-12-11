# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — update-vendored: bumps the version+hash-pinned upstream
# packages that `nix flake update` cannot move (AGENTS.md "Vendored upstream
# binaries"). Run from the checkout it edits: `nix run .#update-vendored -- …`.
{
  lib,
  rustPlatform,
}:

let
  # Packages get no specialArgs, so read the identity file directly.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "update-vendored";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  # crates.io dependencies only, so no outputHashes; one download per crate.
  cargoLock.lockFile = ./Cargo.lock;

  # The User-Agent names the OS (src/io.rs).
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
  };

  # nix, git and the network tools are the user's own: nothing is wrapped
  # onto PATH, for the same reason preflight wraps nothing (its package.nix).

  meta = {
    description = "Bump the vendored upstream packages of ${identity.name}";
    license = lib.licenses.gpl3Plus;
    mainProgram = "update-vendored";
    platforms = lib.platforms.linux;
  };
}
