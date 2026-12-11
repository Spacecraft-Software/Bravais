# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — clipboard history for the window managers (Ringboard)
#
# GNOME (Clipboard Indicator), Plasma (Klipper) and COSMIC (its clipboard
# applet) have their own; Niri, Margo and LeftWM get Ringboard, a Rust
# clipboard manager with an egui GUI and a ratatui TUI (lib/clipboard-history.nix).
#
# Only the server is a systemd unit, wanted by the user's default.target: it
# holds the history and serves every session. The watcher is started by the
# session itself (Niri's spawn-at-startup, Margo's exec-once, LeftWM's theme
# `up`), never by graphical-session.target: LeftWM and Margo do not reach
# that target, and GNOME, Plasma and COSMIC, which do, need no second
# clipboard manager. A watcher started that way ends with its compositor.
#
# nixpkgs' own `services.ringboard` module is not used: its listener is
# wanted by graphical-session.target in every session and both of its
# services log at trace level.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  clip = import ../../lib/clipboard-history.nix;
  # From the X11 build, only what the Wayland build lacks, so the two never
  # offer the same command.
  x11Parts = pkgs.runCommand "ringboard-x11-parts" { } ''
    mkdir -p $out/bin
    ln -s ${pkgs.ringboard}/bin/${clip.x11Watcher} $out/bin/${clip.x11Watcher}
    ln -s ${pkgs.ringboard}/bin/ringboard-egui $out/bin/${clip.x11Gui}
  '';
in
{
  config =
    lib.mkIf
      (
        config.steelbore.desktops.niri.enable
        || config.steelbore.desktops.margo.enable
        || config.steelbore.desktops.leftwm.enable
      )
      {
        environment.systemPackages = [
          pkgs.ringboard-wayland # Rust — clipboard history: server, Wayland watcher, egui GUI, TUI, CLI
          x11Parts # Rust — Ringboard's X11 watcher and GUI, for LeftWM
        ];

        systemd.user.services.ringboard-server = {
          description = "Ringboard clipboard history server";
          documentation = [ "https://github.com/SUPERCILEX/clipboard-history" ];
          wantedBy = [ "default.target" ];
          serviceConfig = {
            Type = "notify";
            ExecStart = "${pkgs.ringboard-wayland}/bin/ringboard-server";
            Environment = "RUST_LOG=warn";
            Restart = "on-failure";
          };
        };
      };
}
