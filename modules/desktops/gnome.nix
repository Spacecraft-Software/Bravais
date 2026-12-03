# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — GNOME Desktop Environment (Wayland)
{
  config,
  lib,
  pkgs,
  ...
}:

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
    environment.etc = lib.mkIf config.steelbore.desktops.plasma.enable {
      "xdg/autostart/org.kde.kdeconnect.daemon.desktop".source =
        pkgs.runCommand "kdeconnect-autostart.desktop" { nativeBuildInputs = [ pkgs.desktop-file-utils ]; }
          ''
            cp ${pkgs.kdePackages.kdeconnect-kde}/etc/xdg/autostart/org.kde.kdeconnect.daemon.desktop "$out"
            chmod u+w "$out"
            desktop-file-edit --add-not-show-in=GNOME "$out"
          '';
    };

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
      # Manager marks it with an error. Not yet checked against unstable's
      # GNOME 51, where toggler, vim-alt-tab, warp-toggle, resource-monitor and
      # start-overlay-in-application-view still declare 50 at most. Dropped 2026-12-03 for declaring GNOME 49 at most
      # on GNOME 50: forge, launcher, open-bar, wayland-or-x11,
      # window-gestures, window-title-is-back. Check a candidate with
      #   jaq '."shell-version"' <ext>/share/gnome-shell/extensions/*/metadata.json
      gnomeExtensions.gsconnect
      gnomeExtensions.caffeine
      gnomeExtensions.just-perfection
      gnomeExtensions.toggler
      gnomeExtensions.vim-alt-tab
      gnomeExtensions.tweaks-in-system-menu
      gnomeExtensions.yakuake
      # Tiling: no tiling extension is installed while Forge (GNOME 49 at
      # most) has no replacement here. The three below overlap one another
      # (elegance plan 4.3); enable at most one.
      # gnomeExtensions.tiling-shell   # DISABLED — overlaps other tilers
      # gnomeExtensions.smart-tiling   # DISABLED — overlaps other tilers
      # gnomeExtensions.ollama-indicator   # DISABLED — re-enable by uncommenting (Ollama status indicator)
      # gnomeExtensions.simple-tiling   # DISABLED — overlaps other tilers
      gnomeExtensions.warp-toggle
      gnomeExtensions.resource-monitor
      # Super alone opens the app grid; enabled from users/mj/gnome.nix.
      gnomeExtensions.start-overlay-in-application-view
      # The identity banner beside the logo in the top bar, as the eww bars
      # and Plasma's launcher show it; enabled from users/mj/gnome.nix.
      (import ../../pkgs { inherit pkgs; }).steelbore-gnome-banner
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
