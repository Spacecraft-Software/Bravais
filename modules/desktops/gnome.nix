# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — GNOME Desktop Environment (Wayland)
{
  config,
  lib,
  pkgs,
  unstablePkgs,
  paperwmSrc,
  resourceMonitorSrc,
  steelborePalette,
  ...
}:

let
  # PaperWM and Resource Monitor, built from their GitHub releases: the
  # extensions.gnome.org builds nixpkgs carries stop at GNOME 50.
  inTree = import ../../pkgs {
    inherit pkgs;
    paperwm = paperwmSrc;
    resource-monitor = resourceMonitorSrc;
  };
in

{
  options.steelbore.desktops.gnome = {
    enable = lib.mkEnableOption "GNOME Desktop Environment (Wayland)";
  };

  config = lib.mkIf config.steelbore.desktops.gnome.enable {
    # Enable GNOME
    services.xserver.enable = true;
    services.displayManager.gdm.enable = lib.mkDefault false; # Use greetd instead
    # services.displayManager.gdm.wayland removed in GNOME 50 (always Wayland)
    services.desktopManager.gnome.enable = true;

    # Install GSConnect below. Use the shared module for its TCP/UDP ports
    # (1714-1764), leaving Plasma's explicit native package choice intact.
    # On GNOME-only hosts the module adds no competing daemon package.
    programs.kdeconnect = {
      enable = true;
      package = lib.mkDefault null;
    };

    # Plasma's daemon normally autostarts in every desktop. Keep its upstream
    # entry for the other sessions, but let GSConnect own phone connections in
    # GNOME; the two implementations must not run there together.
    environment.etc = lib.mkMerge [
      # The GSConnect browser extension's host, where Chrome
      # (/etc/opt/chrome) and Brave (both paths are in its binary) read
      # system-wide manifests. GSConnect deletes the per-profile copies in
      # those two browsers at every start (lib/gsconnect-host.nix).
      (
        let
          host = import ../../lib/gsconnect-host.nix pkgs;
        in
        {
          "opt/chrome/native-messaging-hosts/${host.name}.json".text = host.manifest;
          "chromium/native-messaging-hosts/${host.name}.json".text = host.manifest;
        }
      )
      (lib.mkIf config.steelbore.desktops.plasma.enable {
        "xdg/autostart/org.kde.kdeconnect.daemon.desktop".source =
          pkgs.runCommand "kdeconnect-autostart.desktop" { nativeBuildInputs = [ pkgs.desktop-file-utils ]; }
            ''
              cp ${pkgs.kdePackages.kdeconnect-kde}/etc/xdg/autostart/org.kde.kdeconnect.daemon.desktop "$out"
              chmod u+w "$out"
              desktop-file-edit --add-not-show-in=GNOME "$out"
            '';
      })
    ];

    # GNOME packages
    environment.systemPackages = with pkgs; [
      # Core GNOME utilities
      gnome-tweaks
      dconf-editor

      # Extension management
      gnome-extension-manager
      gnome-browser-connector

      # Extensions. Only ones whose metadata lists the GNOME the stable
      # channel ships (50): GNOME refuses to load any other, and Extension
      # Manager marks it with an error. Checked against GNOME 51 (26.11 and
      # unstable) on 2026-12-06: every extension Bravais enables declares
      # it, PaperWM and Resource Monitor through their GitHub releases
      # (pkgs/); toggler, vim-alt-tab and warp-toggle, installed but not
      # enabled, still declare 50 at most and will not load there. Dropped
      # 2026-12-03 for declaring GNOME 49 at most on GNOME 50: forge,
      # launcher, open-bar, wayland-or-x11, window-gestures,
      # window-title-is-back. Check a candidate with
      #   jaq '."shell-version"' <ext>/share/gnome-shell/extensions/*/metadata.json
      gnomeExtensions.gsconnect
      gnomeExtensions.caffeine
      gnomeExtensions.just-perfection
      gnomeExtensions.toggler
      gnomeExtensions.vim-alt-tab
      gnomeExtensions.tweaks-in-system-menu
      gnomeExtensions.yakuake
      # Tiling: Pop Shell is THE tiler — COSMIC's ancestor, tiling the way
      # COSMIC, Plasma, Margo and LeftWM do, on the shared keys
      # (users/mj/gnome.nix). PaperWM (the scrolling tiler until 2026-12-18,
      # docs/tiling-scrolling.md; built from its GitHub release, pkgs/paperwm)
      # and O-Tiling stay installed but switched off: two tilers fight over
      # the same windows. Only nixpkgs-unstable packages O-Tiling; an
      # extension is plain JavaScript, so taking it from there builds nothing
      # against the other channel. The three below overlap and conflict with
      # Pop Shell (elegance plan 4.3).
      gnomeExtensions.pop-shell
      inTree.paperwm
      unstablePkgs.gnomeExtensions.o-tiling
      # gnomeExtensions.tiling-shell   # DISABLED — overlaps pop-shell
      # gnomeExtensions.smart-tiling   # DISABLED — overlaps pop-shell
      # gnomeExtensions.ollama-indicator   # DISABLED — re-enable by uncommenting (Ollama status indicator)
      # gnomeExtensions.simple-tiling   # DISABLED — overlaps pop-shell
      gnomeExtensions.warp-toggle
      # From its GitHub release too (pkgs/gnome-resource-monitor), for the
      # same reason as PaperWM.
      inTree.gnome-resource-monitor
      # Parity with the other sessions, all enabled from users/mj/gnome.nix:
      # a system tray (the eww bars' systray, Plasma's and COSMIC's status
      # areas — without it nm-applet and many Flatpak apps have no icon on
      # GNOME), clipboard history (COSMIC's clipboard-manager applet, Plasma's
      # Klipper) and numbered workspace buttons (the bars' and COSMIC's
      # workspace widgets).
      gnomeExtensions.appindicator
      gnomeExtensions.clipboard-indicator
      gnomeExtensions.space-bar
      # The top-bar clock in ISO 8601 (%Y-%m-%d %H:%M:%S), as every other
      # bar shows it: GNOME's own clock follows the locale and has no format
      # setting. Declares GNOME 45-50; the format is in users/mj/gnome.nix.
      gnomeExtensions.panel-date-format
      # Super alone opens the app grid; enabled from users/mj/gnome.nix.
      gnomeExtensions.start-overlay-in-application-view
      # The identity banner beside the logo in the top bar, as the eww bars
      # and Plasma's launcher show it, and the bar painted from the palette
      # as they are; enabled from users/mj/gnome.nix.
      # The top-left hot corner opens the window overview, not the app grid
      # the line above sends Super to; enabled from users/mj/gnome.nix.
      (import ../../pkgs { inherit pkgs; }).steelbore-gnome-overview
      ((import ../../pkgs { inherit pkgs; }).steelbore-gnome-banner.override {
        panel = { inherit (steelborePalette) background foreground accent; };
      })
    ];

    # Portal routing — NixOS's services.desktopManager.gnome.enable already
    # registers xdg-desktop-portal-gnome + -gtk in xdg.portal.extraPortals.
    # We add only the explicit per-DE config so multi-DE installs route
    # interfaces deterministically (avoids spillover from another DE's
    # configPackages when GNOME is the active session).
    xdg.portal.config.gnome.default = [
      "gnome"
      "gtk"
    ];

    # Exclude bloat
    environment.gnome.excludePackages = with pkgs; [
      gnome-tour
      gnome-music
      epiphany
      geary
      totem
    ];
  };
}
