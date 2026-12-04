# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — User System Configuration
{ primaryUser, ... }:

let
  # Operator's standalone shell (Spacecraft-Software/Operator), installed
  # out-of-band by its own `cargo build` — not a Nix package, same posture as
  # the self-updating CLIs of constraint #4. If the binary is ever missing at
  # login, root (Brush) and the Nushell/Brush/Ion entries in /etc/shells
  # remain the recovery path.
  mjsh = "/home/${primaryUser}/.local/bin/mjsh";
in
{
  # Appended to hosts/common.nix's list (lists merge) — nushell, brush and ion stay.
  environment.shells = [ mjsh ];

  users.users.${primaryUser} = {
    isNormalUser = true;
    description = "Mohamed Hammad";
    extraGroups = [
      "networkmanager"
      "wheel"
      "input"
      "video"
      "audio"
      "seat" # Access to /run/seatd.sock (cosmic-comp kiosk for the shell sessions)
      # /dev/uinput, for Escape Pod's virtual output devices in desktop sessions
      # (modules/desktops/mouse-workspace-nav.nix enables hardware.uinput, which
      # creates this group). `input` above covers only READING the real
      # devices; creating a virtual one needs this.
      "uinput"
    ];
    shell = mjsh;
    # Keep the user manager running from boot to shutdown, not only while a session is
    # open. Without it, ending the last session (a logout, a switch to another desktop, a
    # crashed gnome-shell) stops every user unit: on 2026-12-04 a gnome-shell segfault
    # stopped a fuzz run's `systemd-run --user --scope` 14 s later. With it, user units
    # outlive the session. A scope still keeps the terminal it was started from, and
    # closing that terminal can stop it, so a long job is better run as a transient
    # service (`systemd-run --user --unit=…`). /run/user/<uid> stays too, so a
    # `--runtime` override (`browser-cap off`) now lasts until reboot.
    linger = true;
  };
}
