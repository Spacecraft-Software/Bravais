# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — LightningView, a slim image viewer and browser written in
# Rust; video playback goes through FFmpeg 6 (C).
#
# Vendored pin: `nix run .#update-vendored -- lightningview` rewrites `version`
# and `hash`.
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  copyDesktopItems,
  makeDesktopItem,
  alsa-lib,
  ffmpeg_6,
  libglvnd,
  libx11,
  libxcursor,
  libxi,
  libxkbcommon,
  libxrandr,
  vulkan-loader,
  wayland,
}:
stdenv.mkDerivation (finalAttrs: {
  pname = "lightningview";
  version = "3.1.1";

  src = fetchurl {
    url = "https://github.com/dividebysandwich/LightningView/releases/download/v${finalAttrs.version}/lightningview_${finalAttrs.version}-1_amd64.deb";
    hash = "sha256-ynWnCWBLwnzHvEQUZ/GGPGqWquv5tupTNdkXpjUYTWw=";
  };

  nativeBuildInputs = [
    dpkg
    autoPatchelfHook
    copyDesktopItems
  ];
  buildInputs = [
    stdenv.cc.cc.lib
    alsa-lib
    ffmpeg_6
  ];
  # Loaded at run time with dlopen, so no NEEDED entry names them.
  runtimeDependencies = [
    libglvnd
    libx11
    libxcursor
    libxi
    libxkbcommon
    libxrandr
    vulkan-loader
    wayland
  ];

  # Listed as loadable in the binary but optional: the Steam SDK is not used
  # outside Steam, and OpenGL ES 1 is a fallback no current driver needs.
  autoPatchelfIgnoreMissingDeps = [
    "libGLES_CM.so.1"
    "libsteam_api.so"
  ];

  # The .deb ships no launcher entry.
  desktopItems = [
    (makeDesktopItem {
      name = "lightningview";
      desktopName = "LightningView";
      comment = "Fast image viewer and browser";
      exec = "lightningview /windowed %f";
      icon = "image-x-generic";
      categories = [
        "Graphics"
        "Viewer"
      ];
      mimeTypes = [
        "image/bmp"
        "image/gif"
        "image/jpeg"
        "image/png"
        "image/tiff"
        "image/webp"
      ];
    })
  ];

  installPhase = ''
    runHook preInstall
    install -Dm755 usr/bin/lightningview $out/bin/lightningview
    install -Dm644 usr/share/doc/lightningview/copyright $out/share/licenses/lightningview/copyright
    runHook postInstall
  '';

  meta = {
    description = "Slim image viewer and browser";
    homepage = "https://github.com/dividebysandwich/LightningView";
    license = lib.licenses.gpl2Only;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "lightningview";
  };
})
