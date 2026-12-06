# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — rqbit desktop, the Tauri front end of the rqbit
# BitTorrent client, built from source. nixpkgs ships only the `rqbit` CLI
# (modules/packages/networking.nix installs it as well).
#
# The source is the non-flake `rqbit` input, pinned to a release tag in
# flake.nix, and both lockfiles are read from it — `cargoLock.lockFile` and
# `importNpmLock` — so a new release needs no hash here: edit the tag, run
# `nix flake update rqbit`, rebuild.
{
  lib,
  rustPlatform,
  rqbitSrc ? null,
  cargo-tauri,
  desktop-file-utils,
  importNpmLock,
  nodejs,
  pkg-config,
  wrapGAppsHook3,
  aws-lc,
  openssl,
  glib-networking,
  webkitgtk_4_1,
}:

let
  src =
    if rqbitSrc == null then
      throw "rqbit-desktop needs the `rqbit` flake input (rqbitSrc)"
    else
      rqbitSrc;
  workspace = builtins.fromTOML (builtins.readFile "${src}/Cargo.toml");
in
rustPlatform.buildRustPackage {
  pname = "rqbit-desktop";
  inherit (workspace.workspace.package) version;
  inherit src;

  cargoLock.lockFile = "${src}/Cargo.lock";

  # One npm workspace holds both front ends: desktop/ imports the web UI
  # (crates/librqbit/webui) as the `rqbit-webui` package.
  npmDeps = importNpmLock { npmRoot = src; };

  nativeBuildInputs = [
    cargo-tauri.hook
    desktop-file-utils
    importNpmLock.npmConfigHook
    nodejs
    pkg-config
    wrapGAppsHook3
  ];

  # aws-lc: NixOS 26.11's cargoSetupHook sets AWS_LC_SYS_USE_SYSTEM, so
  # aws-lc-sys links the nixpkgs library rather than building its own.
  buildInputs = [
    aws-lc
    openssl
    glib-networking
    webkitgtk_4_1
  ];

  buildAndTestSubdir = "desktop/src-tauri";
  # The install hook unpacks the .deb bundle into $out: the binary, the
  # .desktop entry and the icons. The other bundles would only cost time.
  tauriBundleType = "deb";

  # librqbit's build script runs `npm install && npm run build` for the web
  # UI it embeds — no network in the sandbox. Build it here instead, before
  # Tauri's own `beforeBuildCommand` builds desktop/ (which imports it).
  postPatch = ''
    rm crates/librqbit/build.rs
  '';

  preBuild = ''
    npm run build --workspace crates/librqbit/webui
  '';

  # The webui tests need a network.
  doCheck = false;

  # Upstream's entry leaves Categories empty, which files the app under
  # "Other" in every menu, and names it after the binary.
  postInstall = ''
    desktop-file-edit \
      --set-name=rqbit \
      --set-generic-name="BitTorrent Client" \
      --set-key=Categories --set-value="Network;FileTransfer;P2P;" \
      $out/share/applications/rqbit-desktop.desktop
  '';

  meta = {
    description = "BitTorrent client in Rust — desktop app";
    homepage = "https://github.com/ikatson/rqbit";
    license = lib.licenses.asl20;
    mainProgram = "rqbit-desktop";
    platforms = lib.platforms.linux;
  };
}
