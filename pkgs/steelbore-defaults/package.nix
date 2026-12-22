# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-defaults (which application opens what) package
{
  lib,
  rustPlatform,
  texinfo,
}:

let
  # Packages get no specialArgs, so read the identity file directly — the same
  # file flake.nix threads to modules as `steelboreIdentity`.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-defaults";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  # One copy of the palette, of the §11.6 theme resolution and of the output
  # layer: all are links into preflight and steelbore-menu, which leave the
  # source tree here.
  postPatch = ''
    cp --remove-destination ${../preflight/src/theme.rs} src/theme.rs
    cp --remove-destination ${../preflight/data/themes.json} data/themes.json
    cp --remove-destination ${../steelbore-menu/src/explore.rs} src/explore.rs
    cp --remove-destination ${../steelbore-menu/src/output.rs} src/output.rs
    cp --remove-destination ${../steelbore-menu/src/shaped.rs} src/shaped.rs
    cp --remove-destination ${../steelbore-menu/src/table.rs} src/table.rs
  '';

  cargoLock.lockFile = ./Cargo.lock;

  # The dev profile keeps overflow checks and debug assertions on for the
  # tests (Standard §3.2.2), as in steelbore-browser. The installed binary is
  # still the release build.
  checkType = "debug";

  # The manual (Standard §8).
  nativeBuildInputs = [ texinfo ];
  postBuild = ''
    makeinfo --output=steelbore-defaults.info doc/steelbore-defaults.texi
    makeinfo --html --no-split --output=steelbore-defaults.html doc/steelbore-defaults.texi
  '';
  postInstall = ''
    install -Dm644 -t $out/share/info steelbore-defaults.info
    install -Dm644 -t $out/share/doc/steelbore-defaults steelbore-defaults.html
  '';

  # The project URL --version, --help, describe and the JSON envelope print
  # (build.rs re-exports it for `env!`).
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
  };

  meta = {
    description = "Show which application opens each file and link type, and choose it live in every desktop session";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-defaults";
    platforms = lib.platforms.linux;
  };
}
