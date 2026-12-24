# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — youtui, a YouTube Music TUI and CLI (built from source;
# not in nixpkgs, and upstream ships no binaries or flake)
#
# Bumped by hand: change `version`, then both hashes.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  pkg-config,
  alsa-lib,
  openssl,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "youtui";
  version = "0.0.41";

  src = fetchFromGitHub {
    owner = "nick42d";
    repo = "youtui";
    tag = "youtui/v${finalAttrs.version}";
    hash = "sha256-PWOxiiPHGPNY84FA2NLGIySFgx9gTjKXcxK5wxXdUiI=";
  };

  cargoHash = "sha256-IPuNjtQQWt7gQKoTBaPDX05OuCqpizbRqUsYhHsESjg=";
  cargoBuildFlags = [
    "--package"
    "youtui"
  ];
  # The tests reach YouTube.
  doCheck = false;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [
    alsa-lib
    openssl
  ];

  # The cargo setup hook points aws-lc-sys at a system AWS-LC; build the
  # crate's own copy.
  preBuild = ''
    export AWS_LC_SYS_USE_SYSTEM=0
  '';

  meta = {
    description = "TUI and CLI YouTube Music player";
    homepage = "https://github.com/nick42d/youtui";
    license = lib.licenses.mit;
    mainProgram = "youtui";
    platforms = lib.platforms.linux;
  };
})
