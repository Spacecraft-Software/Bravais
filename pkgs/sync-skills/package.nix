# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — sync-skills: rewrites `.github/skills/` (the copy of the
# Construct skills the Copilot agents read) from the `construct` revision
# pinned in flake.lock. Run from the checkout it edits:
# `nix run .#sync-skills -- [--check]`.
{
  lib,
  rustPlatform,
}:

let
  # Packages get no specialArgs, so read the identity file directly.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "sync-skills";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  # crates.io dependencies only, so no outputHashes.
  cargoLock.lockFile = ./Cargo.lock;

  # --version names the OS (src/main.rs).
  env = {
    STEELBORE_OS_URL = identity.urls.home;
  };

  # `nix` and `git` are the user's own (CI's, in the Skills Drift job):
  # nothing is wrapped onto PATH, as with update-vendored and preflight.

  meta = {
    description = "Re-vendor the Construct skills under .github/skills/ in ${identity.name}";
    license = lib.licenses.gpl3Plus;
    mainProgram = "sync-skills";
    platforms = lib.platforms.linux;
  };
}
