# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — touchpad on/off key (steelbore-touchpad-toggle)
#
# One switch for every session: the kernel's input `inhibited` attribute
# (Linux 5.6+), written by `steelbore-touchpad-toggle` (pkgs/steelbore-touchpad-toggle).
# An inhibited device delivers no events at all, below evdev, so GNOME, Plasma,
# COSMIC, Niri, LeftWM and Margo (Wayland and X11) all lose the touchpad
# together and no desktop's own touchpad setting is involved. The TrackPoint is
# a different device and keeps working.
#
# The attribute is root-owned, so a udev rule hands it to the `input` group
# (the primary user is in it) as the device appears: no sudo, no daemon, no
# setuid. Only that one file per touchpad changes. The state is the kernel's
# own flag and resets at boot, so the touchpad always starts on.
#
# The rule matches the event node, whose udev properties (ID_INPUT_TOUCHPAD,
# set by 60-input-id.rules) name it a touchpad, and acts on its parent
# `inputN` directory, where `inhibited` lives.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.steelbore.hardware.touchpad;
  touchpad = (import ../../pkgs { inherit pkgs; }).steelbore-touchpad-toggle;
  chgrp = "${pkgs.coreutils}/bin/chgrp";
  chmod = "${pkgs.coreutils}/bin/chmod";
in
{
  options.steelbore.hardware.touchpad = {
    enable = lib.mkEnableOption "the touchpad on/off key (steelbore-touchpad-toggle, Rust; kernel input `inhibited` flag)";
  };

  config = lib.mkIf cfg.enable {
    # On PATH for the keys every session binds (docs/keybindings.md) and for
    # `steelbore-touchpad-toggle status --json`.
    environment.systemPackages = [ touchpad ];

    services.udev.extraRules = ''
      # steelbore-touchpad-toggle: let the input group switch a touchpad off and on.
      ACTION=="add|change", SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_TOUCHPAD}=="1", RUN+="${chgrp} input /sys%p/../inhibited", RUN+="${chmod} g+w /sys%p/../inhibited"
    '';
  };
}
