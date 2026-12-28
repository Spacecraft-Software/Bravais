# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Typography Configuration
{
  pkgs,
  ...
}:

{
  fonts.packages = with pkgs; [
    # UI / General — Hack (Nerd Font patched)
    nerd-fonts.hack

    # Code / Terminal — DejaVu Sans Mono (Nerd Font patched)
    nerd-fonts.dejavu-sans-mono

    # DejaVu Serif, the serif default
    dejavu_fonts

    # Atkinson Hyperlegible (original, Next and Mono), for apps that pick it;
    # none of the three is a fontconfig default.
    atkinson-hyperlegible
    atkinson-hyperlegible-next
    atkinson-hyperlegible-mono

    # Nerd Fonts (icons fallback)
    nerd-fonts.caskaydia-mono

    # Symbol-only Nerd Font — required by Rio for icon glyph fallback
    nerd-fonts.symbols-only

    # The banner font, for the "STEELBORE OS" title on every bar
    # (lib/banner-font.nix); OFL, fetched alone (pkgs/black-ops-one).
    (import ../../pkgs { inherit pkgs; }).black-ops-one
  ];

  fonts.fontconfig.defaultFonts = {
    monospace = [
      "DejaVuSansM Nerd Font"
      "CaskaydiaMono Nerd Font"
    ];
    sansSerif = [ "Hack Nerd Font" ];
    serif = [ "DejaVu Serif" ];
  };
}
