# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — bluetui, a Bluetooth manager in Rust: full-screen,
# line by line, or as commands. nixpkgs has upstream (pythops/bluetui); this is
# our fork, which adds the command line, accessible mode and Steelbore themes.
#
# Bumped by hand: change `version`, then `hash` to the archive's line in the
# release's SHA256SUMS (`nix hash convert --hash-algo sha256 <hex>`).
{
  lib,
  rustPlatform,
  fetchurl,
  dbus,
  pkg-config,
  texinfo,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "bluetui";
  version = "0.9.0";

  src = fetchurl {
    url = "https://github.com/Spacecraft-Software/bluetui/releases/download/spacecraft-v${finalAttrs.version}/bluetui-${finalAttrs.version}.tar.gz";
    hash = "sha256-2+qenv8v5JJrjsJZB+yASZJi2ujHVXXKuOPLsXmEESU=";
  };

  # The release archive contains every dependency, so there is no cargoHash.
  cargoVendorDir = "vendor";

  nativeBuildInputs = [
    pkg-config
    texinfo
  ];
  buildInputs = [ dbus ];

  # A test needs the overflow checks, which a release build turns off. Debug
  # information is left out to save disk space.
  checkType = "debug";
  env.CARGO_PROFILE_DEV_DEBUG = "0";

  postInstall = ''
    mkdir -p $out/share/info
    makeinfo --no-split --output=$out/share/info/bluetui.info doc/bluetui.texi
  '';

  meta = {
    description = "Bluetooth manager for the terminal, with a scriptable command line";
    homepage = "https://github.com/Spacecraft-Software/bluetui";
    license = lib.licenses.gpl3Only;
    mainProgram = "bluetui";
    platforms = lib.platforms.linux;
  };
})
