# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Lap, an offline-first photo manager for large local
# libraries. A Tauri app: Rust behind a Vue interface in WebKitGTK. It carries
# its own FFmpeg (C) binaries and ONNX models under lib/Lap.
#
# Vendored pin: `nix run .#update-vendored -- lap` rewrites `version` and `hash`.
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  wrapGAppsHook3,
  glib-networking,
  gst_all_1,
  gtk3,
  libsoup_3,
  webkitgtk_4_1,
}:
stdenv.mkDerivation (finalAttrs: {
  pname = "lap";
  version = "0.4.2";

  src = fetchurl {
    url = "https://github.com/julyx10/lap/releases/download/v${finalAttrs.version}/Lap_${finalAttrs.version}_amd64.deb";
    hash = "sha256-5YKrTqbMne6hdLp9+ZiOpSSYDj3sjG6ajj+8DI+86FA=";
  };

  nativeBuildInputs = [
    dpkg
    autoPatchelfHook
    wrapGAppsHook3
  ];
  buildInputs = [
    stdenv.cc.cc.lib
    glib-networking
    gtk3
    libsoup_3
    webkitgtk_4_1
    # WebKitGTK plays video through GStreamer.
    gst_all_1.gstreamer
    gst_all_1.gst-plugins-base
    gst_all_1.gst-plugins-good
  ];

  # Stripping can corrupt large prebuilt binaries with no build-time signal
  # (CONSTRAINTS.md #40, #54).
  dontStrip = true;

  installPhase = ''
    runHook preInstall
    mkdir -p $out
    cp -r usr/bin usr/lib usr/share $out/
    runHook postInstall
  '';

  meta = {
    description = "Offline-first photo manager for large local libraries";
    homepage = "https://github.com/julyx10/lap";
    license = lib.licenses.gpl3Plus;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "Lap";
  };
})
