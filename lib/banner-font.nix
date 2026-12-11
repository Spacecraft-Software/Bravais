# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE banner font: the typeface of the "STEELBORE OS"
# title on every bar (the eww bars, GNOME's top-bar extension, COSMIC's
# banner applet, Plasma's banner widget). Chosen by the user on 2026-12-11.
#
# A display face for the banner alone: the UI (Hack Nerd Font), terminal
# (JetBrainsMono Nerd Font) and console (Terminus) fonts are unchanged
# (modules/theme/fonts.nix, AGENTS.md "Changing fonts").
#
# `family` is the fontconfig family name of pkgs/black-ops-one, read with
# `fc-scan --format '%{family}'` on the font file, not guessed: a wrong name
# builds fine and silently falls back to the default font.
{
  family = "Black Ops One";
}
