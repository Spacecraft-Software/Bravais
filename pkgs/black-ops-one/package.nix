# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Black Ops One, the banner font (lib/banner-font.nix).
#
# nixpkgs carries it only inside `google-fonts`, whose source is the whole
# google/fonts repository (gigabytes) even when `fonts` selects one family,
# so the single font file and its licence are fetched from that repository
# at a pinned commit instead. The face has been unchanged upstream since
# its release; bump the commit and both hashes by hand if it ever moves.
{
  lib,
  stdenvNoCC,
  fetchurl,
}:

let
  rev = "195f1f7a9cb9a66ae197f8e38c53fbf78f1c16f4";
  base = "https://raw.githubusercontent.com/google/fonts/${rev}/ofl/blackopsone";
  font = fetchurl {
    url = "${base}/BlackOpsOne-Regular.ttf";
    hash = "sha256-KCqCW18pQ3c4fjlp92VAgVfb6o2g9dCq5oxrxwSxRbM=";
  };
  licence = fetchurl {
    url = "${base}/OFL.txt";
    hash = "sha256-9nykogBCSGjuj81UZNezWsHL93I/a/29GahSRon6uag=";
  };
in
stdenvNoCC.mkDerivation {
  pname = "black-ops-one";
  version = "0-unstable-2026-12-02";

  dontUnpack = true;

  installPhase = ''
    runHook preInstall
    install -Dm644 ${font} $out/share/fonts/truetype/BlackOpsOne-Regular.ttf
    install -Dm644 ${licence} $out/share/doc/black-ops-one/OFL.txt
    runHook postInstall
  '';

  meta = {
    description = "Black Ops One, a stencil display typeface (the Steelbore banner font)";
    homepage = "https://fonts.google.com/specimen/Black+Ops+One";
    license = lib.licenses.ofl;
    platforms = lib.platforms.all;
  };
}
