# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — one menu entry per application (steelbore-menu)
#
# An application installed twice (Nix and Flatpak), or one that registers its
# own launcher beside another, shows twice in every menu. `steelbore-menu
# duplicate apply` keeps one and hides the rest by writing a `NoDisplay=true` file with the same
# ID into ~/.local/share/applications, which every session's menu honours.
#
# The user service only repeats decisions already made with that command: after
# a rebuild moved a store path, or after an application rewrote its launcher.
# It never decides anything new; it says so in a notification instead.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.steelbore.menu;
  inherit (import ../../pkgs { inherit pkgs; }) steelbore-menu;
in
{
  options.steelbore.menu = {
    enable = lib.mkEnableOption "steelbore-menu, which keeps one menu entry per application (Rust)";
    allow = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      example = [ "VSCodium" ];
      description = "Application names installed twice on purpose, whose menu entries are all kept.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ steelbore-menu ];

    environment.etc."steelbore/menu.json".text = builtins.toJSON { inherit (cfg) allow; };

    systemd.user.services.steelbore-menu = {
      description = "Keep hidden duplicate menu entries hidden";
      # After the session target: the notification needs its daemon.
      after = [ "graphical-session.target" ];
      wantedBy = [ "graphical-session.target" ];
      # A browser writing many web apps at once triggers a run for each; the
      # default limit (5 in 10 s) would stop the watch for the session.
      startLimitBurst = 60;
      startLimitIntervalSec = 60;
      # Keep the session's PATH: it is where a kept entry's program is found.
      enableDefaultPath = false;
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${lib.getExe steelbore-menu} entry sync --notify --quiet";
      };
    };

    # An application that rewrites its launcher at start (ZCode) brings its
    # entry back. A run that has nothing to change writes nothing here, so
    # this cannot start itself in a loop.
    systemd.user.paths.steelbore-menu = {
      description = "Watch for new or rewritten launchers";
      wantedBy = [ "graphical-session.target" ];
      pathConfig.PathChanged = "%h/.local/share/applications";
    };
  };
}
