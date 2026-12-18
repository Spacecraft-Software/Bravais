# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — COSMIC panel applet: the system monitor.
#
# CPU, RAM and the network's download and upload rates, as the eww bars,
# KVitals on Plasma and Resource Monitor on GNOME show them: the glyphs of
# lib/bar-glyphs.nix, CPU and RAM in the warning colour from 75 % and the
# error colour from 90 % (src/main.rs). It replaces Minimon, which has no
# thresholds.
#
# The panel finds an applet by the id of its .desktop file
# (`X-CosmicApplet=true`), named after `passthru.appletId`;
# modules/desktops/cosmic.nix puts that id on the panel.
#
# libcosmic is a git dependency, pinned by Cargo.lock to the same revision as
# pkgs/steelbore-cosmic-banner (the lock was copied from it). Bump the two
# together with nixpkgs' COSMIC: `cargo update -p libcosmic` in each
# directory, then refresh both `cargoHash`es.
{
  lib,
  rustPlatform,
  libcosmicAppHook,
}:

let
  # Package files get no specialArgs; read the identity and glyphs directly.
  steelboreIdentity = import ../../lib/identity.nix;
  glyphs = import ../../lib/bar-glyphs.nix;
  # Reverse-DNS from the vendor id: org.spacecraftsoftware.steelbore.Monitor.
  appletId = "org.${
    lib.replaceStrings [ "-" ] [ "" ] steelboreIdentity.vendorId
  }.${steelboreIdentity.id}.Monitor";
  pname = "steelbore-cosmic-monitor";

  desktop = ''
    [Desktop Entry]
    Name=${steelboreIdentity.name} system monitor
    Comment=CPU, memory and network rates for the COSMIC panel
    Type=Application
    Exec=${pname}
    Terminal=false
    Categories=Cosmic;Iced;
    Icon=utilities-system-monitor-symbolic
    NoDisplay=true
    X-CosmicApplet=true
  '';
in
rustPlatform.buildRustPackage {
  inherit pname;
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
    ];
  };

  cargoHash = "sha256-qeVU1rQootqHOy+fTgLTwgJ5Dclap7OmNh7gxrM9RQg=";

  # Wraps the binary with what every libcosmic app needs at run time
  # (Wayland, xkbcommon, the COSMIC icon and theme paths).
  nativeBuildInputs = [ libcosmicAppHook ];

  env = {
    STEELBORE_APPLET_ID = appletId;
    STEELBORE_GLYPH_CPU = glyphs.cpu.codepoint;
    STEELBORE_GLYPH_RAM = glyphs.ram.codepoint;
    STEELBORE_GLYPH_NET_DOWN = glyphs.netDown.codepoint;
    STEELBORE_GLYPH_NET_UP = glyphs.netUp.codepoint;
  };

  inherit desktop;
  passAsFile = [ "desktop" ];
  postInstall = ''
    install -Dm644 "$desktopPath" "$out/share/applications/${appletId}.desktop"
  '';

  passthru = { inherit appletId; };

  meta = {
    description = "COSMIC panel applet showing CPU, memory and network rates as the other Steelbore bars do";
    license = lib.licenses.gpl3Plus;
    mainProgram = pname;
    platforms = lib.platforms.linux;
  };
}
