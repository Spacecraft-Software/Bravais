# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: GNOME Shell keybindings (Super alone,
# Super+D search, and the keys every Bravais session shares —
# docs/keybindings.md)
{
  config,
  lib,
  pkgs,
  unstablePkgs,
  steelborePalette,
  paperwmSrc,
  resourceMonitorSrc,
  ...
}:

let
  tiling = import ../../lib/tiling.nix;
  # Super alone opens the app grid instead of the window overview. GNOME has
  # no setting for this: mutter's `overlay-key` only names the key, and the
  # shell always answers it with Overview.toggle(). This extension replaces
  # toggle() so a closed overview opens straight into the app grid
  # (showApps()); an open one still closes. The same path serves the
  # Activities button and the hot corner, so they open the grid too.
  # Super+D (FocusSearch) calls show(), not toggle(), so it is unaffected.
  # The hot corner is put back on the window overview by
  # pkgs/steelbore-gnome-overview, as every other session's corner.
  # Installed by modules/desktops/gnome.nix.
  appGridUuid = pkgs.gnomeExtensions.start-overlay-in-application-view.extensionUuid;
  # The identity banner (logo + "STEELBORE OS") right of
  # Activities — pkgs/steelbore-gnome-banner, installed by
  # modules/desktops/gnome.nix.
  bannerUuid = (import ../../pkgs { inherit pkgs; }).steelbore-gnome-banner.extensionUuid;
  overviewUuid = (import ../../pkgs { inherit pkgs; }).steelbore-gnome-overview.extensionUuid;
  # The tiler in use: Pop Shell, COSMIC's ancestor, which tiles the way
  # COSMIC, Plasma, Margo and LeftWM do (each new window splits the focused
  # one). Installed by modules/desktops/gnome.nix.
  popShellUuid = pkgs.gnomeExtensions.pop-shell.extensionUuid;
  # O-Tiling (from nixpkgs-unstable, the only channel that packages it) and
  # PaperWM (Niri's scrolling model, built from its GitHub release,
  # pkgs/paperwm; the tiler until 2026-12-18, docs/tiling-scrolling.md) stay
  # installed but switched off. Their settings below are kept, so turning
  # either back on in Extension Manager finds its keys off the shared ones.
  tilingUuid = unstablePkgs.gnomeExtensions.o-tiling.extensionUuid;
  inTree = import ../../pkgs {
    inherit pkgs;
    paperwm = paperwmSrc;
    resource-monitor = resourceMonitorSrc;
  };
  inherit (inTree) paperwm;
  paperwmUuid = paperwm.extensionUuid;
  # The drop-down terminal (Super+`): the Quake Terminal extension
  # (modules/desktops/dropdown-terminal.nix) drops the WezTerm window
  # started by its desktop entry (users/mj/terminals.nix) from the top edge.
  dropdown = import ../../lib/dropdown-terminal.nix;
  quakeUuid = pkgs.gnomeExtensions.quake-terminal.extensionUuid;
  # A Pop Shell or PaperWM key list. `none` clears an action whose default sits on a
  # shared key; GNOME, Pop Shell and PaperWM read `as` for every binding.
  keys = list: if list == [ ] then lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string else list;
  # Tray, clipboard history, workspace buttons, the ISO clock and the cpu/ram
  # monitor (modules/desktops/gnome.nix).
  parityUuids = map (e: e.extensionUuid) (
    (with pkgs.gnomeExtensions; [
      appindicator
      clipboard-indicator
      space-bar
      panel-date-format
    ])
    ++ [ inTree.gnome-resource-monitor ]
  );

  # Super+Return → terminal, as Mod+Return under Niri, LeftWM and Margo. A
  # custom shortcut lives at its own dconf path, which GNOME finds only
  # through the `custom-keybindings` list — appended below, like the
  # extension, so shortcuts made in Settings survive.
  customPath = name: "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/${name}/";
  terminalPath = customPath "steelbore-terminal";
  # Super+Shift+U → keyring rescue and Super+Shift+/ → Settings' keyboard
  # page (where Shortcuts are), matching Mod+Shift+U and the cheat-sheet key
  # under Niri, LeftWM and Margo. GNOME binds neither by default.
  keyringPath = customPath "steelbore-keyring";
  shortcutsPath = customPath "steelbore-shortcuts";
  # Super+Ctrl+A → wiremix and Super+Ctrl+B → bluetui, both in WezTerm, the
  # audio and Bluetooth TUIs every session opens with these keys. GNOME
  # binds neither. Super+A stays the app grid (toggle-application-view
  # below), the key every session now uses for it.
  wiremixPath = customPath "steelbore-wiremix";
  bluetuiPath = customPath "steelbore-bluetui";
  # Super+Shift+A → Settings' Sound page, GNOME's own mixer (devices, and
  # Volume Levels per application), where the WMs open pavucontrol. GNOME
  # ships no separate mixer application, and binds nothing to the key.
  soundPath = customPath "steelbore-sound";
  # Super+Shift+B → Settings' Bluetooth page, where the WMs open
  # overskride. Unbound in stock GNOME.
  bluetoothPath = customPath "steelbore-bluetooth";
  # Super+Ctrl+T → touchpad off / on (steelbore-touchpad-toggle: the kernel's
  # `inhibited` flag, so it works below GNOME's own touchpad setting and
  # Settings keeps showing the touchpad as on). Unbound in stock GNOME; Pop
  # Shell has no Super+Ctrl+T.
  touchpadPath = customPath "steelbore-touchpad-toggle";
  # F11, the ThinkPad's keyboard key (XF86KbdLightOnOff) → Settings' Keyboard
  # page, as in every session. gsd's own toggle for that key is cleared below
  # (the backlight is Fn+Space, in the firmware). F12, the star key
  # (XF86Favorites) → the saved browser; Shift+F12 picks it in rofi
  # (steelbore-browser). GNOME binds nothing to XF86Favorites.
  keyboardPagePath = customPath "steelbore-keyboard-settings";
  browserPath = customPath "steelbore-browser";
  browserPickPath = customPath "steelbore-browser-pick";

  dconf = lib.getExe pkgs.dconf;

  # Resource Monitor's colour rule for a threshold and a palette role:
  # "<threshold> <r> <g> <b>" with each channel from 0 to 1.
  usageRule =
    threshold: hex:
    let
      c = steelborePalette.convert.channels hex;
      unit = n: toString (n / 255.0);
    in
    "${toString threshold} ${unit c.r} ${unit c.g} ${unit c.b}";
  usageColors = [
    (usageRule 75 steelborePalette.warning)
    (usageRule 90 steelborePalette.error)
  ];

  digits = lib.range 1 9;
  perDigit = f: lib.listToAttrs (map f digits);

  # GNOME 47+ takes its accent only as a named preset, never a colour. Pick
  # the preset nearest the active palette's `accent` role, so a palette
  # switch moves GNOME with it (Steelbore Modern's #FF5E00 → orange). The
  # hexes are libadwaita's preset accent backgrounds; distance is plain
  # squared RGB, enough to tell nine well-separated hues apart.
  gnomeAccent =
    let
      ch = steelborePalette.convert.channels;
      dist =
        a: b:
        let
          x = ch a;
          y = ch b;
          sq = n: n * n;
        in
        sq (x.r - y.r) + sq (x.g - y.g) + sq (x.b - y.b);
      presets = {
        blue = "#3584e4";
        teal = "#2190a4";
        green = "#3a944a";
        yellow = "#c88800";
        orange = "#ed5b00";
        red = "#e62d42";
        pink = "#d56199";
        purple = "#9141ac";
        slate = "#6f8396";
      };
      ranked = lib.sortOn (n: dist steelborePalette.accent presets.${n}) (lib.attrNames presets);
    in
    builtins.head ranked;

  # PaperWM's catch-all window rule: a new window opens half the screen wide,
  # as Niri's default-column-width { proportion 0.5; }. JSON, as PaperWM's
  # Winprops pane writes it.
  paperwmDefaultWinprop = builtins.toJSON {
    wm_class = "*";
    preferredWidth = "${toString (builtins.floor (tiling.columnProportion * 100))}%";
  };
  # PaperWM keeps the drop-down terminal out of the tiling strip, in its
  # scratch (floating) layer, where the Quake Terminal extension places it.
  paperwmDropdownWinprop = builtins.toJSON {
    wm_class = dropdown.appId;
    scratch_layer = true;
  };

  # Pop Shell's focus hint: the palette's `focus` role, as Niri's focus
  # ring and Margo's focused border. Pop Shell reads a CSS rgba() string.
  popShellHint =
    let
      c = steelborePalette.convert.channels steelborePalette.focus;
    in
    "rgba(${toString c.r}, ${toString c.g}, ${toString c.b}, 1)";
  # Pop Shell counts gaps in units of 4 logical pixels (it multiplies the
  # setting by 4 and the scale factor), so the shared gap is divided here.
  popShellGap =
    assert lib.assertMsg (
      lib.mod tiling.gap 4 == 0
    ) "lib/tiling.nix: gap must be a multiple of 4 for Pop Shell";
    tiling.gap / 4;
  # Pop Shell's float rule for the drop-down terminal, which the Quake
  # Terminal extension places at the top edge. Pop Shell matches `class` as a
  # case-insensitive regular expression against WM_CLASS.
  popShellDropdownClass = "^${lib.escapeRegex dropdown.appId}$";

  # Appends ITEM to the string-list key KEY unless it is already there,
  # leaving every other entry alone.
  appendToList = key: item: ''
    stbList=$(${dconf} read "${key}" || true)
    case "$stbList" in
      *"'${item}'"*) ;;
      "" | "@as []" | "[]")
        run $stbDbus ${dconf} write "${key}" "['${item}']" ;;
      *)
        run $stbDbus ${dconf} write "${key}" "''${stbList%]}, '${item}']" ;;
    esac
  '';

  # Removes ITEM from the string-list key KEY if it is there, leaving every
  # other entry alone. Literal (quoted) bash patterns, so the dots and `@` in
  # an extension UUID need no escaping.
  removeFromList = key: item: ''
    stbList=$(${dconf} read "${key}" || true)
    case "$stbList" in
      *"'${item}'"*)
        stbList=''${stbList//", '${item}'"/}
        stbList=''${stbList//"'${item}', "/}
        stbList=''${stbList//"'${item}'"/}
        [ "$stbList" = "[]" ] && stbList="@as []"
        run $stbDbus ${dconf} write "${key}" "$stbList" ;;
    esac
  '';

  # Turns an extension on: listed in `enabled-extensions` AND absent from
  # `disabled-extensions`. Switching one off in Extension Manager records it
  # in the second list, which GNOME lets override the first — appending alone
  # left it off for good.
  enableExtension = uuid: ''
    ${appendToList "/org/gnome/shell/enabled-extensions" uuid}
    ${removeFromList "/org/gnome/shell/disabled-extensions" uuid}
  '';

  # The reverse: off for good, whatever Extension Manager last recorded.
  disableExtension = uuid: ''
    ${removeFromList "/org/gnome/shell/enabled-extensions" uuid}
    ${appendToList "/org/gnome/shell/disabled-extensions" uuid}
  '';
in
{
  # PaperWM draws its selection border as this element's background: the
  # palette's `foreground` role, as Niri's active focus ring.
  # `force`: PaperWM writes its own template here when the file is missing,
  # and a real file in the way fails the whole Home Manager activation
  # (constraint #30).
  xdg.configFile."paperwm/user.css".force = true;
  xdg.configFile."paperwm/user.css".text = ''
    .paperwm-selection {
      background-color: ${steelborePalette.focus};
    }
  '';

  dconf.settings = {
    # The bar, as every session draws it (docs/keybindings.md, "Bars"): the
    # clock in ISO 8601 with seconds, and the monitors cpu, ram and network.
    # GNOME's clock ticks once a minute unless clock-show-seconds is on, and
    # panel-date-format redraws on that tick, so the seconds need both.
    "org/gnome/desktop/interface".clock-show-seconds = true;
    # Focus follows the pointer, as on Margo, LeftWM (`focus_behaviour:
    # Sloppy`) and the other window managers: a window takes focus when the
    # pointer enters it, without being raised, and keeps it over the desktop
    # ("sloppy", where "mouse" would drop it). Mutter otherwise waits for
    # the pointer to stop before moving focus; Margo moves it at once.
    "org/gnome/desktop/wm/preferences" = {
      focus-mode = "sloppy";
      auto-raise = false;
    };
    # auto-maximize off: Mutter otherwise maximizes any window that opens
    # nearly as large as the screen, which every browser and Electron app
    # restoring its last size does. COSMIC, Niri, Margo and Plasma revert
    # open-time maximizing too (their unmax reverters, Margo's window rule).
    "org/gnome/mutter" = {
      focus-change-on-pointer-rest = false;
      auto-maximize = false;
    };
    "org/gnome/shell/extensions/panel-date-format".format = "%Y-%m-%d %H:%M:%S";
    # Resource Monitor shows cpu, ram and the wired and wireless network
    # rates, as the other bars do. Stated rather than left unset because
    # dconf keeps a written value, so only an explicit `true` restores the
    # network readings an earlier rebuild switched off. Disk activity and
    # disk space are off: no other bar shows them. The battery is GNOME's
    # own, in the system menu at the end.
    "org/gnome/shell/extensions/resource-monitor" = {
      cpustatus = true;
      ramstatus = true;
      netethstatus = true;
      netwlanstatus = true;
      diskstatsstatus = false;
      diskspacestatus = false;
    }
    # Threshold colours at the bars' thresholds (users/mj/eww.nix, and
    # KVitals in users/mj/plasma.nix): `warning` from 75%, `error` from 90%,
    # the default colour below. Each rule is "<threshold> <r> <g> <b>",
    # channels 0–1, matched from the highest threshold down. Set on every
    # percentage metric, so swap and the GPU match too if switched on.
    // lib.genAttrs [ "cpucolors" "ramcolors" "swapcolors" "gpucolors" ] (_: usageColors);

    "org/gnome/settings-daemon/plugins/media-keys" = {
      # ── Super+D → search, as Mod+D is the launcher everywhere else. This is
      # Settings › Keyboard › Shortcuts › Launchers › Search:
      # gnome-settings-daemon opens the overview with the search entry
      # focused. Unbound by default (only the XF86Search key is), and nothing
      # else in GNOME 50 claims Super+D (show-desktop is unbound).
      search = [ "<Super>d" ];
      # Lock: Super+L (stock), the key every session shares.
      screensaver = [ "<Super>l" ];
      # The logout dialog: Ctrl+Alt+Del (stock) and Super+Shift+E, the key
      # that exits the session everywhere else.
      logout = [
        "<Control><Alt>Delete"
        "<Super><Shift>e"
      ];
      # XF86KbdLightOnOff (F11) is the keyboard settings key (keyboardPagePath),
      # so gsd's stock keyboard-backlight toggle gives it up; the "-static"
      # copy is the hidden default gsd also grabs.
      keyboard-brightness-toggle = keys [ ];
      keyboard-brightness-toggle-static = keys [ ];
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" terminalPath)} = {
      name = "Terminal (WezTerm)";
      command = "wezterm start";
      binding = "<Super>Return";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" keyringPath)} = {
      name = "Unlock the Keyring (rescue)";
      command = "steelbore-keyring-unlock";
      binding = "<Super><Shift>u";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" shortcutsPath)} = {
      name = "Keyboard Shortcuts";
      command = "gnome-control-center keyboard";
      binding = "<Super><Shift>slash";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" wiremixPath)} = {
      name = "Audio Mixer (wiremix)";
      command = "wezterm start -- wiremix";
      binding = "<Super><Control>a";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" bluetuiPath)} = {
      name = "Bluetooth (bluetui)";
      command = "wezterm start -- bluetui";
      binding = "<Super><Control>b";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" soundPath)} = {
      name = "Sound Settings";
      command = "gnome-control-center sound";
      binding = "<Super><Shift>a";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" touchpadPath)} = {
      name = "Toggle the Touchpad";
      command = "steelbore-touchpad-toggle toggle";
      binding = "<Super><Control>t";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" keyboardPagePath)} = {
      name = "Keyboard Settings";
      command = "gnome-control-center keyboard";
      binding = "XF86KbdLightOnOff";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" browserPath)} = {
      name = "Open the Browser";
      command = "steelbore-browser open";
      binding = "XF86Favorites";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" browserPickPath)} = {
      name = "Choose the Browser";
      command = "steelbore-browser pick";
      binding = "<Shift>XF86Favorites";
    };

    ${lib.removePrefix "/" (lib.removeSuffix "/" bluetoothPath)} = {
      name = "Bluetooth Settings";
      command = "gnome-control-center bluetooth";
      binding = "<Super><Shift>b";
    };

    # ── Pop Shell, tiled like COSMIC, on the shared keys (docs/keybindings.md) ──
    # Every new window is tiled, splitting the focused one along its longer
    # side, as COSMIC's auto-tiler (which grew out of this extension) does.
    # Gaps are the shared gap (lib/tiling.nix, in Pop Shell's 4 px units:
    # popShellGap), inside and at the edge; the
    # focused window gets a border in the palette's `focus` role.
    "org/gnome/shell/extensions/pop-shell" = {
      tile-by-default = true;
      gap-inner = lib.hm.gvariant.mkUint32 popShellGap;
      gap-outer = lib.hm.gvariant.mkUint32 popShellGap;
      smart-gaps = false;
      active-hint = true;
      hint-color-rgba = popShellHint;
      # The pointer follows keyboard focus (stated, though it is the
      # default): under sloppy focus a pointer left behind would hand focus
      # back to the window under it, and it keeps a new popup focused, as
      # LeftWM's pointer warp does.
      mouse-cursor-follows-active-window = true;
      # Focus: Super+arrows and Super+Alt+H/J/K/L. Plain Super+H/J/K/L give
      # way to GNOME's minimize and the shared Super+L lock.
      focus-left = keys [
        "<Super>Left"
        "<Super><Alt>h"
      ];
      focus-down = keys [
        "<Super>Down"
        "<Super><Alt>j"
      ];
      focus-up = keys [
        "<Super>Up"
        "<Super><Alt>k"
      ];
      focus-right = keys [
        "<Super>Right"
        "<Super><Alt>l"
      ];
      # Move: Super+Shift+arrows and Super+Shift+H/J/K/L, the global move,
      # which Pop Shell ships unbound. Its own Super+Shift+arrows (window to
      # the next workspace or monitor) give them up; the monitor move keeps
      # Super+Ctrl+Shift+arrows.
      tile-move-left-global = keys [
        "<Super><Shift>Left"
        "<Super><Shift>h"
      ];
      tile-move-down-global = keys [
        "<Super><Shift>Down"
        "<Super><Shift>j"
      ];
      tile-move-up-global = keys [
        "<Super><Shift>Up"
        "<Super><Shift>k"
      ];
      tile-move-right-global = keys [
        "<Super><Shift>Right"
        "<Super><Shift>l"
      ];
      pop-workspace-up = keys [ ];
      pop-workspace-down = keys [ ];
      pop-monitor-left = keys [ "<Super><Shift><Primary>Left" ];
      pop-monitor-right = keys [ "<Super><Shift><Primary>Right" ];
      pop-monitor-up = keys [ "<Super><Shift><Primary>Up" ];
      pop-monitor-down = keys [ "<Super><Shift><Primary>Down" ];
      # Super+V toggles floating everywhere (its Super+G goes); Super+R
      # rotates the split, as on Plasma, beside Pop Shell's Super+O.
      toggle-floating = keys [ "<Super>v" ];
      tile-orientation = keys [
        "<Super>r"
        "<Super>o"
      ];
      # Super+Return is the terminal everywhere, so the adjust mode (resize
      # and swap with the arrows, Return to accept) moves to
      # Super+Shift+Return. Super+S stays GNOME's quick settings, so
      # stacking has no key; Super+/ opened pop-launcher, which Bravais does
      # not ship. Super+Y (auto-tiling on/off) stays.
      tile-enter = keys [ "<Super><Shift>Return" ];
      toggle-stacking-global = keys [ ];
      activate-launcher = keys [ ];
    };

    # Mutter's half-tiling (Super+←/→) and GNOME's maximize / unmaximize
    # (Super+Up, Super+Down) and move-to-monitor (Super+Shift+arrows) keys
    # sit on Pop Shell's focus and move keys; with both bound, whichever
    # grabbed first would win. They give way; Alt+F5 still unmaximizes.
    "org/gnome/mutter/keybindings" = {
      toggle-tiled-left = keys [ ];
      toggle-tiled-right = keys [ ];
    };

    # O-Tiling (installed by this flake, switched off) ships
    # "enter tiling mode" on Super+Return and Super+KP_Enter and
    # "toggle floating" on Super+F. Its grab wins over gnome-settings-daemon's,
    # so Super+Return never reached WezTerm and Super+F never went
    # fullscreen. Both are left with no key; its other keys stay. Writing the
    # dconf path is harmless while the extension is absent.
    "org/gnome/shell/extensions/o-tiling" = {
      tile-enter = lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string;
      toggle-floating = lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string;
    };

    # ── PaperWM (switched off since 2026-12-18), shaped like Niri ──
    # Kept so that turning PaperWM back on finds it on the shared keys
    # (docs/tiling-scrolling.md); none of it acts while it is off.
    # Geometry as Niri's layout block (users/mj/niri.nix): 8 px gaps and
    # margins, a 2 px border on the focused window, the ⅓ / ½ / ⅔ widths
    # Super+R cycles and Niri's default ⅓ / ½ / ⅔ heights, new windows half
    # the screen wide (paperwmDefaultWinprop) and to the right of the focused
    # one. The border is the palette's `focus` role, as Margo's focused
    # border (users/mj/margo.nix), coloured in xdg.configFile above.
    "org/gnome/shell/extensions/paperwm" = {
      window-gap = tiling.gap;
      horizontal-margin = tiling.gap;
      vertical-margin = tiling.gap;
      vertical-margin-bottom = tiling.gap;
      selection-border-size = 2;
      cycle-width-steps = [
        0.33333
        0.5
        0.66667
      ];
      cycle-height-steps = [
        0.33333
        0.5
        0.66667
      ];
      # Focus scrolls only as far as needed, centring a nearly full-width
      # window: Niri's center-focused-column "on-overflow". (1 is Center,
      # Margo's scroller_focus_center; 2 is Edge, which neither does.)
      default-focus-mode = 0;
      # Right of the focused window, as Niri opens a new column.
      open-window-position = 0;
      # Every workspace on the palette's canvas, as the eww bars: PaperWM's
      # own per-workspace tints otherwise colour the top bar. Only for
      # workspaces with no colour of their own; none has one now.
      workspace-colors = lib.genList (_: steelborePalette.background) 12;
      # Space Bar shows the workspaces, and Niri has no window-position bar.
      show-workspace-indicator = false;
      show-window-position-bar = false;
      # No focus-mode or open-position icons in the top bar: the bars on the
      # other sessions show neither.
      show-focus-mode-icon = false;
      show-open-position-icon = false;
    };
    # PaperWM's defaults sit on several shared keys; each such action moves
    # to the shared key for the same idea, or loses its key. Everything not
    # listed keeps PaperWM's default (Super+, / . neighbours, Super+T take
    # window, Super+Home/End first/last, Super+Backspace close, Super+Escape
    # scratch, Super+Tab live switcher, the 3-finger strip swipe — which is
    # Niri's gesture too).
    "org/gnome/shell/extensions/paperwm/keybindings" = {
      # Super+Return is the terminal everywhere; Super+N is GNOME's focus
      # notification. Opening another window of the app has no shared key.
      new-window = keys [ ];
      # Super+F fullscreen, Super+Shift+F maximize — for PaperWM the full-
      # width column, as Niri's Mod+Shift+F maximizes the column.
      paper-toggle-fullscreen = keys [ "<Super>f" ];
      toggle-maximize-width = keys [ "<Super><Shift>f" ];
      # Super+V toggles floating everywhere: here, moving the focused window
      # into or out of the scratch (floating) layer — `toggle-scratch`, not
      # `toggle-scratch-window`, which only shows the most recent scratch
      # window and keeps its Super+Escape. Its Super+V centre-vertically goes.
      toggle-scratch = keys [
        "<Super>v"
        "<Super><Ctrl>Escape"
      ];
      center-vertically = keys [ ];
      # Focus: Super+arrows (PaperWM's own) and Super+Alt+H/J/K/L.
      switch-left = keys [
        "<Super>Left"
        "<Super><Alt>h"
      ];
      switch-right = keys [
        "<Super>Right"
        "<Super><Alt>l"
      ];
      switch-up = keys [
        "<Super>Up"
        "<Super><Alt>k"
      ];
      switch-down = keys [
        "<Super>Down"
        "<Super><Alt>j"
      ];
      # Move: Super+Shift+arrows and Super+Shift+H/J/K/L, which PaperWM gave
      # to "focus the next monitor"; its Super+Ctrl+Left/Right move goes too,
      # since Super+Ctrl+←/→ switches workspace everywhere.
      move-left = keys [
        "<Super><Shift>Left"
        "<Super><Shift>h"
        "<Super><Ctrl>comma"
        "<Super><Shift>comma"
      ];
      move-right = keys [
        "<Super><Shift>Right"
        "<Super><Shift>l"
        "<Super><Ctrl>period"
        "<Super><Shift>period"
      ];
      move-up = keys [
        "<Super><Shift>Up"
        "<Super><Shift>k"
        "<Super><Ctrl>Up"
      ];
      move-down = keys [
        "<Super><Shift>Down"
        "<Super><Shift>j"
        "<Super><Ctrl>Down"
      ];
      switch-monitor-left = keys [ ];
      switch-monitor-right = keys [ ];
      switch-monitor-above = keys [ ];
      switch-monitor-below = keys [ ];
      # Its swap-monitor keys sit on Super+Alt+arrows, its move-space-monitor
      # keys on Ctrl+Alt+Shift+arrows and its scratch switcher on
      # Ctrl+Alt+Tab — accelerators of GNOME's workspace switching (which
      # the mouse side buttons drive), move-to-workspace and panel cycling,
      # each of which PaperWM would drop whole.
      swap-monitor-left = keys [ ];
      swap-monitor-right = keys [ ];
      swap-monitor-above = keys [ ];
      swap-monitor-below = keys [ ];
      move-space-monitor-left = keys [ ];
      move-space-monitor-right = keys [ ];
      move-space-monitor-above = keys [ ];
      move-space-monitor-below = keys [ ];
      live-alt-tab-scratch = keys [ ];
      live-alt-tab-scratch-backward = keys [ ];
      # Super+Shift+Escape is mutter's cancel-input-capture — the way out of
      # a remote-desktop input capture — which must keep working.
      toggle-scratch-layer = keys [ ];
      # Workspace switching stays GNOME's own (org/gnome/desktop/wm below):
      # PaperWM drops a whole GNOME key when any of its accelerators
      # collides, so binding Super+PgUp/PgDn or Super+Ctrl+←/→ here would
      # also kill Super+Alt+←/→, Ctrl+Alt+←/→ and the mouse side buttons.
      # GNOME's keys move between the same workspaces PaperWM uses.
      switch-up-workspace = keys [ ];
      switch-down-workspace = keys [ ];
      # Super+Home / Super+End are GNOME's first / last workspace (and
      # Super+Home is on the same key as Super+1); PaperWM's first / last
      # window gives them up.
      switch-first = keys [ ];
      switch-last = keys [ ];
      # Alt+Tab / Super+Tab stay GNOME's app switcher and Alt+` its
      # switch-windows-of-an-app (Super+` is the drop-down terminal), as
      # docs/keybindings.md keeps them.
      live-alt-tab = keys [ ];
      live-alt-tab-backward = keys [ ];
      previous-workspace = keys [ ];
      previous-workspace-backward = keys [ ];
      # Niri's Mod+Minus / Mod+Equal widths and Mod+[ / Mod+] consume /
      # expel (PaperWM's slurp / barf); its drift keys give the brackets up.
      resize-w-inc = keys [
        "<Super>plus"
        "<Super>equal"
      ];
      slurp-in = keys [
        "<Super>i"
        "<Super>bracketleft"
      ];
      barf-out = keys [
        "<Super>o"
        "<Super>bracketright"
      ];
      drift-left = keys [ ];
      drift-right = keys [ ];
      # Super+Shift+C is Caffeine and Super+Ctrl+B bluetui in every session.
      switch-focus-mode = keys [ ];
      toggle-top-and-position-bar = keys [ ];
    };

    # Space Bar's own keys collide with GNOME's: on stable (v37) it binds
    # Super+N (GNOME's focus-active-notification) to "first empty
    # workspace", Super+` (now the drop-down terminal) to "previous
    # workspace", and Super+1…0, which the workspace keys below already own
    # (and its version pops the Overview on an empty workspace). Clear the
    # two and turn the digit set off; the buttons and their clicks stay.
    "org/gnome/shell/extensions/space-bar/shortcuts" = {
      enable-activate-workspace-shortcuts = false;
      activate-empty-key = lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string;
      activate-previous-key = lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string;
    };

    # GNOME's own accent (shell toggles, switches, focus outlines): the
    # preset nearest the palette's accent (gnomeAccent above).
    "org/gnome/desktop/interface".accent-color = gnomeAccent;

    # Clipboard history pops up on Super+Ctrl+V, as Plasma's Klipper does
    # (Meta+Ctrl+V); the extension's own Ctrl+F9 stays beside it.
    "org/gnome/shell/extensions/clipboard-indicator" = {
      toggle-menu = [
        "<Super><Control>v"
        "<Control>F9"
      ];
    };

    # The drop-down terminal: Super+`, as in every session. The
    # extension starts the desktop entry's command and toggles the window it
    # opens: the full width and top half of the screen under the pointer,
    # above other windows. It stays down when focus moves away, as in the
    # other sessions. GNOME binds nothing else to the key once
    # switch-group gives up Super+` (below).
    "org/gnome/shell/extensions/quake-terminal" = {
      terminal-id = "${dropdown.appId}.desktop";
      terminal-shortcut = [ "<Super>grave" ];
      vertical-size = dropdown.heightPercent;
      horizontal-size = 100;
      render-on-current-monitor = true;
      always-on-top = true;
      auto-hide-window = false;
    };

    # Caffeine: Super+Shift+C, as in every other session. The extension ships
    # the key unbound.
    "org/gnome/shell/extensions/caffeine" = {
      toggle-shortcut = [ "<Super><Shift>c" ];
    };

    # Super+1-9 switches workspace, as in every other session. GNOME gives
    # that key to "open the Nth dock app"; those are left with no key (the
    # dock itself still works by mouse). Super+Ctrl+1-9 ("new window of the
    # Nth dock app") stays. Workspaces are dynamic, so a number past the last
    # workspace does nothing.
    "org/gnome/shell/keybindings" =
      perDigit (n: {
        name = "switch-to-application-${toString n}";
        value = lib.hm.gvariant.mkEmptyArray lib.hm.gvariant.type.string;
      })
      // {
        # Super+V is Pop Shell's toggle floating, the shared key; the
        # notification list keeps its other stock key.
        toggle-message-tray = [ "<Super>m" ];
        # Super+Print captures the focused window, as under Niri and Plasma;
        # Alt+Print (stock) still does.
        screenshot-window = [
          "<Alt>Print"
          "<Super>Print"
        ];
        # Super+A (stock) and Super+Shift+D open the app grid, as they
        # open the app menu in every other session; Super alone (the
        # extension above) still does. Nothing in GNOME 50 claims
        # Super+Shift+D.
        toggle-application-view = [
          "<Super>a"
          "<Super><Shift>d"
        ];
      };

    "org/gnome/desktop/wm/keybindings" =
      perDigit (
        n:
        let
          i = toString n;
        in
        {
          name = "switch-to-workspace-${i}";
          # Super+Home stays on workspace 1 (stock).
          value = lib.optional (n == 1) "<Super>Home" ++ [ "<Super>${i}" ];
        }
      )
      // perDigit (
        n:
        let
          i = toString n;
        in
        {
          name = "move-to-workspace-${i}";
          value = lib.optional (n == 1) "<Super><Shift>Home" ++ [ "<Super><Shift>${i}" ];
        }
      )
      // {
        # Super+` (Above_Tab, the key left of 1) is the drop-down terminal,
        # so switching between an application's windows keeps only its
        # stock Alt+` (and Alt+Shift+` backward).
        switch-group = [ "<Alt>Above_Tab" ];
        switch-group-backward = [ "<Shift><Alt>Above_Tab" ];
        # Super+Q closes, Alt+F4 still does. Super+F toggles fullscreen
        # (unbound in stock GNOME).
        close = [
          "<Super>q"
          "<Alt>F4"
        ];
        toggle-fullscreen = [ "<Super>f" ];
        # Super+Shift+F maximizes, beside the stock Alt+F10. Super+Up is
        # Pop Shell's focus-up, so it leaves this key and `maximize`, and
        # Super+Down leaves `unmaximize` (Alt+F5 stays).
        toggle-maximized = [
          "<Alt>F10"
          "<Super><Shift>f"
        ];
        maximize = keys [ ];
        unmaximize = [ "<Alt>F5" ];
        # Super+Shift+arrows move a window within the tiling (Pop Shell).
        move-to-monitor-left = keys [ ];
        move-to-monitor-right = keys [ ];
        move-to-monitor-up = keys [ ];
        move-to-monitor-down = keys [ ];

        # ── Accept the combo the side-button remap emits ───────────────────
        # modules/desktops/mouse-workspace-nav.nix turns BTN_SIDE/BTN_EXTRA
        # into Super+Ctrl+Left/Right. Plasma and COSMIC already bind exactly
        # that for this action out of the box; GNOME does not, so it is added
        # here ALONGSIDE the stock accelerators rather than replacing them —
        # these keys are lists, so every stock entry (gsettings-desktop-schemas
        # 50) is restated before the addition.
        switch-to-workspace-left = [
          "<Super>Page_Up"
          "<Super>KP_Prior"
          "<Super><Alt>Left"
          "<Control><Alt>Left"
          "<Super><Control>Left"
        ];
        switch-to-workspace-right = [
          "<Super>Page_Down"
          "<Super>KP_Next"
          "<Super><Alt>Right"
          "<Control><Alt>Right"
          "<Super><Control>Right"
        ];
      };
  };

  # The app-grid, tiling (Pop Shell; PaperWM and O-Tiling are switched off),
  # banner, tray,
  # clipboard and workspace-bar extensions have to be listed in
  # `enabled-extensions` to load,
  # and the custom shortcuts (terminal, keyring, shortcuts page, wiremix,
  # bluetui, touchpad toggle, Sound and Bluetooth settings) in
  # `custom-keybindings`. Both lists also hold
  # what was added by hand (Extension Manager, Settings › Keyboard), so
  # neither can be a dconf.settings value (which would replace the whole
  # list): this appends the one entry each when it is missing and leaves the
  # rest alone. Turning an extension off in Extension Manager lasts until the
  # next rebuild, which also takes it back out of `disabled-extensions`. A write goes through the session bus when there is one and
  # dbus-run-session otherwise, as HM's own dconfSettings step does; a read
  # needs no bus, as dconf reads the database file directly.
  # GNOME loads an extension from ~/.local/share/gnome-shell/extensions
  # BEFORE the system copy of the same UUID, so a copy once installed from
  # extensions.gnome.org silently replaces the one this config ships: a
  # PaperWM 50.0.1 left there hid the packaged 51.0.0 on GNOME 51 ("This
  # extension is incompatible"). For the extensions Bravais itself installs,
  # a local copy is moved aside (kept, never deleted) to
  # extensions-shadowed/, where GNOME does not look.
  home.activation.gnomeUnshadowExtensions = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    stbExt="${config.xdg.dataHome}/gnome-shell/extensions"
    stbAside="${config.xdg.dataHome}/gnome-shell/extensions-shadowed"
    for stbUuid in ${
      lib.escapeShellArgs [
        popShellUuid
        paperwmUuid
        tilingUuid
        inTree.gnome-resource-monitor.extensionUuid
        bannerUuid
        overviewUuid
      ]
    }; do
      if [ -d "$stbExt/$stbUuid" ] && [ ! -L "$stbExt/$stbUuid" ]; then
        $DRY_RUN_CMD ${pkgs.coreutils}/bin/mkdir -p "$stbAside"
        $DRY_RUN_CMD ${pkgs.coreutils}/bin/mv "$stbExt/$stbUuid" \
          "$stbAside/$stbUuid.$(${pkgs.coreutils}/bin/date +%Y%m%d%H%M%S)"
        if [ -z "''${DRY_RUN_CMD:-}" ]; then
          echo "gnome: moved a local copy of $stbUuid aside; the system one loads at the next login"
        else
          echo "gnome: would move a local copy of $stbUuid aside"
        fi
      fi
    done
  '';

  # Pop Shell floats the drop-down terminal: a rule in its own
  # ~/.config/pop-shell/config.json, which also holds the exceptions added
  # in its Floating Window Exceptions dialog, so the file is never replaced:
  # the rule is appended when missing and everything else is kept.
  home.activation.popShellFloatRules = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    stbPop="${config.xdg.configHome}/pop-shell/config.json"
    stbRule=${lib.escapeShellArg (builtins.toJSON { class = popShellDropdownClass; })}
    if [ ! -s "$stbPop" ]; then
      $DRY_RUN_CMD ${pkgs.coreutils}/bin/mkdir -p "$(${pkgs.coreutils}/bin/dirname "$stbPop")"
      if [ -z "''${DRY_RUN_CMD:-}" ]; then
        printf '{"float":[%s],"skiptaskbarhidden":[],"log_on_focus":false}\n' "$stbRule" > "$stbPop"
      fi
    elif ! ${lib.getExe pkgs.jaq} -e --argjson r "$stbRule" '(.float // []) | any(.[]; . == $r)' "$stbPop" >/dev/null 2>&1; then
      if stbNew=$(${lib.getExe pkgs.jaq} --argjson r "$stbRule" '.float = ((.float // []) + [$r])' "$stbPop"); then
        # Written beside the file and moved over it, so a failed write
        # (a full disk) never leaves the user's exceptions truncated.
        if [ -z "''${DRY_RUN_CMD:-}" ]; then
          printf '%s\n' "$stbNew" > "$stbPop.tmp" && ${pkgs.coreutils}/bin/mv -f "$stbPop.tmp" "$stbPop" ||
            { ${pkgs.coreutils}/bin/rm -f "$stbPop.tmp"; echo "gnome: could not update $stbPop" >&2; }
        fi
      else
        echo "gnome: $stbPop is not valid JSON; the drop-down terminal float rule was not added" >&2
      fi
    fi
    unset stbPop stbRule stbNew
  '';

  home.activation.gnomeListEntries = lib.hm.dag.entryAfter [ "dconfSettings" ] ''
    if [[ -v DBUS_SESSION_BUS_ADDRESS ]]; then
      stbDbus=""
    else
      stbDbus="${pkgs.dbus}/bin/dbus-run-session --dbus-daemon=${pkgs.dbus}/bin/dbus-daemon"
    fi
    ${enableExtension appGridUuid}
    ${enableExtension bannerUuid}
    ${enableExtension overviewUuid}
    ${enableExtension popShellUuid}
    ${disableExtension paperwmUuid}
    ${disableExtension tilingUuid}
    ${lib.concatMapStrings enableExtension parityUuids}
    ${enableExtension quakeUuid}
    # PaperWM's catch-all winprop (new windows lib/tiling.nix's share of the
    # screen wide), added only while no catch-all exists: the list also
    # holds the rules made in PaperWM's Winprops pane, so it is never
    # replaced, and a catch-all of the user's own wins. One Bravais wrote
    # (exactly this shape) is rewritten when the shared width changes.
    stbList=$(${dconf} read /org/gnome/shell/extensions/paperwm/winprops || true)
    stbItem=${lib.escapeShellArg "'${paperwmDefaultWinprop}'"}
    stbOurs='{"preferredWidth":"[0-9]*%","wm_class":"\*"}'
    if printf '%s' "$stbList" | ${lib.getExe pkgs.gnugrep} -q "'$stbOurs'" &&
      ! printf '%s' "$stbList" | ${lib.getExe pkgs.gnugrep} -qF "$stbItem"; then
      stbList=$(printf '%s' "$stbList" | ${lib.getExe pkgs.gnused} "s|'$stbOurs'|$stbItem|")
      run $stbDbus ${dconf} write /org/gnome/shell/extensions/paperwm/winprops "$stbList"
    fi
    if ! printf '%s' "$stbList" | ${lib.getExe pkgs.gnugrep} -q '"wm_class": *"\*"'; then
      case "$stbList" in
        "" | "@as []" | "[]")
          run $stbDbus ${dconf} write /org/gnome/shell/extensions/paperwm/winprops "[$stbItem]" ;;
        *)
          run $stbDbus ${dconf} write /org/gnome/shell/extensions/paperwm/winprops "''${stbList%]}, $stbItem]" ;;
      esac
    fi
    # The drop-down terminal's winprop, added the same way when it is missing.
    stbList=$(${dconf} read /org/gnome/shell/extensions/paperwm/winprops || true)
    stbItem=${lib.escapeShellArg "'${paperwmDropdownWinprop}'"}
    if ! printf '%s' "$stbList" | ${lib.getExe pkgs.gnugrep} -qF '"wm_class":"${dropdown.appId}"'; then
      case "$stbList" in
        "" | "@as []" | "[]")
          run $stbDbus ${dconf} write /org/gnome/shell/extensions/paperwm/winprops "[$stbItem]" ;;
        *)
          run $stbDbus ${dconf} write /org/gnome/shell/extensions/paperwm/winprops "''${stbList%]}, $stbItem]" ;;
      esac
    fi
    unset stbItem
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" terminalPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" keyringPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" shortcutsPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" wiremixPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" bluetuiPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" touchpadPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" soundPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" bluetoothPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" keyboardPagePath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" browserPath}
    ${appendToList "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings" browserPickPath}
    unset stbDbus stbList
  '';
}
