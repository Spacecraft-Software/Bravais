# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — KDE Plasma 6 Desktop Environment (Wayland and X11)
{
  config,
  lib,
  pkgs,
  ...
}:
let
  radioOsd = (import ../../pkgs { inherit pkgs; }).steelbore-plasma-radio-osd;
in
{
  options.steelbore.desktops.plasma = {
    enable = lib.mkEnableOption "KDE Plasma 6 Desktop Environment (Wayland)";
  };

  config = lib.mkIf config.steelbore.desktops.plasma.enable {
    # Enable Plasma 6
    services.desktopManager.plasma6.enable = true;
    services.displayManager.sddm.enable = lib.mkDefault false; # Use greetd instead
    services.displayManager.sddm.wayland.enable = lib.mkDefault false;

    # X server required for XWayland support
    services.xserver.enable = true;

    # KWin opens Kickoff on a lone Meta tap natively in both the X11 and the
    # Wayland session (constraint #55). Never add a tap remapper that sends
    # another launcher key: one tap then toggles the menu open and shut.

    # Plasma can draw Bluetooth, Wi-Fi and airplane popups but nothing in it
    # asks for them. This service does, whatever did the switching
    # (pkgs/steelbore-plasma-radio-osd, constraint #67).
    systemd.user.services.steelbore-plasma-radio-osd = {
      description = "Plasma popups for switching Bluetooth, Wi-Fi and airplane mode";
      partOf = [ "plasma-core.target" ];
      after = [ "plasma-core.target" ];
      wantedBy = [ "plasma-core.target" ];
      serviceConfig = {
        ExecStart = lib.getExe radioOsd;
        Restart = "on-failure";
        RestartSec = 5;
      };
    };

    # Portal routing — services.desktopManager.plasma6 already registers
    # xdg-desktop-portal-kde (+ -gtk). Add the explicit per-DE config so
    # multi-DE installs route interfaces deterministically when Plasma is
    # the active session, mirroring gnome.nix and cosmic.nix (plan 2.4).
    xdg.portal.config.kde = {
      default = [
        "kde"
        "gtk"
      ];
      "org.freedesktop.impl.portal.FileChooser" = [ "kde" ];
      # Sandboxed apps' secrets come from the login keyring, as in every
      # other session, never from KWallet (constraint #61).
      "org.freedesktop.impl.portal.Secret" = [ "gnome-keyring" ];
    };

    # Avoid askpass conflicts when multiple desktop modules are enabled.
    programs.ssh.askPassword = lib.mkForce "${pkgs.kdePackages.ksshaskpass}/bin/ksshaskpass";

    environment.systemPackages = with pkgs; [
      # kdePackages.plasma-browser-integration — already installed by the Plasma 6
      # module; per-browser hosts live in users/mj/browser-integration.nix
      kdePackages.kdeconnect-kde
      # The "STEELBORE OS" banner widget in the banner font, placed after
      # Kickoff by users/mj/plasma.nix (pkgs/steelbore-plasma-banner).
      (import ../../pkgs { inherit pkgs; }).steelbore-plasma-banner
      kdePackages.plasma-systemmonitor
      kdePackages.filelight
      kdePackages.kcalc
      kdePackages.ark
      kdePackages.kate
      # kdePackages.xdg-desktop-portal-kde

      # Wallet
      kdePackages.kwalletmanager # Wallet management GUI
      kdePackages.kwallet # KWallet daemon
      pinentry-qt # GPG pinentry for KDE dialogs

      # Tiling: Krohnkite is THE tiler, dwindle (Spiral) as on COSMIC
      # (users/mj/desktop-theme.nix). Karousel, the scrolling tiler from
      # 2026-12-13, stays installed but off; its keys are cleared
      # (users/mj/plasma.nix).
      kdePackages.krohnkite # KWin tiling script
      kdePackages.karousel # KWin scrolling tiling script (disabled)
    ];

    # Exclude KDE bloat
    environment.plasma6.excludePackages = with pkgs.kdePackages; [
      oxygen
      elisa
      khelpcenter
    ];
  };
}
