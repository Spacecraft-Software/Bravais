# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-menu (one menu entry per application) package
{
  lib,
  rustPlatform,
  desktop-file-utils,
  libnotify,
  texinfo,
}:

let
  # Packages get no specialArgs, so read the identity file directly — the same
  # file flake.nix threads to modules as `steelboreIdentity`.
  identity = import ../../lib/identity.nix;
in
rustPlatform.buildRustPackage {
  pname = "steelbore-menu";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  # One copy of the palette and of the §11.6 theme resolution: both are links
  # into preflight, which leave the source tree here.
  postPatch = ''
    cp --remove-destination ${../preflight/src/theme.rs} src/theme.rs
    cp --remove-destination ${../preflight/data/themes.json} data/themes.json
  '';

  cargoLock.lockFile = ./Cargo.lock;

  # The dev profile keeps overflow checks and debug assertions on for the
  # tests (Standard §3.2.2), as in steelbore-browser. The installed binary is
  # still the release build.
  checkType = "debug";

  # The manual (Standard §8).
  nativeBuildInputs = [ texinfo ];
  postBuild = ''
    makeinfo --output=steelbore-menu.info doc/steelbore-menu.texi
    makeinfo --html --no-split --output=steelbore-menu.html doc/steelbore-menu.texi
  '';
  postInstall = ''
    install -Dm644 -t $out/share/info steelbore-menu.info
    install -Dm644 -t $out/share/doc/steelbore-menu steelbore-menu.html
  '';

  # The project URL --version, --help, describe and the JSON envelope print
  # (build.rs re-exports it for `env!`), and the two helpers as store paths,
  # so the login service finds them whatever its PATH holds.
  env = {
    STEELBORE_OS_NAME = identity.name;
    STEELBORE_OS_URL = identity.urls.home;
    STEELBORE_NOTIFY_SEND = "${libnotify}/bin/notify-send";
    STEELBORE_UPDATE_DESKTOP_DATABASE = "${desktop-file-utils}/bin/update-desktop-database";
  };

  meta = {
    description = "Find duplicate application-menu entries and keep one of each, in every desktop session, reversibly";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-menu";
    platforms = lib.platforms.linux;
  };
}
