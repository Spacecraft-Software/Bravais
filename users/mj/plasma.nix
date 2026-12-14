# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: KDE Plasma date/time, layout and Caffeine
# shortcuts, colour scheme and splash screen
{
  config,
  lib,
  pkgs,
  steelborePalette,
  steelboreIdentity,
  themeAssets,
  # The Spacecraft-Software/Branding source (flake input), via extraSpecialArgs.
  brandingSrc,
  ...
}:

let
  kwriteconfig = lib.getExe' pkgs.kdePackages.kconfig "kwriteconfig6";
  kreadconfig = lib.getExe' pkgs.kdePackages.kconfig "kreadconfig6";
  # The banner widget (pkgs/steelbore-plasma-banner); modules/desktops/plasma.nix
  # installs it, this places it.
  bannerWidget = (import ../../pkgs { inherit pkgs; }).steelbore-plasma-banner;

  # Takes SHORTCUT off one kglobalshortcutsrc action and leaves the action's
  # other keys alone, where pinning the whole entry would also wipe a key
  # bound to it in System Settings. An entry reads "active,default,name",
  # the active keys tab-separated. An action kglobalaccel has not recorded
  # yet would come up with its stock keys, so FRESH, when given, is written
  # in that case: the stock entry minus SHORTCUT. `|| true`: grep exits 1
  # when it removes the only key, which pipefail would turn into an abort.
  dropShortcut =
    {
      group,
      key,
      shortcut,
      fresh ? null,
    }:
    let
      file = "${config.xdg.configHome}/kglobalshortcutsrc";
    in
    ''
      stbCur=$(${kreadconfig} --file "${file}" --group ${group} --key "${key}")
      if [ -z "$stbCur" ]; then
        ${lib.optionalString (fresh != null) ''
          $DRY_RUN_CMD ${kwriteconfig} --file "${file}" --group ${group} --key "${key}" \
            "$(printf '%b' '${fresh}')"
        ''}
        :
      else
        stbActive=''${stbCur%%,*}
        stbNew=$(printf '%s\n' "$stbActive" | tr '\t' '\n' \
          | { grep -vxF '${shortcut}' || true; } | paste -sd '\t' -)
        [ -n "$stbNew" ] || stbNew=none
        if [ "$stbNew" != "$stbActive" ]; then
          $DRY_RUN_CMD ${kwriteconfig} --file "${file}" --group ${group} --key "${key}" \
            "$stbNew,''${stbCur#*,}"
        fi
      fi
    '';

  # The Plasma splash, drawn like Fairing's boot splash (pkgs/steelbore-ksplash)
  # from the same role tokens as the rest of the desktop, with the logo from
  # the Branding repository.
  ksplash =
    (import ../../pkgs {
      inherit pkgs;
      branding = brandingSrc;
    }).steelbore-ksplash.override
      {
        inherit (steelborePalette)
          background
          accent
          surface
          border
          foreground
          ;
      };

  # The panel clock's own keys, from plasma-workspace v6.6.5
  # `applets/digital-clock/main.xml`, group [Appearance]:
  #
  #   use24hFormat  UInt    0 = 12-Hour, 1 = follow region, 2 = 24-Hour
  #   dateFormat    string  longDate | shortDate | isoDate | custom
  #
  # The 0/1/2 mapping is NOT in main.xml — it is the ComboBox `model` index
  # order in configAppearance.qml, so read that file rather than assuming a
  # boolean if these ever need changing. `isoDate` renders %Y-%m-%d and needs
  # no companion customDateFormat.
  use24hFormat = "2";
  dateFormat = "isoDate";
  # showSeconds: 0 = never, 1 = tooltip only, 2 = always. Seconds on, as the
  # eww, GNOME and COSMIC clocks show them.
  showSeconds = "2";
  # dateDisplayFormat: 0 = adaptive, 1 = beside the time, 2 = below it. One
  # line, like every other bar's clock.
  dateDisplayFormat = "1";

  # Every KDE colour scheme the Theme repository ships, installed under the
  # display name KDE looks schemes up by (`Steelbore Blue.colors`), so System
  # Settings › Colors lists the whole family. The active slug is written to
  # kdeglobals below; a local theme installs the family but selects nothing.
  schemeFiles = builtins.listToAttrs (
    map (sch: {
      name = "color-schemes/${sch.name}.colors";
      value.source = sch.path;
    }) themeAssets.kdeSchemes
  );

  # ═══════════════════════════════════════════════════════════════════════════
  # Caffeine: Meta+Shift+C, the same bind as Niri, LeftWM and COSMIC
  # ═══════════════════════════════════════════════════════════════════════════
  # Plasma has no shortcut for its battery applet's "Manually Block Sleep and
  # Screen Locking" toggle. The checkbox lives in the applet's own QML, and
  # neither PowerDevil nor the applet registers a global action for it. So
  # the bind runs steelbore-caffeine, which takes the same two inhibits
  # through a held kde-inhibit (modules/desktops/shared.nix). The applet's
  # popup then lists it among the applications blocking sleep; the checkbox
  # itself does not move.
  #
  # X-KDE-Shortcuts in a desktop file is how an application ships a default
  # global shortcut. kglobalacceld's detectAppsWithShortcuts() finds it, but
  # only through KApplicationTrader, i.e. among the applications/ entries, so
  # the file goes there and not under kglobalaccel/ (that directory is read
  # only for components kglobalshortcutsrc already names). NoDisplay keeps it
  # out of every menu without hiding it from that scan; NotShowIn=KDE would.
  # This is a DEFAULT, not a forced key, unlike the layout shortcut below: a
  # rebind in System Settings › Shortcuts sticks. Read at login.
  # Meta+Shift+C is unbound in stock Plasma.
  caffeineShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Toggle Caffeine (keep awake)
    Exec=steelbore-caffeine
    Icon=caffeine-cup-full
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Shift+C
  '';

  # Terminal: Meta+Return, as Mod+Return under Niri, LeftWM and Margo. Shipped
  # the same way as Caffeine above, but also pinned in kglobalshortcutsrc
  # (plasmaSharedShortcuts below): Krohnkite, the tiler before Karousel,
  # claimed Meta+Return for "Set master", and once kglobalaccel has recorded
  # this entry with no key, the desktop-file default is never applied again. Plasma's own Konsole key,
  # Ctrl+Alt+T, is left as it is.
  terminalShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Open a Terminal (WezTerm)
    Exec=wezterm start
    Icon=org.wezfurlong.wezterm
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Return
  '';

  # Keyring rescue: Meta+Shift+U, as Mod+Shift+U under Niri, LeftWM and
  # Margo (modules/desktops/shared.nix). Shipped like Caffeine above: a
  # default a rebind in System Settings keeps. Unbound in stock Plasma.
  keyringShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Unlock the Keyring (rescue)
    Exec=steelbore-keyring-unlock
    Icon=dialog-password
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Shift+U
  '';

  # Where the WMs show their key cheat-sheet (Mod+Shift+/), open System
  # Settings on its Shortcuts page. Shipped like Caffeine and also pinned in
  # plasmaSharedShortcuts, as both spellings of a shifted key: Meta+? (what
  # System Settings records) and Meta+Shift+/ -- the digits below do the
  # same. Unbound in stock Plasma.
  shortcutsPageShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Keyboard Shortcuts
    Exec=systemsettings kcm_keys
    Icon=preferences-desktop-keyboard-shortcut
    NoDisplay=true
    X-KDE-Shortcuts=Meta+?
  '';

  # Meta+Ctrl+A wiremix and Meta+Ctrl+B bluetui, both in WezTerm, as in every
  # session; Meta+Shift+A opens System Settings on its Audio page
  # (kcm_pulseaudio), Plasma's own mixer, where the WMs open pavucontrol, and
  # Meta+Shift+B its Bluetooth page (kcm_bluetooth), where they open
  # overskride. Shipped like Caffeine and also pinned in
  # plasmaSharedShortcuts, because a key kglobalaccel has already recorded
  # wins over a desktop-file default: KWin's stock "Activate Window
  # Demanding Attention" is Meta+Ctrl+A, and plasmashell's "Walk through
  # activities (Reverse)" had been given Meta+Shift+A in System Settings.
  # Meta+B stays PowerDevil's stock "Switch Power Profile".
  wiremixShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Audio Mixer (wiremix)
    Exec=wezterm start -- wiremix
    Icon=audio-volume-high
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Ctrl+A
  '';
  bluetuiShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Bluetooth (bluetui)
    Exec=wezterm start -- bluetui
    Icon=preferences-system-bluetooth
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Ctrl+B
  '';
  soundShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Audio Settings
    Exec=systemsettings kcm_pulseaudio
    Icon=audio-volume-high
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Shift+A
  '';
  bluetoothShortcut = ''
    [Desktop Entry]
    Type=Application
    Name=Bluetooth Settings
    Exec=systemsettings kcm_bluetooth
    Icon=preferences-system-bluetooth
    NoDisplay=true
    X-KDE-Shortcuts=Meta+Shift+B
  '';

  # Meta+N / Meta+Shift+N for desktops 1-9, as under Niri, LeftWM and Margo.
  # KWin ships keys for desktops 1-4 only (Meta+F1-F4 and Ctrl+F1-F4, kept
  # here); entries for desktops that do not exist are inert. A shifted digit
  # reaches kglobalaccel as its symbol, which is how System Settings records
  # it ("Meta+!"), so both spellings are listed; the symbols are the US
  # layout's.
  shiftedDigit = [
    "!"
    "@"
    "#"
    "$"
    "%"
    "^"
    "&"
    "*"
    "("
  ];
  desktopKeys = lib.concatMapStrings (
    n:
    let
      i = toString n;
      stock = lib.optionalString (n <= 4) "\\tMeta+F${i}\\tCtrl+F${i}";
      stockDefault = if n <= 4 then "Meta+F${i}\\tCtrl+F${i}" else "none";
      sym = builtins.elemAt shiftedDigit (n - 1);
    in
    ''
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Switch to Desktop ${i}" \
        "$(printf '%b' 'Meta+${i}${stock},${stockDefault},Switch to Desktop ${i}')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window to Desktop ${i}" \
        "$(printf '%b' 'Meta+${sym}\tMeta+Shift+${i},none,Window to Desktop ${i}')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group plasmashell --key "activate task manager entry ${i}" \
        "none,Meta+${i},Activate Task Manager Entry ${i}"
    ''
  ) (lib.range 1 9);

  # Karousel's keys (plasmaSharedShortcuts explains the mapping). Each is
  # "active,default,description", the default being Karousel 0.17's own, so
  # kglobalaccel's record matches what the script registers; \t separates
  # two keys. Karousel's actions live under [kwin] as karousel-<action>.
  pinKwin = key: value: ''
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
      --group kwin --key "${key}" "$(printf '%b' '${value}')"
  '';
  karouselPins = {
    "karousel-window-toggle-floating" = "Meta+V,Meta+Space,Toggle floating";
    "karousel-focus-left" = "Meta+Left\\tMeta+Alt+H,Meta+A,Move focus left";
    "karousel-focus-right" = "Meta+Right\\tMeta+Alt+L,Meta+D,Move focus right";
    "karousel-focus-up" = "Meta+Up\\tMeta+Alt+K,Meta+W,Move focus up";
    "karousel-focus-down" = "Meta+Down\\tMeta+Alt+J,Meta+S,Move focus down";
    "karousel-window-move-left" = "Meta+[,Meta+Shift+A,Move window left";
    "karousel-window-move-right" = "Meta+],Meta+Shift+D,Move window right";
    "karousel-window-move-up" = "Meta+Shift+Up\\tMeta+Shift+K,Meta+Shift+W,Move window up";
    "karousel-window-move-down" = "Meta+Shift+Down\\tMeta+Shift+J,Meta+Shift+S,Move window down";
    "karousel-column-move-left" = "Meta+Shift+Left\\tMeta+Shift+H,Meta+Ctrl+Shift+A,Move column left";
    "karousel-column-move-right" =
      "Meta+Shift+Right\\tMeta+Shift+L,Meta+Ctrl+Shift+D,Move column right";
    "karousel-column-width-increase" = "Meta+=,Meta+Ctrl++,Increase column width";
    "karousel-column-width-decrease" = "Meta+-,Meta+Ctrl+-,Decrease column width";
    "karousel-columns-width-equalize" = "none,Meta+Ctrl+X,Equalize widths of visible columns";
    "karousel-columns-squeeze-left" = "none,Meta+Ctrl+A,Squeeze left column onto the screen";
    "karousel-columns-squeeze-right" = "none,Meta+Ctrl+D,Squeeze right column onto the screen";
    # KWin's own keys that Karousel takes over.
    "Window Quick Tile Left" = "none,Meta+Left,Quick Tile Window to the Left";
    "Window Quick Tile Right" = "none,Meta+Right,Quick Tile Window to the Right";
    "Window Quick Tile Top" = "none,Meta+Up,Quick Tile Window to the Top";
    "Window Quick Tile Bottom" = "none,Meta+Down,Quick Tile Window to the Bottom";
    "view_zoom_in" = "Meta+Ctrl+=,Meta++\\tMeta+=,Zoom In";
    "view_zoom_out" = "Meta+Ctrl+-,Meta+-,Zoom Out";
  }
  # Meta+N and Meta+Shift+N switch desktops and send windows there.
  // lib.listToAttrs (
    lib.concatMap (
      n:
      let
        i = toString n;
      in
      [
        (lib.nameValuePair "karousel-focus-${i}" "none,Meta+${i},Move focus to column ${i}")
        (lib.nameValuePair "karousel-window-move-to-column-${i}" "none,Meta+Shift+${i},Move window to column ${i}")
      ]
    ) (lib.range 1 9)
  );
  # Every Krohnkite action that ever held a key, cleared (Krohnkite is
  # disabled; see plasmaSharedShortcuts).
  # Default and description are left as none and the action name: one
  # default (FocusPrev's Meta+,) would split the comma-separated value.
  krohnkiteCleared = [
    "KrohnkiteFocusNext"
    "KrohnkiteFocusPrev"
    "KrohnkiteFocusLeft"
    "KrohnkiteFocusRight"
    "KrohnkiteFocusDown"
    "KrohnkiteFocusUp"
    "KrohnkiteShiftDown"
    "KrohnkiteShiftUp"
    "KrohnkiteShiftLeft"
    "KrohnkiteShiftRight"
    "KrohnkiteGrowHeight"
    "KrohnkiteShrinkHeight"
    "KrohnkiteShrinkWidth"
    "KrohnkitegrowWidth"
    "KrohnkiteIncrease"
    "KrohnkiteDecrease"
    "KrohnkiteToggleFloat"
    "KrohnkiteFloatAll"
    "KrohnkiteNextLayout"
    "KrohnkitePreviousLayout"
    "KrohnkiteRotate"
    "KrohnkiteRotatePart"
    "KrohnkiteSetMaster"
    "KrohnkiteTileLayout"
    "KrohnkiteMonocleLayout"
  ];
  karouselKeys =
    lib.concatStrings (lib.mapAttrsToList pinKwin karouselPins)
    + lib.concatStrings (map (key: pinKwin key "none,none,${key}") krohnkiteCleared);

  # KWin ships 3- and 4-finger left/right swipes for desktops and a 4-finger
  # up/down swipe for Overview / Grid View (virtualdesktops.cpp,
  # plugins/overview), but no 3-finger Overview. This declarative script
  # adds that one gesture -- GNOME's, Margo's -- through KWin's own
  # SwipeGestureHandler; DBusCall fires the same "Overview" action Meta+W does.
  gestureScript = {
    "kwin/scripts/steelbore-gestures/metadata.json".text = builtins.toJSON {
      KPackageStructure = "KWin/Script";
      KPlugin = {
        Id = "steelbore-gestures";
        Name = "Steelbore touchpad gestures";
        Description = "3-finger swipe up opens Overview, like GNOME and Margo";
        License = "GPL-3.0-or-later";
        Version = "1.0";
      };
      X-Plasma-API = "declarativescript";
      X-Plasma-MainScript = "ui/main.qml";
    };
    "kwin/scripts/steelbore-gestures/contents/ui/main.qml".text = ''
      import QtQuick
      import org.kde.kwin

      Item {
          DBusCall {
              id: overview
              service: "org.kde.kglobalaccel"
              path: "/component/kwin"
              dbusInterface: "org.kde.kglobalaccel.Component"
              method: "invokeShortcut"
              arguments: ["Overview"]
          }
          SwipeGestureHandler {
              direction: SwipeGestureHandler.Direction.Up
              fingerCount: 3
              deviceType: SwipeGestureHandler.Device.Touchpad
              onActivated: overview.call()
          }
      }
    '';
  };

  # Browsers and Electron apps save "was maximized" and ask for it again on
  # every new window. The tiler -- Karousel since 2026-12-13, Krohnkite
  # before it -- leaves a window KWin has maximized out of the layout
  # (Karousel stops arranging it; Krohnkite filed it as NativeMaximized), so
  # such a window covered the screen instead of tiling. The history below
  # was measured under Krohnkite. KWin has no setting for this: a window rule with
  # "Apply Initially" misses a request made after the window maps, and
  # "Force" would also take the maximize key away. So, like
  # steelbore-niri-unmax and steelbore-cosmic-unmax, this script reverts a
  # maximize only in the first seconds after a window opens; one the user
  # asks for later is left alone. Verified live 2026-12-11: a window started
  # maximized reports maximizeMode 3 at windowAdded and is restored.
  #
  # The revert is deferred (Qt.callLater) until windowAdded has reached
  # every script. Run inside that signal, it could beat Krohnkite's own
  # windowAdded handler: Krohnkite then read the still-maximized mode,
  # filed the window as NativeMaximized and, having not yet connected its
  # maximizedAboutToChange listener, never heard the revert -- the window
  # was left at its restore size outside the layout until maximized and
  # restored by hand (seen 2026-12-12 with a browser opened beside two
  # tiles). It is a declarative script because plain KWin JavaScript has
  # no way to defer a call.
  #
  # The revert is a bounce -- maximize, then restore -- not a bare
  # restore. Both Krohnkite and Karousel learn a window is no longer
  # maximized only from maximizedAboutToChange, and KWin emits that only when the *requested*
  # mode changes (XdgToplevelWindow::maximize). A Chromium popup opened
  # with a position (BrowserOS's Google sign-in) maps with the restore
  # already requested but the maximize still applied: setMaximize(false)
  # is then a no-op, the client's ack lands with only maximizedChanged,
  # and Krohnkite kept the popup as NativeMaximized at its 500x762 restore
  # size, outside the layout for good (seen 2026-12-13; measured: added
  # with maximizeMode 3, restored 72 ms later with no aboutToChange).
  # Asking for maximize first makes the restore a real change, so both
  # signals fire in one call and KWin sends the client one configure.
  tiling = import ../../lib/tiling.nix;
  unmaxScript = {
    "kwin/scripts/steelbore-plasma-unmax/metadata.json".text = builtins.toJSON {
      KPackageStructure = "KWin/Script";
      KPlugin = {
        Id = "steelbore-plasma-unmax";
        Name = "Steelbore Plasma new-window placement";
        Description = "Restores windows that maximize themselves as they open and gives each new column half the screen";
        License = "GPL-3.0-or-later";
        Version = "1.4";
      };
      X-Plasma-API = "declarativescript";
      X-Plasma-MainScript = "ui/main.qml";
    };
    "kwin/scripts/steelbore-plasma-unmax/contents/ui/main.qml".text = ''
      // SPDX-License-Identifier: GPL-3.0-or-later
      // Written by Bravais (users/mj/plasma.nix). Do not edit.
      import QtQuick
      import org.kde.kwin

      Item {
          // Same grace as steelbore-niri-unmax: long enough for a browser's
          // late request, short enough that a deliberate maximize survives.
          readonly property int graceMs: 3000
          // The drop-down terminal places itself; never touch it.
          readonly property var ignored: [${builtins.toJSON (import ../../lib/dropdown-terminal.nix).appId}]
          // lib/tiling.nix: the gap Karousel is set to, and the share of the
          // screen a new column opens at.
          readonly property int gap: ${toString tiling.gap}
          readonly property real proportion: ${toString tiling.columnProportion}

          function unmaximize(w) {
              if (!w.deleted && !w.fullScreen && w.maximizeMode !== 0) {
                  // Bounce, so the restore is always a requested-mode
                  // change the tiler hears (see plasma.nix).
                  w.setMaximize(true, true);
                  w.setMaximize(false, false);
              }
          }

          // A fresh closure per call: Qt.callLater coalesces repeated calls
          // of one function, which would drop all but the last window.
          function later(w) {
              Qt.callLater(function () { unmaximize(w); });
          }

          // Karousel keeps a tiled window below the floating ones
          // (tiledKeepBelow), so keepBelow tells a column from a window it
          // floats (its window rules, dialogs). The width is Karousel's own
          // preset formula for this proportion, so Meta+R lands on the same
          // value; Karousel adopts a width set from outside as the column's.
          // Returns the width it set, or 0 when it left the window alone.
          function sizeColumn(w) {
              if (w.deleted || w.fullScreen || w.maximizeMode !== 0 || !w.keepBelow) {
                  return 0;
              }
              const desk = w.desktops.length === 1 ? w.desktops[0] : Workspace.currentDesktop;
              const area = Workspace.clientArea(KWin.PlacementArea, w.output, desk);
              const width = Math.floor((area.width - gap) * proportion - gap);
              const g = w.frameGeometry;
              w.frameGeometry = Qt.rect(g.x, g.y, width, g.height);
              return width;
          }

          function watch(w) {
              if (!w.normalWindow || ignored.indexOf(String(w.resourceClass)) !== -1) {
                  return;
              }
              const opened = Date.now();
              // Sized once, as soon as the window is not maximized: at once
              // for most, after the revert for one that opened maximized.
              let sized = w.transient || !w.resizeable;
              let target = 0;
              const sizeNow = function () { target = sizeColumn(w); };
              const sizeOnce = function () {
                  if (!sized && w.maximizeMode === 0) {
                      sized = true;
                      Qt.callLater(sizeNow);
                  }
              };
              later(w);
              sizeOnce();
              const onChange = function () {
                  if (Date.now() - opened > graceMs) {
                      w.maximizedChanged.disconnect(onChange);
                      return;
                  }
                  later(w);
                  sizeOnce();
              };
              w.maximizedChanged.connect(onChange);
              // An app that restores its saved size just after it maps
              // (Electron's window-state: OpenCode Rune came back 1904 px
              // wide, ~0.7 s after the column was sized) would otherwise
              // have Karousel adopt that width and scroll every other
              // column off screen. Within the grace, the first width change
              // that is not a drag (w.resize) is put back, once. KWin cannot
              // tell a client's own resize from Karousel's keys (Super+Equal,
              // Super+Minus, Super+R), so a key pressed in those three
              // seconds may be undone that one time; the guard then stops.
              const onGeometry = function () {
                  if (Date.now() - opened > graceMs) {
                      w.frameGeometryChanged.disconnect(onGeometry);
                      return;
                  }
                  if (target > 0 && !w.resize && w.frameGeometry.width !== target) {
                      w.frameGeometryChanged.disconnect(onGeometry);
                      Qt.callLater(sizeNow);
                  }
              };
              w.frameGeometryChanged.connect(onGeometry);
          }

          Connections {
              target: Workspace
              function onWindowAdded(w) { watch(w); }
          }
      }
    '';
  };
in
{
  xdg.dataFile =
    schemeFiles
    // gestureScript
    // unmaxScript
    // {
      "applications/steelbore-caffeine.desktop".text = caffeineShortcut;
      "applications/steelbore-terminal.desktop".text = terminalShortcut;
      "applications/steelbore-keyring.desktop".text = keyringShortcut;
      "applications/steelbore-shortcuts.desktop".text = shortcutsPageShortcut;
      "applications/steelbore-wiremix.desktop".text = wiremixShortcut;
      "applications/steelbore-bluetui.desktop".text = bluetuiShortcut;
      "applications/steelbore-sound.desktop".text = soundShortcut;
      "applications/steelbore-bluetooth.desktop".text = bluetoothShortcut;
      "plasma/look-and-feel/${ksplash.packageId}".source =
        "${ksplash}/share/plasma/look-and-feel/${ksplash.packageId}";
    };

  # ═══════════════════════════════════════════════════════════════════════════
  # Splash screen — Fairing's look (pkgs/steelbore-ksplash)
  # ═══════════════════════════════════════════════════════════════════════════
  # ksplashrc names a Look-and-Feel package by id; ours carries only the
  # splash, so choosing it here leaves the Global Theme alone. kwriteconfig6
  # rather than xdg.configFile because System Settings › Splash Screen
  # rewrites the file — same trade-off as the keys below: a choice made there
  # is reverted at the next rebuild. Read at the next Plasma login.
  home.activation.plasmaSplash = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/ksplashrc" \
      --group KSplash --key Engine KSplashQML
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/ksplashrc" \
      --group KSplash --key Theme "${ksplash.packageId}"
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Active colour scheme — the §11.6.5 polarity/palette agreement for Plasma
  # ═══════════════════════════════════════════════════════════════════════════
  # Setting the `ColorScheme=` key alone does not change a colour: Plasma
  # copies a scheme's colours into kdeglobals only when it applies the
  # scheme, and plasma-apply-colorscheme does nothing when kdeglobals already
  # names it. An activation step that wrote the name therefore left a theme
  # switch on the old palette's colours under the new name (2026-12-07,
  # Modern -> BlackPinkPanther). Applying also records `ColorSchemeHash`, the
  # SHA-1 of the scheme file, so the hash says whether the colours in
  # kdeglobals are the active scheme's: a theme switch, a changed scheme file
  # upstream, and COSMIC's settings daemon (which writes its own scheme and
  # every [Colors:*] group into the shared kdeglobals at each COSMIC login)
  # all show up as a mismatch.
  #
  # Plasma sources ~/.config/plasma-workspace/env/*.sh at the start of every
  # session, X11 and Wayland alike, before plasmashell reads the file, so the
  # scheme is (re)applied there on a mismatch. The name is cleared first so
  # plasma-apply-colorscheme does not skip it. offscreen: no display server
  # is up yet. A running session keeps its colours until the next login;
  # `QT_QPA_PLATFORM=offscreen plasma-apply-colorscheme <name>` applies one
  # live.
  xdg.configFile."plasma-workspace/env/steelbore-colorscheme.sh" =
    lib.mkIf (themeAssets.kde != null)
      {
        text = ''
          # SPDX-License-Identifier: GPL-3.0-or-later
          # Applies the Steelbore colour scheme when kdeglobals does not hold
          # its colours (users/mj/plasma.nix). Sourced by startplasma, so
          # POSIX and no exit.
          if [ "$(${kreadconfig} --file kdeglobals --group General --key ColorScheme)" != ${lib.escapeShellArg themeAssets.name} ] ||
            [ "$(${kreadconfig} --file kdeglobals --group General --key ColorSchemeHash)" != ${builtins.hashFile "sha1" themeAssets.kde} ]; then
            ${kwriteconfig} --file kdeglobals --group General --key ColorScheme ""
            QT_QPA_PLATFORM=offscreen \
              ${lib.getExe' pkgs.kdePackages.plasma-workspace "plasma-apply-colorscheme"} \
              ${lib.escapeShellArg themeAssets.name} >/dev/null 2>&1 || true
          fi
        '';
      };

  # The Plasma style: "default" (Breeze) draws the panel and its popups from
  # the colour scheme, so the panel is the palette's background like every
  # other bar. "breeze-dark" carries fixed colours of its own and ignored the
  # scheme, which left the panel Breeze grey. plasmarc, like kdeglobals, is
  # Plasma's to rewrite, hence kwriteconfig6; plasmashell reads it at start.
  home.activation.plasmaStyle = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/plasmarc" \
      --group Theme --key name default
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Keyboard layout switching: Ctrl+Space OR Meta+Space
  # ═══════════════════════════════════════════════════════════════════════════
  # The XKB "Switching to another layout" options CANNOT give two keys: each
  # grp:*_toggle option rewrites the same Space key, so ticking both Ctrl+Space
  # and Win+Space leaves only one in force. The layout switcher's own global
  # shortcut can, because kglobalaccel keeps a list of keys per action
  # (tab-separated in the active field). Ctrl+Space stays first, as set in
  # System Settings; Meta+Space is the alternate, matching Niri's Mod+Space.
  # Meta+Space is unbound in Plasma by default (KRunner is Alt+Space).
  #
  # kglobalshortcutsrc is rewritten by kglobalaccel, so this is kwriteconfig6
  # on one key, not an xdg.configFile — the same reasoning as the clock below,
  # with the same trade-off: a change made in System Settings is reverted at
  # the next rebuild. kglobalaccel reads the file at login, so the alternate
  # takes effect at the next Plasma login. Applies to Wayland and X11 alike.
  home.activation.plasmaLayoutShortcut = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
      --group "KDE Keyboard Layout Switcher" --key "Switch to Next Keyboard Layout" \
      "$(printf 'Ctrl+Space\tMeta+Space,Meta+Alt+K,Switch to Next Keyboard Layout')"
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # KRunner: Meta+D alongside its stock Alt+Space, Alt+F2 and Search keys
  # ═══════════════════════════════════════════════════════════════════════════
  # Matches Mod+D under Niri, COSMIC and GNOME (Super+D searches there).
  # Meta+D is KWin's default for "Peek at Desktop", and kglobalaccel gives a
  # key to only one action, so that action is left with no key. Both values are what System
  # Settings › Shortcuts writes for this choice, pinned the same way as the
  # layout shortcut above (with its trade-off). A [services] entry carries
  # only the active keys, tab-separated; a [kwin] entry is
  # "active,default,friendly name". Read at the next Plasma login.
  home.activation.plasmaKrunnerShortcut = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
      --group services --group org.kde.krunner.desktop --key _launch \
      "$(printf 'Alt+Space\tAlt+F2\tSearch\tMeta+D')"
    $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
      --group kwin --key "Show Desktop" "none,Meta+D,Peek at Desktop"
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # The keys every Bravais session shares (docs/keybindings.md)
  # ═══════════════════════════════════════════════════════════════════════════
  # Meta+Q close (Alt+F4 kept), Meta+F fullscreen, Meta+Shift+F maximize (Meta+PgUp kept), Meta+L lock (Meta+Shift+L
  # dropped), Meta+Shift+E the logout screen (Ctrl+Alt+Del kept; the WMs'
  # exit-session key), and Meta+N / Meta+Shift+N for desktops 1-9 in place of the task
  # manager entries (Meta+1-9 by default; those are left with no key).
  # Meta+Q is plasmashell's "Show Activity Switcher" by default, so that
  # action is left with no key (Meta+Tab still cycles activities).
  # Meta alone is KWin's native launcher key in both sessions, and Alt+F1
  # and Meta+Shift+D remain available in both.
  # Meta+A and Meta+Shift+D open Kickoff beside Meta alone and Alt+F1, the
  # app-menu keys in every session. Meta+F, Meta+Shift+D and Meta+Shift+N
  # are unbound in stock Plasma; Meta+A had been given to "Walk through
  # activities" in System Settings, and is taken off it below.
  # Karousel, the scrolling tiler (desktop-theme.nix), takes the keys Niri
  # uses for the same actions: Meta+V toggle floating (Klipper's popup moves
  # to Meta+Ctrl+V), Meta+arrows and Meta+Alt+H/J/K/L focus (KWin's quick
  # tile gives up Meta+arrows; a tiler places windows), Meta+Shift+Left/
  # Right and Meta+Shift+H/L move the column (KWin's window to next/previous
  # screen gives them up), Meta+Shift+Up/Down and Meta+Shift+K/J move the
  # window within its column, Meta+[ / Meta+] move the window into or out
  # of the neighbouring column (Niri's consume / expel), Meta+R cycles the
  # preset widths and Meta+Minus / Meta+Equal change the column width
  # (KWin's zoom moves to Meta+Ctrl+Minus / Meta+Ctrl+Equal). Karousel's own
  # defaults sat on shared keys -- Meta+Space (keyboard layout), Meta+A/D/W/S
  # and Meta+Shift+A/D/W/S (app menu, KRunner, overview, ...), Meta+Ctrl+A
  # (wiremix), Meta+Ctrl+X (Klipper), Meta+1..9 and Meta+Shift+1..9
  # (desktops) -- so those actions are moved or left with no key. Its other
  # keys (Meta+Home/End, Meta+X stacked column, Meta+Alt+PgUp/PgDown
  # scrolling, ...) stay.
  # Krohnkite, the tiler before Karousel, is installed but disabled. Every
  # key it ever held is cleared, so a stored Krohnkite shortcut never keeps
  # a key from Karousel.
  # Its shortcuts live under [kwin], keyed by the script's action name.
  # Pinned like the keys above, with the same trade-off; read at the next
  # Plasma login. printf turns the \t separators into tabs.
  home.activation.plasmaSharedShortcuts = lib.hm.dag.entryAfter [ "writeBoundary" ] (
    ''
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window Close" "$(printf 'Meta+Q\tAlt+F4,Alt+F4,Close Window')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window Fullscreen" "Meta+F,none,Make Window Fullscreen"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window Maximize" \
        "$(printf 'Meta+PgUp\tMeta+Shift+F,Meta+PgUp,Maximize Window')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group plasmashell --key "manage activities" "none,Meta+Q,Show Activity Switcher"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group plasmashell --key "activate application launcher" \
        "$(printf 'Meta\tAlt+F1\tMeta+Shift+D\tMeta+A,Meta\tAlt+F1,Activate Application Launcher')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group ksmserver --key "Lock Session" \
        "$(printf 'Meta+L\tScreensaver,Meta+L\tScreensaver,Lock Session')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group ksmserver --key "Log Out" \
        "$(printf 'Ctrl+Alt+Del\tMeta+Shift+E,Ctrl+Alt+Del,Show Logout Screen')"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-terminal.desktop --key _launch "Meta+Return"
      # The drop-down terminal, Meta+` as in every session: its desktop file
      # (users/mj/terminals.nix) carries the key as a default, pinned here like
      # the terminal's. Unbound in stock Plasma (Alt+` walks an application's
      # windows).
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-dropdown.desktop --key _launch 'Meta+`'
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-wiremix.desktop --key _launch "Meta+Ctrl+A"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-bluetui.desktop --key _launch "Meta+Ctrl+B"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-sound.desktop --key _launch "Meta+Shift+A"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-bluetooth.desktop --key _launch "Meta+Shift+B"
      ${dropShortcut {
        group = "plasmashell";
        key = "next activity";
        shortcut = "Meta+A";
      }}
      ${dropShortcut {
        group = "plasmashell";
        key = "previous activity";
        shortcut = "Meta+Shift+A";
      }}
      ${dropShortcut {
        group = "kwin";
        key = "Activate Window Demanding Attention";
        shortcut = "Meta+Ctrl+A";
        fresh = "none,Meta+Ctrl+A,Activate Window Demanding Attention";
      }}
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group plasmashell --key show-on-mouse-pos \
        "Meta+Ctrl+V,Meta+V,Show Clipboard Items at Mouse Position"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group "KDE Keyboard Layout Switcher" --key "Switch to Last-Used Keyboard Layout" \
        "none,Meta+Alt+L,Switch to Last-Used Keyboard Layout"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window to Next Screen" "none,Meta+Shift+Right,Move Window to Next Screen"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group kwin --key "Window to Previous Screen" "none,Meta+Shift+Left,Move Window to Previous Screen"
      $DRY_RUN_CMD ${kwriteconfig} --file "${config.xdg.configHome}/kglobalshortcutsrc" \
        --group services --group steelbore-shortcuts.desktop --key _launch \
        "$(printf 'Meta+?\tMeta+Shift+/')"
    ''
    + karouselKeys
    + desktopKeys
  );

  # ═══════════════════════════════════════════════════════════════════════════
  # 24-hour time and ISO 8601 dates in Plasma
  # ═══════════════════════════════════════════════════════════════════════════
  #
  # The applet's own keys are the ONLY thing that sets this, deliberately.
  # Locale is not used and must not be reintroduced -- see modules/core/locale.nix.
  #
  #   use24hFormat = 2  -> 24-hour
  #   dateFormat = isoDate -> Qt.formatDate(d, Qt.ISODate), i.e. %Y-%m-%d,
  #                           and genuinely locale-independent
  #
  # WHAT IS NOT CONTROLLABLE HERE: the time SEPARATOR. DigitalClock.qml's
  # timeFormatCorrection() takes its delimiter from
  # Qt.locale().timeFormat(Locale.ShortFormat) and there is no config key for
  # it, so the separator is whatever Qt's CLDR says for the session locale.
  # en_US gives ":". en_DK gives "." and produced a 23.15 clock -- which is why
  # LC_TIME is NOT written here any more and why locale.nix stays on en_US.
  # A future locale change must keep a colon separator or this breaks again.
  #
  # WHY kwriteconfig6 AND NOT xdg.configFile: plasmashell rewrites appletsrc
  # constantly (every panel move, widget add, popup resize). An xdg.configFile
  # entry would symlink it read-only into the store and break Plasma outright —
  # the same hazard already noted for kwinrc in ./desktop-theme.nix. Writing
  # only the two keys leaves the rest of the file to Plasma.
  #
  # TRADE-OFF, stated so it does not read as a bug: this runs on EVERY
  # activation and re-forces both keys, so a change made afterwards in Plasma's
  # own "Configure Digital Clock" dialog is reverted at the next rebuild. The
  # flake is the source of truth; to change the format, change it here.
  #
  # APPLYING IT. A running plasmashell does NOT clobber these writes:
  # KConfigIniBackend::writeConfig re-parses the file on disk on every sync and
  # only overwrites keys it has marked dirty, and plasmashell never dirties a
  # key the user did not change through the applet's own dialog. What it does
  # not do is pick them up live — Plasmoid.configuration has no KConfigWatcher.
  # There is no plasmashell "reconfigure" D-Bus method (unlike KWin's), so:
  #   - the clock flips on `systemctl --user restart plasma-plasmashell.service`
  #     (or at the next login), and nothing here needs a full re-login any more
  #     now that no locale is involved.
  home.activation.plasmaDateTime = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"

    # The applet index is runtime-generated — it is [Containments][2][Applets][21]
    # today and will not stay that across a panel edit or a fresh install — so
    # every digitalclock group is discovered rather than hardcoded. awk emits
    # one line per clock, already converted from the "[A][B][C]" header form
    # into the repeated --group flags kwriteconfig6 wants for nesting.
    #
    # Guarded with `if` rather than an early `exit`: this is one step in a
    # larger activation script, and exiting would skip everything after it.
    if [ -f "$rc" ]; then
      ${pkgs.gawk}/bin/awk '
        /^\[/ {
          group = ""
          n = split($0, parts, /\]\[/)
          for (i = 1; i <= n; i++) {
            p = parts[i]
            gsub(/^\[|\]$/, "", p)
            group = group " --group " p
          }
          next
        }
        /^plugin=org\.kde\.plasma\.digitalclock$/ { print group }
      ' "$rc" | while IFS= read -r groupArgs; do
        # Word splitting is intentional: group names are Containments/Applets
        # and digits, never anything needing quoting.
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group Appearance \
          --key use24hFormat ${use24hFormat}
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group Appearance \
          --key dateFormat ${dateFormat}
        # Default-true, so currently on by implication rather than by
        # declaration. Stated explicitly so the date survives a stray toggle.
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group Appearance \
          --key showDate true
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group Appearance \
          --key showSeconds ${showSeconds}
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group Appearance \
          --key dateDisplayFormat ${dateDisplayFormat}
      done
    fi
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Panel geometry — the Niri/Margo bar's shape
  # ═══════════════════════════════════════════════════════════════════════════
  # The Niri and Margo eww bar is 32 px, flush to the top edge, opaque on the
  # canvas. The Plasma panel (already on the top edge) is made the same shape:
  # 32 px thick, not floating, opaque. Its colours already follow the active
  # palette through the colour scheme above, so only the geometry is set here.
  # The panel that holds the clock is the main one; the id is discovered from
  # appletsrc like the clock's own applet index above, and the keys go to
  # plasmashellrc (PlasmaViews), which plasmashell reads at start, so they
  # apply after `systemctl --user restart plasma-plasmashell.service` or at
  # the next login. Like the clock format, a rebuild re-forces them: change
  # the numbers here, not in Plasma's panel editor.
  home.activation.plasmaPanelShape = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"
    shellrc="${config.xdg.configHome}/plasmashellrc"
    if [ -f "$rc" ]; then
      ${pkgs.gawk}/bin/awk '
        /^\[Containments\]\[[0-9]+\]$/ { id = $0; gsub(/[^0-9]/, "", id) }
        /^\[Containments\]\[[0-9]+\]\[Applets\]/ { next }
        /^plugin=org\.kde\.plasma\.digitalclock$/ { print id }
      ' "$rc" | sort -u | while IFS= read -r panel; do
        [ -n "$panel" ] || continue
        $DRY_RUN_CMD ${kwriteconfig} --file "$shellrc" \
          --group PlasmaViews --group "Panel $panel" --key floating 0
        $DRY_RUN_CMD ${kwriteconfig} --file "$shellrc" \
          --group PlasmaViews --group "Panel $panel" --key panelOpacity 1
        $DRY_RUN_CMD ${kwriteconfig} --file "$shellrc" \
          --group PlasmaViews --group "Panel $panel" --group Defaults --key thickness 32
      done
    fi
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Centred clock, and the monitors the other bars show
  # ═══════════════════════════════════════════════════════════════════════════
  # Every other bar centres its clock. A Plasma panel centres a widget that
  # sits between two flexible spacers, so a spacer is added on whichever side
  # of the clock lacks one. The new applet takes the next free applet id in
  # appletsrc and is inserted into the panel's AppletOrder; with spacers
  # already on both sides nothing is written, so a rebuild changes nothing.
  #
  # KVitals (the cpu/ram monitor installed from the KDE store, not by Nix)
  # keeps its panel metrics in the `pinnedMetrics` of each JSON profile. They
  # are cut to cpu, ram and network down/up, the monitors the eww, GNOME and
  # COSMIC bars show; the battery has its own applet after the tray, as on
  # those bars, and the temperature is left to the KVitals popup. Threshold
  # colouring is on, in the palette's `warning` and `error` roles, at the eww
  # bars' thresholds: cpu and ram warn at 75% and turn critical at 90%, the
  # battery at 30% and 15% (users/mj/eww.nix). Edited with jaq so every other
  # profile setting stays the user's; the colour picker and these sliders are
  # re-forced at the next rebuild, so change them here.
  #
  # plasmashell reads both at the next
  # `systemctl --user restart plasma-plasmashell.service` or login.
  home.activation.plasmaPanelLayout = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"
    if [ -f "$rc" ]; then
      stbPlugin() {
        ${kreadconfig} --file "$rc" --group Containments --group "$1" \
          --group Applets --group "$2" --key plugin
      }
      ${pkgs.gawk}/bin/awk '
        /^\[Containments\]\[[0-9]+\]\[Applets\]\[[0-9]+\]$/ {
          split($0, p, /\]\[/); c = p[2]; a = p[4]; gsub(/[^0-9]/, "", a); next
        }
        /^\[/ { c = ""; a = "" }
        /^plugin=org\.kde\.plasma\.digitalclock$/ && c != "" { print c, a }
      ' "$rc" | while read -r cont clock; do
        order=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
          --group General --key AppletOrder)
        [ -n "$order" ] || continue
        IFS=";" read -r -a ids <<< "$order"
        pos=-1
        for i in "''${!ids[@]}"; do
          [ "''${ids[$i]}" = "$clock" ] && pos=$i
        done
        [ "$pos" -ge 0 ] || continue
        changed=0
        newIds=()
        for i in "''${!ids[@]}"; do
          if [ "$i" -eq "$pos" ]; then
            for side in before after; do
              if [ "$side" = before ]; then j=$((pos - 1)); else j=$((pos + 1)); fi
              if [ "$j" -ge 0 ] && [ "$j" -lt "''${#ids[@]}" ] \
                && [ "$(stbPlugin "$cont" "''${ids[$j]}")" = org.kde.plasma.panelspacer ]; then
                [ "$side" = before ] || newIds+=("$clock")
                continue
              fi
              next=$(( $(${lib.getExe pkgs.gnugrep} -oE '\[Applets\]\[[0-9]+\]' "$rc" \
                | ${lib.getExe pkgs.gnugrep} -oE '[0-9]+' | sort -n | tail -n 1) + 1 ))
              $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
                --group Applets --group "$next" --key plugin org.kde.plasma.panelspacer
              $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
                --group Applets --group "$next" --key immutability 1
              if [ "$side" = before ]; then
                newIds+=("$next")
              else
                newIds+=("$clock" "$next")
              fi
              changed=1
            done
          else
            newIds+=("''${ids[$i]}")
          fi
        done
        if [ "$changed" = 1 ]; then
          newOrder=$(IFS=";"; printf '%s' "''${newIds[*]}")
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
            --group General --key AppletOrder "$newOrder"
        fi
      done

      ${pkgs.gawk}/bin/awk '
        /^\[Containments\]\[[0-9]+\]\[Applets\]\[[0-9]+\]$/ {
          split($0, p, /\]\[/); c = p[2]; a = p[4]; gsub(/[^0-9]/, "", a); next
        }
        /^\[/ { c = ""; a = "" }
        /^plugin=org\.kde\.plasma\.kvitals$/ && c != "" { print c, a }
      ' "$rc" | while read -r cont applet; do
        profiles=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
          --group Applets --group "$applet" --group Configuration --group General \
          --key profileList)
        [ -n "$profiles" ] || continue
        trimmed=$(printf '%s' "$profiles" | ${lib.getExe pkgs.jaq} -c \
          --arg warn ${lib.escapeShellArg steelborePalette.warning} \
          --arg crit ${lib.escapeShellArg steelborePalette.error} \
          '.profiles |= map(.data += {
            pinnedMetrics: "cpu/usage,ram/percentage,net/down,net/up",
            enableThresholdColors: true,
            warningColor: $warn,
            criticalColor: $crit,
            cpuWarningThreshold: 75,
            cpuCriticalThreshold: 90,
            ramWarningThreshold: 75,
            ramCriticalThreshold: 90,
            batteryWarningThreshold: 30,
            batteryCriticalThreshold: 15
          })') || continue
        if [ "$trimmed" != "$profiles" ]; then
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
            --group Applets --group "$applet" --group Configuration --group General \
            --key profileList "$trimmed"
        fi
      done
    fi
  '';

  # KVitals draws the eww bars' monitor glyphs (lib/bar-glyphs.nix): the
  # Nerd Font cpu, ram, download and upload icons, as SVGs drawn from the
  # same font (pkgs/steelbore-bar-icons), copied over the KVitals icons they
  # stand in for. The order already matches the eww bars (cpu, ram, down, up:
  # `pinnedMetrics` above).
  #
  # The download and upload icons are fixed in KVitals' metric definitions,
  # not settings, so the files themselves are replaced; that changes the CPU
  # and Memory rows of its popup too, as it should. KVitals also puts a
  # generic network icon in front of the merged down/up pair, which the eww
  # bars do not have and no setting removes, so one line of its
  # ViewHelpers.js leaves the network group without that icon. Both are
  # re-applied on every activation: KVitals is installed from the KDE store,
  # not by Nix, and an update from there puts its own icons back until the
  # next rebuild. A KVitals whose line has changed is left alone, with a
  # warning. plasmashell picks the change up at its next start.
  home.activation.plasmaKvitalsGlyphs =
    let
      icons = "${(import ../../pkgs { inherit pkgs; }).steelbore-bar-icons}/share/steelbore/bar-icons";
      glyphs = import ../../lib/bar-glyphs.nix;
      names = lib.concatMapStringsSep " " (g: g.kvitals) (lib.attrValues glyphs);
      stock = "var itemIcon = metric.groupIcon || metric.icon;";
      patched = ''var itemIcon = metric.group === "net" ? "" : (metric.groupIcon || metric.icon); // steelbore: no network icon before the down/up pair, as on the eww bars'';
    in
    lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      kv="${config.xdg.dataHome}/plasma/plasmoids/org.kde.plasma.kvitals/contents"
      if [ -d "$kv/icons" ]; then
        for stbIcon in ${names}; do
          if ! ${pkgs.diffutils}/bin/cmp -s "${icons}/$stbIcon.svg" "$kv/icons/$stbIcon.svg"; then
            $DRY_RUN_CMD install -m 644 "${icons}/$stbIcon.svg" "$kv/icons/$stbIcon.svg"
          fi
        done
        js="$kv/ui/models/ViewHelpers.js"
        if ${lib.getExe pkgs.gnugrep} -qF ${lib.escapeShellArg stock} "$js"; then
          $DRY_RUN_CMD ${lib.getExe pkgs.gnused} -i \
            ${lib.escapeShellArg "s#${stock}#${patched}#"} "$js"
        elif ! ${lib.getExe pkgs.gnugrep} -qF 'steelbore: no network icon' "$js"; then
          echo "plasmaKvitalsGlyphs: KVitals' ViewHelpers.js changed; the network icon stays" >&2
        fi
      fi
    '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Power button — last on the bar, as on every other session
  # ═══════════════════════════════════════════════════════════════════════════
  # Every bar ends with a power button right of the battery (PRD §6.5, "Bar
  # item order"): COSMIC's own, GNOME's system menu, the eww bars' glyph.
  # Plasma's is the stock Lock/Logout applet with two actions: lock, and the
  # Leave screen (log out, restart, shut down, sleep). The rest of its actions
  # are off by default.
  #
  # Added to the panel that holds the clock when that panel has none, right
  # after the battery applet (or at the end, without one), taking the next
  # free applet id as the clock's spacers do. A panel that already has one
  # keeps it where the user put it; only the two keys are re-forced.
  home.activation.plasmaPowerButton = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"
    if [ -f "$rc" ]; then
      ${pkgs.gawk}/bin/awk '
        /^\[Containments\]\[[0-9]+\]\[Applets\]\[[0-9]+\]$/ {
          split($0, p, /\]\[/); c = p[2]; a = p[4]; gsub(/[^0-9]/, "", a); next
        }
        /^\[/ { c = ""; a = "" }
        /^plugin=org\.kde\.plasma\.digitalclock$/ && c != "" { print c }
      ' "$rc" | sort -u | while read -r cont; do
        order=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
          --group General --key AppletOrder)
        [ -n "$order" ] || continue
        IFS=";" read -r -a ids <<< "$order"
        power=""
        battery=""
        for id in "''${ids[@]}"; do
          plugin=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
            --group Applets --group "$id" --key plugin)
          case "$plugin" in
            org.kde.plasma.lock_logout) power=$id ;;
            org.kde.plasma.battery) battery=$id ;;
          esac
        done
        if [ -z "$power" ]; then
          power=$(( $(${lib.getExe pkgs.gnugrep} -oE '\[Applets\]\[[0-9]+\]' "$rc" \
            | ${lib.getExe pkgs.gnugrep} -oE '[0-9]+' | sort -n | tail -n 1) + 1 ))
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
            --group Applets --group "$power" --key plugin org.kde.plasma.lock_logout
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
            --group Applets --group "$power" --key immutability 1
          newIds=()
          placed=0
          for id in "''${ids[@]}"; do
            newIds+=("$id")
            if [ "$id" = "$battery" ]; then
              newIds+=("$power")
              placed=1
            fi
          done
          [ "$placed" = 1 ] || newIds+=("$power")
          newOrder=$(IFS=";"; printf '%s' "''${newIds[*]}")
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
            --group General --key AppletOrder "$newOrder"
        fi
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
          --group Applets --group "$power" --group Configuration --group General \
          --key show_lockScreen true
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
          --group Applets --group "$power" --group Configuration --group General \
          --key show_requestLogoutScreen true
      done
    fi
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Launcher banner — the identity banner beside the logo
  # ═══════════════════════════════════════════════════════════════════════════
  # Every bar opens with the logo and the OS name in capitals
  # (`steelboreIdentity.name`, "STEELBORE OS"), as on GNOME, COSMIC and the
  # Niri, Margo and LeftWM eww bars. Plasma's equivalent spot is
  # the Kickoff button at the panel's start, which shows the emblem, and the
  # banner widget right after it (pkgs/steelbore-plasma-banner), which draws
  # the name in the banner font (lib/banner-font.nix). Kickoff's own label
  # (`[General] menuLabel`) is drawn in the panel font with no font setting,
  # so it is removed; the widget is added after Kickoff on any panel that
  # has a Kickoff but no banner yet, taking the next free applet id as the
  # power button below does, and a click on it opens Kickoff. Names come from
  # lib/identity.nix, never typed here. The widget hides itself on a vertical
  # panel, as Kickoff's label did.
  #
  # The icon is the symbolic emblem (`logoSymbolic`), which Plasma draws in
  # the colour scheme's text colour: the palette-coloured `logo` is pale and
  # vanished on a light panel. The other launchers (the Application
  # Dashboard, Kicker) take the same icon in place of Plasma's own logo, and
  # no label.
  #
  # Every Kickoff applet is found the way the clock's are above (the applet
  # index is runtime-generated) and written with kwriteconfig6, which leaves
  # the applet's other keys alone. Like the clock format, a rebuild re-forces
  # both: change lib/identity.nix, not Kickoff's settings. A running
  # plasmashell picks them up at the next
  # `systemctl --user restart plasma-plasmashell.service` or login.
  home.activation.plasmaLauncherBanner = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"
    if [ -f "$rc" ]; then
      ${pkgs.gawk}/bin/awk '
        /^\[/ {
          group = ""
          n = split($0, parts, /\]\[/)
          for (i = 1; i <= n; i++) {
            p = parts[i]
            gsub(/^\[|\]$/, "", p)
            group = group " --group " p
          }
          next
        }
        /^plugin=org\.kde\.plasma\.(kickoff|kickerdash|kicker)$/ {
          sub(/^plugin=org\.kde\.plasma\./, ""); print $0 group
        }
      ' "$rc" | while read -r kind groupArgs; do
        if [ "$kind" = kickoff ]; then
          # shellcheck disable=SC2086
          $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
            --group Configuration --group General \
            --key menuLabel --delete
        fi
        # shellcheck disable=SC2086
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" $groupArgs \
          --group Configuration --group General \
          --key icon ${lib.escapeShellArg steelboreIdentity.logoSymbolic}
      done

      # The banner widget, right after each Kickoff that has none beside it.
      ${pkgs.gawk}/bin/awk '
        /^\[Containments\]\[[0-9]+\]\[Applets\]\[[0-9]+\]$/ {
          split($0, p, /\]\[/); c = p[2]; a = p[4]; gsub(/[^0-9]/, "", a); next
        }
        /^\[/ { c = ""; a = "" }
        /^plugin=org\.kde\.plasma\.kickoff$/ && c != "" { print c, a }
      ' "$rc" | while read -r cont kickoff; do
        order=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
          --group General --key AppletOrder)
        [ -n "$order" ] || continue
        IFS=";" read -r -a ids <<< "$order"
        have=0
        for id in "''${ids[@]}"; do
          plugin=$(${kreadconfig} --file "$rc" --group Containments --group "$cont" \
            --group Applets --group "$id" --key plugin)
          [ "$plugin" = ${bannerWidget.pluginId} ] && have=1
        done
        [ "$have" = 0 ] || continue
        banner=$(( $(${lib.getExe pkgs.gnugrep} -oE '\[Applets\]\[[0-9]+\]' "$rc" \
          | ${lib.getExe pkgs.gnugrep} -oE '[0-9]+' | sort -n | tail -n 1) + 1 ))
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
          --group Applets --group "$banner" --key plugin ${bannerWidget.pluginId}
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
          --group Applets --group "$banner" --key immutability 1
        newIds=()
        for id in "''${ids[@]}"; do
          newIds+=("$id")
          [ "$id" = "$kickoff" ] && newIds+=("$banner")
        done
        newOrder=$(IFS=";"; printf '%s' "''${newIds[*]}")
        $DRY_RUN_CMD ${kwriteconfig} --file "$rc" --group Containments --group "$cont" \
          --group General --key AppletOrder "$newOrder"
      done
    fi
  '';

  # ═══════════════════════════════════════════════════════════════════════════
  # Pinned panel launchers — by app id, never by store path
  # ═══════════════════════════════════════════════════════════════════════════
  # The task manager sometimes saves a pin as the file it resolved, e.g.
  #   file:///nix/store/<hash>-system-path/share/applications/org.kde.dolphin.desktop
  # instead of applications:org.kde.dolphin.desktop. Every rebuild makes a new
  # system-path (and user-environment), and once GC takes the old one the pin
  # shows a blank-file icon and launches nothing. The same .desktop is reached
  # through /run/current-system/sw and /etc/profiles/per-user, both on
  # XDG_DATA_DIRS, so the app id is the stable spelling of the same launcher.
  #
  # Only the launchers= lines are touched, and only their store-path entries;
  # pins already written as applications: or preferred:// are left alone.
  # A sed on the file rather than kwriteconfig6: the key's group is a runtime
  # applet index, and a running plasmashell does not clobber an on-disk key
  # it has not dirtied (see the clock block above). It reads the change at
  # the next `systemctl --user restart plasma-plasmashell.service` or login.
  home.activation.plasmaLaunchers = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    rc="${config.xdg.configHome}/plasma-org.kde.plasma.desktop-appletsrc"
    if [ -f "$rc" ] && ${lib.getExe pkgs.gnugrep} -q '^launchers=.*file:///nix/store/' "$rc"; then
      $DRY_RUN_CMD ${lib.getExe pkgs.gnused} -E -i \
        '/^launchers=/ s#file:///nix/store/[0-9a-z]{32}-[^/,]+/share/applications/([^,/]+\.desktop)#applications:\1#g' \
        "$rc"
    fi
  '';
}
