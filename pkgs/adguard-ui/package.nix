# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — AdGuard UI, a GTK 4 / libadwaita front end for AdGuard
# CLI (pkgs/adguard-cli), built from source from the non-flake `adguard-ui`
# input (flake.nix), pinned to a release tag. `cargoLock.lockFile` reads the
# upstream lock, so a new release needs no hash here.
#
# It drives everything through `adguard-cli`, found by `$ADGUARD_CLI` first,
# so the wrapper points that at this build's CLI. Its own *Update and
# restart* installs only a copy under /usr/bin or $HOME; one in the store is
# "anything else" to it and is left alone.
{
  lib,
  rustPlatform,
  adguardUiSrc ? null,
  adguard-cli,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  libadwaita,
  sqlite,
}:

let
  src =
    if adguardUiSrc == null then
      throw "adguard-ui needs the `adguard-ui` flake input (adguardUiSrc)"
    else
      adguardUiSrc;
  workspace = builtins.fromTOML (builtins.readFile "${src}/Cargo.toml");
  appId = "io.github.dominik-najberg.AdGuardUI";
in
rustPlatform.buildRustPackage {
  pname = "adguard-ui";
  inherit (workspace.workspace.package) version;
  inherit src;

  cargoLock.lockFile = "${src}/Cargo.lock";

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
  ];

  # sqlite: NixOS 26.11's cargoSetupHook sets LIBSQLITE3_SYS_USE_PKG_CONFIG,
  # so libsqlite3-sys links the nixpkgs library, not its bundled copy.
  buildInputs = [
    gtk4
    libadwaita
    sqlite
  ];

  # Its suite runs the real `adguard-cli` and reads the user's AdGuard state.
  doCheck = false;

  postInstall = ''
    install -Dm644 -t $out/share/applications data/${appId}.desktop
    install -Dm644 -t $out/share/metainfo data/${appId}.metainfo.xml
    cp -r data/icons $out/share/icons
  '';

  preFixup = ''
    gappsWrapperArgs+=(--set-default ADGUARD_CLI ${lib.getExe adguard-cli})
  '';

  meta = {
    description = "GTK 4 / libadwaita desktop front end for AdGuard CLI";
    homepage = "https://github.com/dominik-najberg/AdGuard-UI-Linux";
    license = lib.licenses.gpl3Plus;
    mainProgram = "adguard-ui";
    platforms = lib.platforms.linux;
  };
}
