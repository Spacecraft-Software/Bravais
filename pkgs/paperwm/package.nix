# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — PaperWM, built from its GitHub release.
#
# nixpkgs packages PaperWM from extensions.gnome.org, whose newest build
# (148, PaperWM 50.0.1) declares GNOME 45–50, so the shell refuses it on
# GNOME 51 (NixOS 26.11 and unstable). PaperWM 51.0.0 declares 51 but has
# not reached extensions.gnome.org, so this builds it from the non-flake
# `paperwm` input (flake.nix), pinned to a release tag: a new release is an
# edit of the tag, then `nix flake update paperwm`.
#
# The file set is the one upstream's `make release` zips (RELEASE_FILES in
# its Makefile); its `make install` symlinks a developer checkout instead,
# which is no use here. The schema is compiled here rather than trusting
# the committed gschemas.compiled to match the XML.
#
# `passthru.shellVersions` is metadata.json's `shell-version` list, read at
# evaluation time from the source, so users/mj/gnome.nix can tell whether
# this build loads on the channel's GNOME without a hand-kept bound.
{
  lib,
  stdenvNoCC,
  glib,
  paperwmSrc ? null,
}:

let
  src =
    if paperwmSrc == null then
      throw "paperwm needs the `paperwm` flake input (paperwmSrc)"
    else
      paperwmSrc;
  metadata = builtins.fromJSON (builtins.readFile "${src}/metadata.json");
  uuid = metadata.uuid;
in
stdenvNoCC.mkDerivation {
  pname = "gnome-shell-extension-paperwm";
  version = metadata."version-name";
  inherit src;

  nativeBuildInputs = [ glib ];

  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    dest=$out/share/gnome-shell/extensions/${uuid}
    mkdir -p $dest/schemas $dest/config
    cp -r ./*.js ./*.ui resources metadata.json stylesheet.css LICENSE $dest/
    cp config/user.js config/user.css $dest/config/
    cp schemas/*.gschema.xml $dest/schemas/
    glib-compile-schemas $dest/schemas
    runHook postInstall
  '';

  passthru = {
    extensionUuid = uuid;
    extensionPortalSlug = "paperwm";
    shellVersions = metadata."shell-version";
  };

  meta = {
    description = "Tiled, scrollable window management for GNOME Shell";
    homepage = "https://github.com/paperwm/PaperWM";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}
