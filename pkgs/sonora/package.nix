# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Sonora, a music streaming client that also plays local files
# (official AppImage)
#
# nixpkgs has `sonora` on `master` only (NixOS/nixpkgs#603458), in neither
# channel yet, so the upstream AppImage is wrapped with appimageTools, as
# BrowserOS is. Revisit once nixos-unstable ships it.
#
# Vendored pin: `nix run .#update-vendored -- sonora` rewrites `version` and
# `hash`. Never bump it by hand.
{
  lib,
  appimageTools,
  fetchurl,
}:

let
  pname = "sonora";
  version = "0.55.1";

  src = fetchurl {
    url = "https://github.com/sonorahq/sonora/releases/download/v${version}/sonora-v${version}-x86_64.AppImage";
    hash = "sha256-oEe4G+ATzIPZqAd0cVTJTiIlauz01O1wyy4dCTDvE/s=";
  };

  contents = appimageTools.extract { inherit pname version src; };
in
appimageTools.wrapType2 {
  inherit pname version src;

  # Loaded at run time, so not in the binary's NEEDED list: the GPU and
  # Wayland client libraries, and WebKitGTK (with its TLS and media plugins)
  # for the services' sign-in pages.
  extraPkgs = p: [
    p.vulkan-loader
    p.wayland
    p.webkitgtk_4_1
    p.glib-networking
    p.gst_all_1.gst-plugins-base
    p.gst_all_1.gst-plugins-good
  ];

  extraInstallCommands = ''
    install -Dm644 ${contents}/sonora.desktop $out/share/applications/sonora.desktop
    mkdir -p $out/share
    cp -r --no-preserve=mode ${contents}/usr/share/icons $out/share/icons
  '';

  meta = {
    description = "Music streaming client that also plays local files";
    homepage = "https://sonorahq.org";
    changelog = "https://github.com/sonorahq/sonora/releases/tag/v${version}";
    license = lib.licenses.gpl3Plus;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "sonora";
    platforms = [ "x86_64-linux" ];
  };
}
