# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — herdr-app, Herdr's desktop app for terminals and coding
# agents. It carries no runtime of its own: herdr-core (pkgs/herdr-core) runs
# the terminals, and is installed beside it.
#
# Vendored pin: `nix run .#update-vendored -- herdr-app` rewrites `version` and
# `hash` from upstream's release manifest. The app's own updater is turned off.
{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
  makeWrapper,
  copyDesktopItems,
  makeDesktopItem,
  libglvnd,
  libxcb,
  libxkbcommon,
  vulkan-loader,
  wayland,
}:
stdenv.mkDerivation (finalAttrs: {
  pname = "herdr-app";
  version = "0.1.21";

  src = fetchurl {
    url = "https://releases.herdr.dev/app/${finalAttrs.version}/herdr-app-linux-x86_64.tar.gz";
    hash = "sha256-vNUFWyMJJozdnn+ktt36Pjq8XG/7Ez3L5hzqRKSlHTU=";
  };

  nativeBuildInputs = [
    autoPatchelfHook
    makeWrapper
    copyDesktopItems
  ];
  buildInputs = [
    stdenv.cc.cc.lib
    libxcb
    libxkbcommon
  ];
  # Loaded at run time with dlopen, so no NEEDED entry names them.
  runtimeDependencies = [
    libglvnd
    vulkan-loader
    wayland
  ];

  desktopItems = [
    (makeDesktopItem {
      name = "herdr-app";
      desktopName = "Herdr";
      comment = "Terminals and coding agents that keep running";
      exec = "herdr-app";
      icon = "herdr-app";
      categories = [ "Development" ];
      startupWMClass = "herdr-app";
    })
  ];

  installPhase = ''
    runHook preInstall
    install -Dm755 herdr-app $out/bin/herdr-app
    install -Dm644 herdr-app.svg $out/share/icons/hicolor/scalable/apps/herdr-app.svg
    install -Dm644 -t $out/share/licenses/herdr-app LICENSE THIRD-PARTY-NOTICES
    runHook postInstall
  '';

  postFixup = ''
    wrapProgram $out/bin/herdr-app --set-default HERDR_APP_NO_UPDATE 1
  '';

  meta = {
    description = "Desktop app for terminals and coding agents";
    homepage = "https://github.com/herdrdev/herdr-app";
    license = lib.licenses.asl20;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "herdr-app";
  };
})
