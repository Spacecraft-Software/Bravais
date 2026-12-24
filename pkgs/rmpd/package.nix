# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — rmpd, a Music Player Daemon protocol server in Rust
# (official release binary; not in nixpkgs, and upstream ships no flake)
#
# Vendored pin: `nix run .#update-vendored -- rmpd` rewrites `version` and
# `hash`. Never bump it by hand.
{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
  alsa-lib,
  pipewire,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "rmpd";
  version = "0.22.3";

  src = fetchurl {
    url = "https://github.com/M0Rf30/rmpd/releases/download/${finalAttrs.version}/rmpd-${finalAttrs.version}-x86_64-unknown-linux-gnu.tar.gz";
    hash = "sha256-TqXViYJ6mDilpb+2w+zZLTqq3rjwJFNk85OTCxOI17Q=";
  };

  # The tarball holds the one binary, at its root.
  sourceRoot = ".";

  nativeBuildInputs = [ autoPatchelfHook ];
  buildInputs = [
    alsa-lib
    pipewire
    stdenv.cc.cc.lib
  ];

  installPhase = ''
    runHook preInstall
    install -Dm755 rmpd $out/bin/rmpd
    runHook postInstall
  '';

  meta = {
    description = "Music Player Daemon protocol server written in Rust";
    homepage = "https://github.com/M0Rf30/rmpd";
    license = with lib.licenses; [
      asl20
      mit
    ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "rmpd";
    platforms = [ "x86_64-linux" ];
  };
})
