# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE drop-down terminal: the window class every session
# matches and the command that starts it (docs/keybindings.md, "Drop-down
# terminal"). Super+` toggles it.
#
# A class of its own is what lets each session tell the drop-down from an
# ordinary WezTerm window. `--always-new-process` is load-bearing: WezTerm
# otherwise hands the request to an already-running GUI process, whose class
# the new window inherits, and the drop-down comes up as a plain terminal.
let
  appId = "steelbore-dropdown";
in
{
  inherit appId;
  command = "wezterm start --always-new-process --class ${appId}";
  # Share of the screen it covers: the full width, the top half.
  heightPercent = 50;
}
