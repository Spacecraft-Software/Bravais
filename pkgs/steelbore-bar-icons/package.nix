# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-bar-icons: the bars' monitor glyphs
# (lib/bar-glyphs.nix) as SVG icons, drawn at build time from Symbols Nerd
# Font, so a bar that takes icon files (KVitals on Plasma) shows the very
# glyphs the eww bars print. One file per glyph, named after the KVitals
# icon it stands in for.
{
  lib,
  runCommand,
  python3,
  nerd-fonts,
}:

let
  glyphs = import ../../lib/bar-glyphs.nix;
  python = python3.withPackages (p: [ p.fonttools ]);
  font = "${nerd-fonts.symbols-only}/share/fonts/truetype/NerdFonts/Symbols/SymbolsNerdFont-Regular.ttf";
  pairs = lib.mapAttrsToList (_: g: "${g.kvitals}=${g.codepoint}") glyphs;
in
runCommand "steelbore-bar-icons"
  {
    meta = {
      description = "The Steelbore bars' monitor glyphs as SVG icons";
      license = lib.licenses.gpl3Plus;
      platforms = lib.platforms.all;
    };
  }
  ''
    mkdir -p $out/share/steelbore/bar-icons
    ${lib.getExe python} -I ${./glyph2svg.py} ${font} $out/share/steelbore/bar-icons \
      ${lib.escapeShellArgs pairs}
  ''
