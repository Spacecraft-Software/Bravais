# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — COSMIC Desktop Environment (Wayland)
{
  primaryUser,
  config,
  lib,
  pkgs,
  steelborePalette,
  ...
}:

let
  # cosmic-theme stores colors as Srgba with 0.0–1.0 floats. Derived from the
  # canonical palette via lib/palette.nix `convert.srgbaFloat` — the converter
  # reproduces cosmic-settings' own eight-digit formatting, so user-facing
  # diffs stay clean and the values can never drift from the palette.
  toRgb = steelborePalette.convert.srgbaFloat;
  # The identity banner applet (pkgs/steelbore-cosmic-banner).
  banner = (import ../../pkgs { inherit pkgs; }).steelbore-cosmic-banner;
  # A Home Manager DAG entry written out: `lib.hm` exists only inside HM
  # modules, and this is a NixOS module.
  panelBannerActivation = {
    after = [ "writeBoundary" ];
    before = [ ];
    data = ''
      wings="${
        config.home-manager.users.${primaryUser}.xdg.configHome
      }/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings"
      if [ -f "$wings" ] \
        && ! ${lib.getExe pkgs.gnugrep} -qF '"${banner.appletId}"' "$wings" \
        && [ "$(${pkgs.coreutils}/bin/head -n 1 "$wings")" = 'Some(([' ]; then
        $DRY_RUN_CMD ${lib.getExe pkgs.gnused} -i '1a\    "${banner.appletId}",' "$wings"
      fi
    '';
  };

  # COSMIC switches between a Dark and a Light Builder by time of day, so it
  # needs BOTH polarities from one build. Each comes from a registered
  # palette's role tokens: the active theme for its own polarity, and its
  # Standard §11.6.2 counterpart (`meta.pair`, resolved as `counterpart`) for
  # the other. Every value — and its verified contrast — is read from
  # steelbore.toml; nothing is typed here (Standard §11.4).
  dark =
    if steelborePalette.meta.polarity == "dark" then steelborePalette else steelborePalette.counterpart;
  light =
    if steelborePalette.meta.polarity == "light" then
      steelborePalette
    else
      steelborePalette.counterpart;

  rgbOf = p: {
    background = toRgb p.background;
    foreground = toRgb p.foreground;
    accent = toRgb p.accent;
    structure = toRgb p.structure;
    success = toRgb p.success;
    warning = toRgb p.warning;
    error = toRgb p.error;
  };
  rgb = rgbOf dark;
  rgbLight = rgbOf light;

  # bg_color is the only Builder field that carries an alpha channel.
  mkBgColor =
    hex:
    let
      ch = steelborePalette.convert.srgbaChannels hex;
    in
    ''
      Some((
          red: ${ch.red},
          green: ${ch.green},
          blue: ${ch.blue},
          alpha: 1.0,
      ))'';

  bgColorDark = mkBgColor dark.background;

  bgColorLight = mkBgColor light.background;

  someRgb = body: "Some(${body})";

  darkBuilderDir = ".config/cosmic/com.system76.CosmicTheme.Dark.Builder/v1";
  lightBuilderDir = ".config/cosmic/com.system76.CosmicTheme.Light.Builder/v1";
  modeDir = ".config/cosmic/com.system76.CosmicTheme.Mode/v1";
in

{
  options.steelbore.desktops.cosmic = {
    enable = lib.mkEnableOption "COSMIC Desktop Environment (Wayland)";
  };

  config = lib.mkIf config.steelbore.desktops.cosmic.enable {
    services.desktopManager.cosmic.enable = true;
    services.displayManager.cosmic-greeter.enable = false; # Use greetd

    # NixOS's services.desktopManager.cosmic.enable already wires up
    # xdg.portal (cosmic + gtk backends), programs.dconf, cosmic-screenshot,
    # and dbus services for COSMIC. We add only the explicit per-DE portal
    # routing — without it, when GNOME and Plasma are also enabled their
    # configPackages can merge ambiguously and Screenshot/Inhibit/FileChooser
    # interfaces may resolve to the wrong backend, which is what the dbus
    # popup and PrtSc "server crash" reflect.
    xdg.portal.config.cosmic = {
      default = [
        "cosmic"
        "gtk"
      ];
      "org.freedesktop.impl.portal.Screenshot" = [ "cosmic" ];
      "org.freedesktop.impl.portal.ScreenCast" = [ "cosmic" ];
      "org.freedesktop.impl.portal.FileChooser" = [ "gtk" ];
    };

    # Caffeine for COSMIC: the clickable half. Super+Shift+C is the other
    # half — steelbore-caffeine holding a ScreenSaver inhibit (bound in
    # users/mj/desktop-theme.nix). The key cannot flip this applet, which keeps
    # its inhibit in its own process; either one keeps the machine awake. Add
    # the applet once via Settings → Desktop → Panel → Configure panel
    # applets → Caffeine.
    #
    # This applet over the `cosmic` remote's com.github.codevardhan.caffeine-
    # applet: cosmic-idle only honours org.freedesktop.ScreenSaver inhibits,
    # which is what this one takes. The Flatpak takes a logind idle:sleep lock
    # instead — that stops suspend but not cosmic-idle's screen-off and lock.
    # Upstream is archived; its known gap is that each monitor's panel holds
    # its own toggle state.
    environment.systemPackages = [
      pkgs.cosmic-ext-applet-caffeine # Rust -- keep-awake panel applet
      banner # Rust -- identity banner panel applet (logo + "STEELBORE OS :: BRAVAIS")
    ];

    # The identity banner opens the panel, as the title opens the eww bars and
    # the launcher label opens Plasma's: its applet id goes first in the left
    # wing of the top panel's plugin list. Only an id that is missing is
    # added, so every other applet the user placed (Settings → Desktop →
    # Panel) stays where it is; removing the banner there lasts until the next
    # rebuild. cosmic-panel 1.2 does not pick an applet-list change up live
    # (pop-os/cosmic-panel#674), so the banner appears at the next login, or
    # at once after `pkill cosmic-panel` (cosmic-session restarts it). The file is
    # RON as cosmic-config writes it, `Some(([` on its own first line; any
    # other shape (no config yet, an empty left wing) is left alone rather
    # than guessed at — add the applet by hand there. (Set below, inside the
    # one home-manager.users.<user> block: Nix forbids defining that dynamic
    # key twice in one attribute set.)

    # Steelbore-themed Builder overrides for cosmic-theme. cosmic-settings-daemon
    # watches these via inotify, so changes apply without logout. palette /
    # corner_radii / spacing / gaps / active_hint / is_frosted / window_hint /
    # primary_container_bg / secondary_container_bg are intentionally left to
    # defaults — they render correctly once the top-level colors below are set.
    home-manager.users.${primaryUser} = {
      home.activation.cosmicPanelBanner = panelBannerActivation;
      xdg.configFile = {
        # Dark Builder — active at night via auto_switch.
        "${darkBuilderDir}/bg_color".text = bgColorDark;
        "${darkBuilderDir}/accent".text = someRgb rgb.foreground;
        "${darkBuilderDir}/success".text = someRgb rgb.success;
        "${darkBuilderDir}/warning".text = someRgb rgb.foreground;
        "${darkBuilderDir}/destructive".text = someRgb rgb.error;
        "${darkBuilderDir}/text_tint".text = someRgb rgb.foreground;
        "${darkBuilderDir}/neutral_tint".text = someRgb rgb.accent;

        # Light Builder — active during the day via auto_switch. Every field is
        # the light counterpart's own role, measured against its own canvas in
        # steelbore.toml, so nothing here needs a hand-picked "on paper" shade.
        "${lightBuilderDir}/bg_color".text = bgColorLight;
        "${lightBuilderDir}/accent".text = someRgb rgbLight.accent;
        "${lightBuilderDir}/success".text = someRgb rgbLight.success;
        "${lightBuilderDir}/warning".text = someRgb rgbLight.warning;
        "${lightBuilderDir}/destructive".text = someRgb rgbLight.error;
        "${lightBuilderDir}/text_tint".text = someRgb rgbLight.foreground;
        "${lightBuilderDir}/neutral_tint".text = someRgb rgbLight.structure;

        # Auto-switch dark/light by time of day. We deliberately do NOT manage
        # is_dark — cosmic-settings-daemon needs to flip it on schedule, which
        # it can't do if the file is a read-only Nix store symlink.
        "${modeDir}/auto_switch".text = "true";
      };
    };
  };
}
