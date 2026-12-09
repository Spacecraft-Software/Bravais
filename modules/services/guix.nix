# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — GNU Guix daemon beside Nix
#
# Runs guix-daemon with its own /gnu/store, so `guix build`, `guix shell` and
# `guix package` work for the user. Needed to build-test the Guix package
# definitions Spacecraft Software ships (Standard §5.5; first used for
# Rendezvous' packaging/guix.scm). Guix keeps its own store and profiles, so
# nothing here touches /nix/store or the NixOS configuration.
#
# Undo: set `steelbore.services.guix.enable = false` and rebuild. The daemon
# and its build users go; /gnu and /var/guix stay on disk until removed by hand.
{
  config,
  lib,
  ...
}:

{
  options.steelbore.services.guix = {
    enable = lib.mkEnableOption "the GNU Guix daemon (guix-daemon, /gnu/store)";
  };

  config = lib.mkIf config.steelbore.services.guix.enable {
    services.guix = {
      enable = true;
      # Weekly, like the Nix GC: `guix gc` frees store items no profile uses.
      gc.enable = true;
    };

    # Socket-activated only. nixpkgs also wants the service from
    # multi-user.target, so a switch that restarts both starts the daemon
    # first, the socket then refuses to listen ("Socket service
    # guix-daemon.service already active, refusing") and
    # switch-to-configuration exits 4. The daemon takes the socket from
    # systemd ("socket-activated with 1 socket"), so `guix` and the weekly
    # `guix gc` still start it on demand.
    systemd.services.guix-daemon.wantedBy = lib.mkForce [ ];
  };
}
