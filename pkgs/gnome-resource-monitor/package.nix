# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — the Resource Monitor GNOME extension (the cpu and ram
# figures on GNOME's bar, users/mj/gnome.nix), from its GitHub release.
#
# nixpkgs packages it from extensions.gnome.org, whose newest build declares
# GNOME 45–50, so GNOME 51 (NixOS 26.11 and unstable) refuses it. Release
# 30 declares 51 but has not reached extensions.gnome.org, so the non-flake
# `resource-monitor` input (flake.nix) is upstream's finished release zip,
# translations included. The zip carries no compiled schema (GNOME 45+
# compiles on install), so it is compiled here. Its metadata has no
# version; pkgs/default.nix reads the release number from the input URL.
{
  lib,
  stdenvNoCC,
  glib,
  resourceMonitorSrc ? null,
  version,
}:

let
  src =
    if resourceMonitorSrc == null then
      throw "gnome-resource-monitor needs the `resource-monitor` flake input (resourceMonitorSrc)"
    else
      resourceMonitorSrc;
  metadata = builtins.fromJSON (builtins.readFile "${src}/metadata.json");
  uuid = metadata.uuid;
in
stdenvNoCC.mkDerivation {
  pname = "gnome-shell-extension-resource-monitor";
  inherit version src;

  nativeBuildInputs = [ glib ];

  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    dest=$out/share/gnome-shell/extensions/${uuid}
    mkdir -p $dest
    cp -r ./* $dest/
    glib-compile-schemas $dest/schemas
    runHook postInstall
  '';

  passthru = {
    extensionUuid = uuid;
    extensionPortalSlug = "resource-monitor";
    shellVersions = metadata."shell-version";
  };

  meta = {
    description = "GNOME Shell extension showing cpu, ram, disk and network use in the top bar";
    homepage = "https://github.com/Ory0n/Resource_Monitor";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}
