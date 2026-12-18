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
  # The top-left hot corner (pkgs/steelbore-cosmic-hotcorner).
  hotCorner = (import ../../pkgs { inherit pkgs; }).steelbore-cosmic-hotcorner;
  # Builds the theme applications read from the Builder written below
  # (pkgs/steelbore-cosmic-theme).
  themeBuilder = (import ../../pkgs { inherit pkgs; }).steelbore-cosmic-theme;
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

  # One bar layout for every session (docs/keybindings.md, "Bars"): emblem,
  # banner and workspaces on the left, the clock in the centre, and on the
  # right the monitors, then the tray, then the rest, battery near the end.
  #
  # cosmic-panel keeps its applet lists in plugins_wings, RON as cosmic-config
  # writes it: `Some(([` on the first line, one quoted id per line, `], [`
  # between the left and right wings and `]))` (or `], []))`) to close. This
  # awk rewrites one such file. On the top panel ("panel") it moves the
  # minimon system monitor to the head of the right wing, and the clipboard
  # history applet, the Connected applet and the keyboard layout
  # (InputSources) to just after the tray (StatusArea), in that order. The
  # clipboard applet is added there when the panel lacks it and has a tray:
  # GNOME's Clipboard Indicator and Plasma's Klipper sit beside the tray too.
  # It also drops the Launcher, App Library and Workspaces buttons from the
  # top panel, as no other bar carries them: the banner already opens the
  # App Library, the launcher keeps its key (docs/keybindings.md), and the
  # top-left hot corner (steelbore-cosmic-hotcorner, below) opens the
  # overview. The workspace list (CosmicAppletWorkspaces) stays.
  # On the dock ("dock") it drops minimon and Connected, since the panel
  # already shows them, and the clipboard applet only when the panel has it
  # (`panelClip`), so a dock's only copy is never lost. Every other applet keeps its place,
  # and a file of any other shape is printed unchanged.
  wingsAwk = pkgs.writeText "steelbore-cosmic-wings.awk" ''
    BEGIN { mon = "\"io.github.cosmic_utils.minimon-applet\""
            con = "\"io.github.nwxnw.cosmic-ext-connected\""
            tray = "\"com.system76.CosmicAppletStatusArea\""
            kbd = "\"com.system76.CosmicAppletInputSources\""
            clip = "\"io.github.cosmic_utils.cosmic-ext-applet-clipboard-manager\""
            btn["\"com.system76.CosmicPanelLauncherButton\""] = 1
            btn["\"com.system76.CosmicPanelAppButton\""] = 1
            btn["\"com.system76.CosmicPanelWorkspacesButton\""] = 1 }
    { raw[NR] = $0 }
    NR == 1 { ok = ($0 == "Some(([") ; side = "L"; next }
    /^    "[^"]+",$/ { id = $0; sub(/^    /, "", id); sub(/,$/, "", id)
                     if (side == "L") L[++nl] = id; else R[++nr] = id; next }
    $0 == "], [" { side = "R"; next }
    $0 == "]))" || $0 == "], []))" { closed = 1; next }
    { ok = 0 }
    END {
      if (!ok || !closed) { for (i = 1; i <= NR; i++) print raw[i]; exit }
      hasMon = 0; hasCon = 0; hasKbd = 0
      for (i = 1; i <= nl; i++) { if (L[i] == mon) hasMon = 1; if (L[i] == con) hasCon = 1 }
      for (i = 1; i <= nr; i++) { if (R[i] == mon) hasMon = 1; if (R[i] == con) hasCon = 1
                                  if (R[i] == kbd) hasKbd = 1 }
      hasTray = 0
      for (i = 1; i <= nr; i++) if (R[i] == tray) hasTray = 1
      # Without a tray in the right wing the layout applet stays where it is.
      moveKbd = (mode == "panel" && hasKbd && hasTray)
      print "Some((["
      # Without a tray the clipboard applet stays where it is, or absent.
      moveClip = ((mode == "panel" && hasTray) || (mode == "dock" && panelClip == 1))
      for (i = 1; i <= nl; i++) {
        if (L[i] == mon || L[i] == con || (L[i] == clip && moveClip)) continue
        if (mode == "panel" && (L[i] in btn)) continue
        print "    " L[i] ","
      }
      n = 0
      if (mode == "panel" && hasMon) out[++n] = mon
      placed = 0
      for (i = 1; i <= nr; i++) {
        if (R[i] == mon || R[i] == con || (R[i] == clip && moveClip)) continue
        if (R[i] == kbd && moveKbd) continue
        if (mode == "panel" && (R[i] in btn)) continue
        out[++n] = R[i]
        if (mode == "panel" && R[i] == tray) {
          out[++n] = clip
          if (hasCon) { out[++n] = con; placed = 1 }
          if (moveKbd) out[++n] = kbd
        }
      }
      if (mode == "panel" && hasCon && !placed) out[++n] = con
      if (n == 0) { print "], []))"; exit }
      print "], ["
      for (i = 1; i <= n; i++) print "    " out[i] ","
      print "]))"
    }
  '';

  cosmicConfig = "${config.home-manager.users.${primaryUser}.xdg.configHome}/cosmic";

  panelLayoutActivation = {
    after = [
      "writeBoundary"
      "cosmicPanelBanner"
    ];
    before = [ ];
    data = ''
      # The panel goes first: whether its rewrite holds the clipboard applet
      # decides whether the dock may drop its own.
      stbPanelClip=0
      for stbWings in panel:Panel dock:Dock; do
        stbMode=''${stbWings%%:*}
        stbFile="${cosmicConfig}/com.system76.CosmicPanel.''${stbWings#*:}/v1/plugins_wings"
        [ -f "$stbFile" ] || continue
        stbNew=$(${lib.getExe pkgs.gawk} -v mode="$stbMode" -v panelClip="$stbPanelClip" -f ${wingsAwk} "$stbFile") || continue
        if [ "$stbMode" = panel ] && printf '%s\n' "$stbNew" \
          | ${lib.getExe pkgs.gnugrep} -qF '"io.github.cosmic_utils.cosmic-ext-applet-clipboard-manager"'; then
          stbPanelClip=1
        fi
        if [ "$stbNew" != "$(${pkgs.coreutils}/bin/cat "$stbFile")" ]; then
          $DRY_RUN_CMD ${pkgs.coreutils}/bin/printf '%s\n' "$stbNew" > "$stbFile"
        fi
      done

      # The clock: ISO 8601 with seconds, as every other bar shows it.
      # format_strftime (cosmic-applets' TimeAppletConfig) overrides the
      # locale layout; a plain file rather than an xdg.configFile link so the
      # applet's own settings page can still write beside it.
      stbTime="${cosmicConfig}/com.system76.CosmicAppletTime/v1"
      $DRY_RUN_CMD ${pkgs.coreutils}/bin/mkdir -p "$stbTime"
      if [ "$(${pkgs.coreutils}/bin/cat "$stbTime/format_strftime" 2>/dev/null)" != '"%Y-%m-%d %H:%M:%S"' ]; then
        $DRY_RUN_CMD ${pkgs.coreutils}/bin/printf '%s' '"%Y-%m-%d %H:%M:%S"' > "$stbTime/format_strftime"
      fi

      # minimon on the panel reads like the other bars: CPU, then RAM, then
      # the network, left to right — the CPU and RAM icons with their
      # percentages, then the network's download and upload rates, as text
      # rather than rings and a chart. The temperature and disk readings are
      # hidden (their four *_visible switches off), not removed, so they come
      # back from the applet's settings. Only top-level fields, at four
      # spaces, are touched; colours and the rest stay the user's. minimon
      # has no thresholds of its own, so its values keep the panel's text
      # colour rather than the other bars' warning and error colours.
      stbMon="${cosmicConfig}/io.github.cosmic_utils.minimon-applet-panel/v1"
      # stbSet FILE FIELD VALUE: rewrite one top-level field, when it differs.
      stbSet() {
        [ -f "$stbMon/$1" ] || return 0
        if ${lib.getExe pkgs.gnugrep} -qE "^    $2: " "$stbMon/$1" \
          && ! ${lib.getExe pkgs.gnugrep} -qxF "    $2: $3," "$stbMon/$1"; then
          $DRY_RUN_CMD ${lib.getExe pkgs.gnused} -E -i "s/^(    $2): .*,$/\1: $3,/" "$stbMon/$1"
        fi
      }
      for stbMetric in cputemp disks1 disks2; do
        for stbSwitch in chart value label icon; do
          stbSet "$stbMetric" "''${stbSwitch}_visible" false
        done
      done
      # Icon and value, no chart and no text label. CPU as a whole
      # percentage, as the other bars print it; RAM as a percentage, not GB.
      for stbMetric in cpu memory; do
        stbSet "$stbMetric" chart_visible false
        stbSet "$stbMetric" value_visible true
        stbSet "$stbMetric" label_visible false
        stbSet "$stbMetric" icon_visible true
      done
      stbSet cpu no_decimals true
      stbSet memory percentage true
      # One combined entry, download above upload; network2 is read only
      # when the two are split.
      stbSet network1 variant Combined
      stbSet network1 chart_visible false
      stbSet network1 value_visible true
      stbSet network1 label_visible false
      # CPU, RAM and the network lead the order; the rest keep theirs after.
      stbOrder="$stbMon/content_order"
      if [ -f "$stbOrder" ]; then
        stbNewOrder=$(${lib.getExe pkgs.gawk} '
          BEGIN { lead["CpuUsage"] = 1; lead["MemoryUsage"] = 2; lead["NetworkUsage"] = 3 }
          { raw[NR] = $0 }
          /^        [A-Za-z]+,$/ { id = $0; gsub(/[ ,]/, "", id); ids[++n] = id; idx[n] = NR; next }
          END {
            for (i = 1; i <= n; i++) if (ids[i] in lead) { slot[lead[ids[i]]] = ids[i]; has[lead[ids[i]]] = 1 }
            if (n == 0) { for (i = 1; i <= NR; i++) print raw[i]; exit }
            m = 0
            for (k = 1; k <= 3; k++) if (has[k]) out[++m] = slot[k]
            for (i = 1; i <= n; i++) if (!(ids[i] in lead)) out[++m] = ids[i]
            first = idx[1]; last = idx[n]
            for (i = 1; i < first; i++) print raw[i]
            for (i = 1; i <= m; i++) print "        " out[i] ","
            for (i = last + 1; i <= NR; i++) print raw[i]
          }' "$stbOrder") || stbNewOrder=""
        if [ -n "$stbNewOrder" ] && [ "$stbNewOrder" != "$(${pkgs.coreutils}/bin/cat "$stbOrder")" ]; then
          $DRY_RUN_CMD ${pkgs.coreutils}/bin/printf '%s\n' "$stbNewOrder" > "$stbOrder"
        fi
      fi
    '';
  };

  # COSMIC keeps a Dark and a Light Builder (the Settings toggle picks one), so it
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

  cosmicGaps =
    let
      g = toString (import ../../lib/tiling.nix).gap;
    in
    "(${g}, ${g})";

  darkBuilderDir = "cosmic/com.system76.CosmicTheme.Dark.Builder/v1";
  lightBuilderDir = "cosmic/com.system76.CosmicTheme.Light.Builder/v1";
  modeDir = "cosmic/com.system76.CosmicTheme.Mode/v1";
  # RON booleans, as COSMIC Settings writes them.
  isDark = if steelborePalette.meta.polarity == "dark" then "true" else "false";
in

{
  options.steelbore.desktops.cosmic = {
    enable = lib.mkEnableOption "COSMIC Desktop Environment (Wayland)";
  };

  config = lib.mkIf config.steelbore.desktops.cosmic.enable {
    services.desktopManager.cosmic.enable = true;
    services.displayManager.cosmic-greeter.enable = false; # Use greetd

    # COSMIC's logout stops cosmic-session.target but never the
    # graphical-session.target it binds to (start-cosmic has no exit step),
    # so the target outlived the session. The next session found it active:
    # Plasma does not mind, but gnome-session's init worker aborts and GNOME
    # never starts (constraint #60). Propagate the stop. A drop-in, since the
    # unit itself ships in the cosmic-session package.
    systemd.user.targets.cosmic-session = {
      overrideStrategy = "asDropin";
      unitConfig.PropagatesStopTo = [ "graphical-session.target" ];
    };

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
    # The Bluetooth applet follows the adapter it found at login. The
    # ThinkPad's Intel adapter reloads its firmware on resume and comes back
    # as a new controller (hci0 at boot, hci1 after a suspend), so the
    # applet kept showing Bluetooth as off, its toggle dead, while bluez had
    # it on and devices connected. When bluez announces an adapter
    # (InterfacesAdded with org.bluez.Adapter1), this watcher ends the
    # applet; cosmic-panel restarts an applet that exits, and the new one
    # finds the live adapter. gdbus subscribes to the signal as a client,
    # which the system bus allows any user (a dbus-monitor would need root).
    systemd.user.services.steelbore-cosmic-bluetooth-follow = {
      description = "Restart COSMIC's Bluetooth applet when the adapter returns";
      partOf = [ "cosmic-session.target" ];
      after = [ "cosmic-session.target" ];
      wantedBy = [ "cosmic-session.target" ];
      path = [
        pkgs.glib
        pkgs.gnugrep
        pkgs.procps
        pkgs.coreutils
      ];
      script = ''
        gdbus monitor --system --dest org.bluez \
          | grep --line-buffered -F 'InterfacesAdded' \
          | grep --line-buffered -F "'org.bluez.Adapter1'" \
          | while read -r _; do
              # Let bluez finish registering the adapter first.
              sleep 2
              pkill -x -u "$(id -u)" cosmic-applet-bluetooth || true
            done
      '';
      serviceConfig = {
        Restart = "on-failure";
        RestartSec = 5;
      };
    };

    # COSMIC has no hot corner; the other sessions open their overview from
    # the top-left one. This daemon puts a transparent pixel there on every
    # output and runs cosmic-workspaces, which toggles the overview, when
    # the pointer enters it (pkgs/steelbore-cosmic-hotcorner). Super+W and
    # the overview itself are COSMIC's own.
    systemd.user.services.steelbore-cosmic-hotcorner = {
      description = "Top-left hot corner that toggles COSMIC's workspace overview";
      partOf = [ "cosmic-session.target" ];
      after = [ "cosmic-session.target" ];
      wantedBy = [ "cosmic-session.target" ];
      serviceConfig = {
        # The full path: the user manager's PATH is not the login shell's.
        ExecStart = "${lib.getExe hotCorner} -- ${lib.getExe' pkgs.cosmic-workspaces-epoch "cosmic-workspaces"}";
        Restart = "on-failure";
        RestartSec = 2;
      };
    };

    environment.systemPackages = [
      pkgs.cosmic-ext-applet-caffeine # Rust -- keep-awake panel applet
      banner # Rust -- identity banner panel applet (logo + "STEELBORE OS")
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

    # Steelbore-themed Builder overrides for cosmic-theme. palette /
    # corner_radii / spacing / active_hint / is_frosted / window_hint /
    # primary_container_bg / secondary_container_bg are intentionally left to
    # defaults — they render correctly once the top-level colors below are set.
    #
    # The Builder alone changes nothing on screen: applications read the
    # derived theme (com.system76.CosmicTheme.{Dark,Light}), which only COSMIC
    # Settings builds — cosmic-settings-daemon does it for the greeter alone.
    # `cosmicTheme` below builds it after every activation, and running COSMIC
    # applications follow the file change live. Paths are relative to
    # ~/.config (xdg.configFile): until 2026-12-07 they carried a stray
    # `.config/` prefix, so the Builder landed in ~/.config/.config/cosmic and
    # COSMIC kept whatever COSMIC Settings had last written. `force`: COSMIC
    # Settings writes these files as real files, which would otherwise fail
    # the Home Manager activation (constraint #30).
    home-manager.users.${primaryUser} = {
      home.activation.cosmicPanelBanner = panelBannerActivation;
      home.activation.cosmicPanelLayout = panelLayoutActivation;
      # Focus follows the pointer, as on GNOME (`sloppy`), Plasma, Margo and
      # LeftWM: a window takes focus as soon as the pointer enters it, with no
      # delay (cosmic-comp waits 250 ms by default; Plasma's is 0 too). A tiled
      # window is not raised; cosmic-comp 1.11 does bring a floating one to
      # the front. cosmic-comp watches its config and applies it at once.
      # Plain files, rewritten only when they differ, so the settings in
      # COSMIC Settings still work until the next activation (as is_dark
      # below); `install`, so a dry run writes nothing.
      home.activation.cosmicFocusFollowsCursor = {
        after = [ "writeBoundary" ];
        before = [ ];
        data = ''
          stbComp="${cosmicConfig}/com.system76.CosmicComp/v1"
          if [ "$(${pkgs.coreutils}/bin/cat "$stbComp/focus_follows_cursor" 2>/dev/null)" != true ]; then
            $DRY_RUN_CMD ${pkgs.coreutils}/bin/install -D -m 644 \
              ${pkgs.writeText "cosmic-focus-follows-cursor" "true"} "$stbComp/focus_follows_cursor"
          fi
          if [ "$(${pkgs.coreutils}/bin/cat "$stbComp/focus_follows_cursor_delay" 2>/dev/null)" != 0 ]; then
            $DRY_RUN_CMD ${pkgs.coreutils}/bin/install -D -m 644 \
              ${pkgs.writeText "cosmic-focus-follows-cursor-delay" "0"} "$stbComp/focus_follows_cursor_delay"
          fi
        '';
      };
      home.activation.cosmicTheme = {
        # Spelled as a DAG entry: a NixOS module has no lib.hm.
        after = [ "linkGeneration" ];
        before = [ ];
        # is_dark follows the active palette's polarity (Standard §11.6.5),
        # as GNOME's color-scheme and Plasma's colour scheme do. It is
        # written as a real file, not linked from the store, so the
        # light/dark toggle in COSMIC Settings still works until the next
        # activation; `install` replaces whatever is there, symlink or not.
        data = ''
          $DRY_RUN_CMD install -D -m 644 ${pkgs.writeText "cosmic-is-dark" isDark} \
            "''${XDG_CONFIG_HOME:-$HOME/.config}/${modeDir}/is_dark"
          $DRY_RUN_CMD ${lib.getExe themeBuilder}
        '';
      };
      xdg.configFile = lib.mapAttrs (_: file: file // { force = true; }) {
        # Dark Builder — used while is_dark is true.
        "${darkBuilderDir}/bg_color".text = bgColorDark;
        # The palette's accent role, as the light Builder and GNOME's bar
        # line use it (it was `foreground` until 2026-12-07: amber under
        # Modern, but plain white under BlackPinkPanther).
        "${darkBuilderDir}/accent".text = someRgb rgb.accent;
        "${darkBuilderDir}/success".text = someRgb rgb.success;
        "${darkBuilderDir}/warning".text = someRgb rgb.foreground;
        "${darkBuilderDir}/destructive".text = someRgb rgb.error;
        "${darkBuilderDir}/text_tint".text = someRgb rgb.foreground;
        "${darkBuilderDir}/neutral_tint".text = someRgb rgb.accent;
        # Tiling gaps, (outer, inner): the shared gap at the screen edge and
        # between windows (lib/tiling.nix). cosmic-comp splits the inner gap
        # between two neighbours, so (8, 8) is 8 px, not 16. COSMIC's
        # default is (0, 8).
        "${darkBuilderDir}/gaps".text = cosmicGaps;

        # Light Builder — used while is_dark is false. Every field is
        # the light counterpart's own role, measured against its own canvas in
        # steelbore.toml, so nothing here needs a hand-picked "on paper" shade.
        "${lightBuilderDir}/bg_color".text = bgColorLight;
        "${lightBuilderDir}/accent".text = someRgb rgbLight.accent;
        "${lightBuilderDir}/success".text = someRgb rgbLight.success;
        "${lightBuilderDir}/warning".text = someRgb rgbLight.warning;
        "${lightBuilderDir}/destructive".text = someRgb rgbLight.error;
        "${lightBuilderDir}/text_tint".text = someRgb rgbLight.foreground;
        "${lightBuilderDir}/neutral_tint".text = someRgb rgbLight.structure;
        "${lightBuilderDir}/gaps".text = cosmicGaps;

        # No time-of-day switching: the desktop stays in the active palette's
        # polarity (is_dark, written by `cosmicTheme` above), as every other
        # session does. It was "true" here, but the stray `.config/` prefix
        # kept it from ever applying; once that was fixed on 2026-12-07,
        # COSMIC turned to the Light Builder every morning. Both Builders are
        # still written, so the Settings toggle shows the counterpart.
        "${modeDir}/auto_switch".text = "false";
      };
    };
  };
}
