# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — wiremix, a PipeWire mixer in Rust: full-screen, line by
# line, or as commands. nixpkgs has upstream (tsowell/wiremix); this is our fork,
# which adds the command line, accessible mode, the Steelbore themes and the
# second command name `audio-mixer`.
#
# Bumped by hand: change `version`, then `hash` to the archive's line in the
# release's SHA256SUMS (`nix hash convert --hash-algo sha256 <hex>`), then
# `cargoHash`.
{
  lib,
  rustPlatform,
  fetchurl,
  pkg-config,
  pipewire,
  texinfo,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "wiremix";
  version = "0.12.1";

  src = fetchurl {
    url = "https://github.com/Spacecraft-Software/wiremix/releases/download/v${finalAttrs.version}/wiremix-${finalAttrs.version}.tar.gz";
    hash = "sha256-TXZdO9LwuRtapBQ4njZp1kb76MXvmFfXUAeQmeCNh7I=";
  };

  cargoHash = "sha256-Pbt2Xo4l9aFrIThlF72KNFeiqgaGh0SbH+ZBzZ6ss70=";

  nativeBuildInputs = [
    pkg-config
    rustPlatform.bindgenHook
    texinfo
  ];
  buildInputs = [ pipewire ];

  # A test needs the overflow checks, which a release build turns off. Debug
  # information is left out to save disk space.
  checkType = "debug";
  env.CARGO_PROFILE_DEV_DEBUG = "0";

  postInstall = ''
    ln -s wiremix $out/bin/audio-mixer
    make info
    install -Dm644 doc/wiremix.info -t $out/share/info
    install -Dm644 wiremix.desktop -t $out/share/applications
    install -Dm644 README.md wiremix.toml -t $out/share/doc/wiremix
  '';

  meta = {
    description = "Mixer for PipeWire with a TUI and a command-line interface";
    homepage = "https://github.com/Spacecraft-Software/wiremix";
    license = lib.licenses.gpl3Plus;
    mainProgram = "wiremix";
    platforms = lib.platforms.linux;
  };
})
