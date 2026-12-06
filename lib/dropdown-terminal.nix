# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE drop-down terminal: the window class every session
# matches and the command that starts it (docs/keybindings.md, "Drop-down
# terminal"). Super+` toggles it.
#
# A class of its own is what lets each session tell the drop-down from an
# ordinary WezTerm window. `--always-new-process` is load-bearing: WezTerm
# otherwise hands the request to an already-running GUI process, whose class
# the new window inherits, and the drop-down comes up as a plain terminal.
#
# `program` and `args` are the same command, split: LeftWM 0.5.5 runs a
# scratchpad's `value` as a program name with no shell, so it needs the
# arguments apart (`command` is their join, for the sessions that use a shell).
let
  appId = "steelbore-dropdown";
  program = "wezterm";
  args = [
    "start"
    "--always-new-process"
    "--class"
    appId
  ];
in
{
  inherit appId program args;
  command = builtins.concatStringsSep " " ([ program ] ++ args);
  # Share of the screen it covers: the full width, the top half.
  heightPercent = 50;
}
