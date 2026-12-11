# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — COSMIC panel applet: the identity banner.
#
# The eww bars (Niri, Margo, LeftWM), Plasma's launcher and GNOME's top bar
# all show the logo and the OS name in capitals; COSMIC's panel only takes
# applets, so this is a minimal libcosmic one (src/main.rs): the `logo` icon
# plus that text, with no menu and no state. Its app id, text and logo come from lib/identity.nix
# through the build environment, so nothing is retyped in the Rust.
#
# The panel finds an applet by the id of its .desktop file
# (`X-CosmicApplet=true`), which is why the file below is named after
# `passthru.appletId`; users/mj/cosmic-banner.nix puts that id on the panel.
#
# libcosmic is a git dependency, pinned by Cargo.lock to the revision nixpkgs'
# own COSMIC applets build against (the lock was seeded from
# cosmic-ext-applet-caffeine's). Bump it with nixpkgs' COSMIC, never alone:
# `cargo update -p libcosmic` in this directory, then refresh `cargoHash`.
{
  lib,
  rustPlatform,
  libcosmicAppHook,
}:

let
  # Package files get no specialArgs; read the identity directly.
  steelboreIdentity = import ../../lib/identity.nix;
  # Reverse-DNS from the vendor id: org.spacecraftsoftware.steelbore.Banner.
  appletId = "org.${
    lib.replaceStrings [ "-" ] [ "" ] steelboreIdentity.vendorId
  }.${steelboreIdentity.id}.Banner";
  pname = "steelbore-cosmic-banner";

  desktop = ''
    [Desktop Entry]
    Name=${steelboreIdentity.name} banner
    Comment=The ${steelboreIdentity.fullName} logo and banner for the COSMIC panel
    Type=Application
    Exec=${pname}
    Terminal=false
    Categories=Cosmic;Iced;
    Icon=${steelboreIdentity.logo}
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

  cargoHash = "sha256-gPF0jOQ0yPSAciQsQaFfrDnXjEJ696HFKHW7Mg2HaH0=";

  # Wraps the binary with what every libcosmic app needs at run time
  # (Wayland, xkbcommon, the COSMIC icon and theme paths).
  nativeBuildInputs = [ libcosmicAppHook ];

  env = {
    STEELBORE_APPLET_ID = appletId;
    STEELBORE_BANNER = lib.toUpper steelboreIdentity.name;
    STEELBORE_LOGO = steelboreIdentity.logo;
    STEELBORE_BANNER_FONT = (import ../../lib/banner-font.nix).family;
  };

  inherit desktop;
  passAsFile = [ "desktop" ];
  postInstall = ''
    install -Dm644 "$desktopPath" "$out/share/applications/${appletId}.desktop"
  '';

  passthru = { inherit appletId; };

  meta = {
    description = "COSMIC panel applet showing the ${steelboreIdentity.name} identity banner";
    license = lib.licenses.gpl3Plus;
    mainProgram = pname;
    platforms = lib.platforms.linux;
  };
}
