# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Ratspace, a terminal-first Wayland desktop (Rust)
#
# The package is in-tree (pkgs/ratspace). Upstream ships no session file, so
# the greeter entry and `start-ratspace` are made here. The settings go to
# /etc/xdg/ratspace/ratspace.toml; a user's ~/.config/ratspace/ratspace.toml
# replaces that file as a whole.
#
# The screen locker (spacelock) is built in: Super+L, five minutes idle, or
# Super+Shift+S to lock and suspend. It does NOT lock on a lid close or any
# other suspend it did not start.
{
  config,
  lib,
  pkgs,
  fenix,
  steelborePalette,
  ...
}:

let
  package =
    (import ../../pkgs {
      inherit pkgs;
      rustToolchain = fenix.packages.${pkgs.stdenv.hostPlatform.system}.stable.minimalToolchain;
    }).ratspace;
  p = steelborePalette;

  drun = [
    "rofi"
    "-show"
    "drun"
  ];

  # Ratspace starts system-key commands without its Wayland display, so the
  # browser and its picker would have nowhere to open. Take the display Ratspace
  # publishes to the user's service manager.
  browser = pkgs.writeShellScriptBin "ratspace-browser" ''
    while IFS= read -r line; do
      case $line in
        WAYLAND_DISPLAY=* | DISPLAY=* | XDG_CURRENT_DESKTOP=*) export "''${line?}" ;;
      esac
    done < <(systemctl --user show-environment)
    exec steelbore-browser "$@"
  '';

  # A key on the Super leader.
  key = key: action: { inherit key action; };
  chord =
    mods: k: action:
    key k action // { "with" = mods; };
  popup =
    mods: k: command:
    chord mods k "ExecPopup" // { inherit command; };
  picker = k: key k "ToggleComponent" // { component = "picker"; };

  tabs = lib.concatMap (n: [
    (key (toString n) "Tab${toString n}")
    (chord "shift" (toString n) "MovePaneToTab${toString n}")
  ]) (lib.range 1 9);

  # The shared Bravais scheme (docs/keybindings.md). The list replaces
  # Ratspace's whole default list, so every action it keeps is stated here.
  keys = [
    (key "Shift" "ShowBar")
    # The launchers of the other window managers; the picker is on C alone.
    (key "d" "Exec" // { command = [ "anyrun" ]; })
    (chord "shift" "d" "Exec" // { command = drun; })
    (key "a" "Exec" // { command = drun; })
    (picker "c")
    (key "y" "ToggleComponent" // { component = "clipboard"; })
    (key "Enter" "SpawnTerminal")
    (chord "shift" "Enter" "ToggleTerminalFocus")
    (chord "shift" "e" "Detach") # back to the greeter; programs keep running
    (key "q" "CloseWindowOrPane") # the app first, then the pane
    (chord "shift" "q" "ClosePane") # both at once
    (key "l" "LockScreen")
    (key "i" "NextActivity")
    (
      key "." "ToggleComponent"
      // {
        component = "emoji";
        popup = true;
      }
    )
    (chord "ctrl" "n" "NewRemotePane")
    (chord "ctrl|shift" "n" "NewRemotePaneHome")
    (chord "shift" "r" "ReconnectRemote")
    (chord "shift" "v" "Dictate") # plain V is floating, as everywhere else
    (popup "shift" "/" [
      (lib.getExe pkgs.less)
      "/etc/xdg/ratspace/keys.txt"
    ])
    # Screenshots, on the shared keys: region, whole screen, focused pane.
    (key "Print" "ScreenshotRegion" // { leader = false; })
    (chord "shift" "Print" "Screenshot" // { leader = false; })
    (key "Print" "ScreenshotPane")
    (key "f" "TogglePaneFullscreen")
    (key "z" "TogglePaneFullscreen")
    (key "v" "ToggleFloatingPane")
    (key "w" "ToggleSpace")
    (key "n" "NewPane")
    (chord "shift" "n" "NewPaneHome")
    (key "p" "TogglePin")
    (key "e" "EditScrollback")
    (key "t" "NewTab")
    (chord "shift" "t" "NewTabHome")
    (key "x" "CloseTab")
    (key "]" "NextTab")
    (key "[" "PreviousTab")
    (chord "ctrl" "Right" "NextTab")
    (chord "ctrl" "Left" "PreviousTab")
    (chord "ctrl" "Space" "CycleLayout")
    (key "Left" "FocusLeft")
    (key "Right" "FocusRight")
    (key "Up" "FocusUp")
    (key "Down" "FocusDown")
    (chord "alt" "h" "FocusLeft")
    (chord "alt" "l" "FocusRight")
    (chord "alt" "k" "FocusUp")
    (chord "alt" "j" "FocusDown")
    (key "g" "NextAttention")
    (chord "shift" "g" "ReturnFromAttention")
    (key "r" "ResizeMode")
    (key "m" "MoveMode")
    # - and = size the window, as on Niri and LeftWM; fonts move to Ctrl.
    (key "=" "ResizeRight")
    (key "-" "ResizeLeft")
    (chord "ctrl|shift" "h" "ResizeLeft")
    (chord "ctrl|shift" "l" "ResizeRight")
    (chord "ctrl|shift" "k" "ResizeUp")
    (chord "ctrl|shift" "j" "ResizeDown")
    (chord "ctrl" "=" "IncreasePaneFontSize")
    (chord "ctrl" "-" "DecreasePaneFontSize")
    (chord "ctrl" "0" "ResetPaneFontSize")
    # Margo's cycling, sticky and reload keys.
    (key "Tab" "FocusNextPane")
    (chord "shift" "Tab" "FocusPreviousPane")
    (chord "alt" "Tab" "FocusNextPane" // { leader = false; })
    (chord "alt|shift" "Tab" "FocusPreviousPane" // { leader = false; })
    (key "PageUp" "PreviousTab")
    (key "PageDown" "NextTab")
    (chord "ctrl" "s" "TogglePin")
    (
      chord "ctrl" "r" "Exec"
      // {
        command = [
          "ratspace"
          "-s"
          "steelbore"
          "reload"
        ];
      }
    )
    (chord "shift" "=" "IncreaseFontSize")
    (chord "shift" "-" "DecreaseFontSize")
    (chord "shift" "0" "ResetFontSize")
    (popup "ctrl" "a" [ "wiremix" ])
    (popup "ctrl" "b" [ "bluetui" ])
    (chord "shift" "a" "Exec" // { command = [ "pavucontrol" ]; })
    (chord "shift" "b" "Exec" // { command = [ "overskride" ]; })
    (chord "shift" "u" "Exec" // { command = [ "steelbore-keyring-unlock" ]; })
    (chord "ctrl" "v" "ToggleComponent" // { component = "clipboard"; })
    (chord "shift" "f" "TogglePaneFullscreen") # maximize, elsewhere
    # The drop-down terminal: a floating shell that the same key hides.
    (
      key "`" "ExecPopup"
      // {
        command = [
          "sh"
          "-c"
          "exec \"$SHELL\""
        ];
      }
    )
    # Move the focused pane.
    (chord "shift" "Left" "MoveLeft")
    (chord "shift" "Right" "MoveRight")
    (chord "shift" "Up" "MoveUp")
    (chord "shift" "Down" "MoveDown")
    (chord "shift" "h" "MoveLeft")
    (chord "shift" "l" "MoveRight")
    (chord "shift" "k" "MoveUp")
    (chord "shift" "j" "MoveDown")
    (
      chord "ctrl" "t" "Exec"
      // {
        command = [
          "steelbore-touchpad-toggle"
          "toggle"
        ];
      }
    )
  ]
  ++ tabs;

  # Keys that act on this machine, even from a remote session. The list
  # replaces Ratspace's own; SwayOSD draws the level popups, as on Niri.
  osd = key: kind: value: {
    inherit key;
    leader = false;
    repeat = value == "raise" || value == "lower";
    command = [
      "swayosd-client"
      "--${kind}"
      value
    ];
  };
  media = key: verb: {
    inherit key;
    leader = false;
    command = [
      "playerctl"
      verb
    ];
  };
  # A hardware key that runs a command.
  hw = k: command: {
    key = k;
    leader = false;
    inherit command;
  };
  systemKeys = [
    {
      key = "s";
      "with" = "shift";
      lock = true; # suspends only once the lock screen is up
      command = [
        "systemctl"
        "suspend"
      ];
    }
    (osd "XF86AudioRaiseVolume" "output-volume" "raise")
    (osd "XF86AudioLowerVolume" "output-volume" "lower")
    (osd "XF86AudioMute" "output-volume" "mute-toggle")
    (osd "XF86AudioMicMute" "input-volume" "mute-toggle")
    (osd "XF86MonBrightnessUp" "brightness" "raise")
    (osd "XF86MonBrightnessDown" "brightness" "lower")
    (media "XF86AudioPlay" "play-pause")
    (media "XF86AudioNext" "next")
    (media "XF86AudioPrev" "previous")
    (media "XF86AudioStop" "stop")
    # The star key (F12 without Fn) and the ThinkPad's radio and backlight keys.
    (hw "XF86Favorites" [
      "${browser}/bin/ratspace-browser"
      "open"
    ])
    (
      hw "XF86Favorites" [
        "${browser}/bin/ratspace-browser"
        "pick"
      ]
      // {
        "with" = "shift";
      }
    )
    (hw "XF86Bluetooth" [ "steelbore-bt-toggle" ])
    (hw "XF86RFKill" [ "steelbore-airplane-toggle" ])
    (hw "XF86KbdBrightnessUp" [
      "brightnessctl"
      "--device=tpacpi::kbd_backlight"
      "set"
      "+1"
    ])
    (hw "XF86KbdBrightnessDown" [
      "brightnessctl"
      "--device=tpacpi::kbd_backlight"
      "set"
      "1-"
    ])
  ];

  # The Super+Shift+/ cheat sheet, made from the two lists above so that it
  # cannot drift from the bindings.
  sheet =
    let
      # "MovePaneToTab1" -> "Move pane to tab 1"
      words =
        action:
        let
          spaced = lib.concatMapStrings (
            c: if builtins.match "[A-Z0-9]" c != null then " ${lib.toLower c}" else c
          ) (lib.stringToCharacters action);
          text = lib.removePrefix " " spaced;
        in
        lib.toUpper (lib.substring 0 1 text) + lib.substring 1 (-1) text;
      title = s: lib.toUpper (lib.substring 0 1 s) + lib.substring 1 (-1) s;
      name =
        b:
        lib.concatStringsSep "+" (
          lib.optional (b.leader or true) "Super"
          ++ map title (lib.filter (m: m != "") (lib.splitString "|" (b."with" or "")))
          ++ [ (title b.key) ]
        );
      what =
        b:
        if b.key == "/" then
          "This cheat sheet"
        else if b.key == "`" then
          "Drop-down terminal"
        else if b ? component then
          "Open ${b.component}"
        else if b ? command then
          "Run ${lib.concatStringsSep " " ([ (baseNameOf (lib.head b.command)) ] ++ lib.tail b.command)}"
        else
          words b.action;
      pad = s: s + lib.fixedWidthString (lib.max 1 (28 - lib.stringLength s)) " " "";
      line = b: pad (name b) + what b;
    in
    pkgs.writeText "ratspace-keys.txt" ''
      Ratspace keys  (q closes)

      ${lib.concatMapStringsSep "\n" line keys}

      This machine
      ${lib.concatMapStringsSep "\n" line systemKeys}

      In the overview (Super+W), these come first
      Super+arrows                Pan
      Super+Ctrl+= / Ctrl+-       Zoom
      Super+Ctrl+Home             Reset the view
      Super+O                     Arrange panes
      Super+S                     Draw a snapshot
      Super+Shift+C               Connect panes
      Super+Shift+F               Fit a workflow
      Super+Shift+H/K/J/Right     Move a pane

      In a terminal pane
      Ctrl+Alt+C / Ctrl+Alt+V     Copy / paste
      Ctrl+Shift+Space            Vi mode
    '';

  chrome = {
    text = p.foreground;
    muted = p.structure;
    active = p.surfaceAlt;
    selected = p.surfaceAlt;
    inactive = p.surface;
  };

  ansi =
    colors:
    lib.listToAttrs (
      lib.zipListsWith lib.nameValuePair [
        "black"
        "red"
        "green"
        "yellow"
        "blue"
        "magenta"
        "cyan"
        "white"
      ] colors
    );

  settings = (pkgs.formats.toml { }).generate "ratspace.toml" {
    font.family = "${(import ../../lib/terminal-theme.nix p).theme.font} Mono";
    # The host's layouts (hosts/common.nix), switched on Super+Space as well
    # as on the host's own key.
    keyboard = {
      inherit (config.services.xserver.xkb) layout;
      options = lib.concatStringsSep "," (
        lib.filter (o: o != "") [
          config.services.xserver.xkb.options
          "grp:win_space_toggle"
        ]
      );
    };
    autostart.commands = [ [ "swayosd-server" ] ];
    spacelock.idle_seconds = 300;
    # Dictation (Super+Shift+V): the languages offered. The model is downloaded
    # from the Voice pane the first time.
    voice.languages = [
      "auto"
      "en"
      "ar"
    ];
    # Ratspace's own bar. Its date order and colors are set here.
    spacebar = {
      clock.format = "%Y-%m-%d %H:%M:%S %z";
      on_click = {
        network = [ "nmtui" ]; # upstream opens impala, which needs iwd
        bluetooth = [ "bluetui" ];
        cpu = [ "btop" ];
        volume = [ "wiremix" ];
      };
      theme = {
        inherit (p)
          background
          foreground
          accent
          success
          warning
          ;
        muted = p.structure;
      };
    };
    bindings.multiplexer = {
      leader = "super";
      inherit keys;
    };
    bindings.system.keys = systemKeys;
    compositor.style = {
      active_border_color = p.focus;
      inactive_border_color = p.border;
    };
    theme = {
      inherit (p) foreground background;
      bar = chrome;
      ui = chrome;
      space = {
        inherit (p) background;
        star_dim = p.surfaceAlt;
        star_medium = p.border;
        star_bright = p.foreground;
      };
      normal = ansi p.ansi.normal;
      bright = ansi p.ansi.bright;
    };
  };

  start = pkgs.writeShellScriptBin "start-ratspace" ''
    export XDG_CURRENT_DESKTOP=ratspace
    export XDG_SESSION_DESKTOP=ratspace
    export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/gitway-agent.sock"
    # Creates the desktop on first login, then reattaches to it.
    exec ${lib.getExe package} open steelbore --tty
  '';

  session =
    pkgs.runCommand "ratspace-session"
      {
        passthru.providedSessions = [ "ratspace" ];
      }
      ''
        mkdir -p $out/share/wayland-sessions
        cat > $out/share/wayland-sessions/ratspace.desktop <<EOF
        [Desktop Entry]
        Type=Application
        Name=Ratspace
        Comment=Terminal-first Wayland desktop
        Exec=${lib.getExe start}
        DesktopNames=ratspace
        EOF
      '';
in
{
  options.steelbore.desktops.ratspace = {
    enable = lib.mkEnableOption "Ratspace terminal-first Wayland desktop (Rust/Smithay)";
  };

  config = lib.mkIf config.steelbore.desktops.ratspace.enable {
    environment.systemPackages = [
      package
      start
    ]
    ++ (with pkgs; [
      btop # Bar: CPU click (C++)
      bluetui # Bar: Bluetooth click (Rust)
      wiremix # Bar: volume click (Rust)
      swayosd # Volume and brightness popups (Rust)
      playerctl # Media keys (C)
      whisper-cpp # Dictation (C++)
      anyrun # Super+D launcher (Rust)
      rofi # Super+A app menu (C)
      less # Cheat sheet (C)
      xwayland-satellite # X11 apps (Rust); Ratspace starts it on demand
    ]);

    environment.etc."xdg/ratspace/ratspace.toml".source = settings;
    environment.etc."xdg/ratspace/keys.txt".source = sheet;

    services.displayManager.sessionPackages = [ session ];

    # Screen sharing goes through the wlr backend (0.8 or newer).
    xdg.portal = {
      enable = true;
      extraPortals = [
        pkgs.xdg-desktop-portal-wlr
        pkgs.xdg-desktop-portal-gtk
      ];
      config.ratspace = {
        default = [ "gtk" ];
        "org.freedesktop.impl.portal.ScreenCast" = [ "wlr" ];
        "org.freedesktop.impl.portal.Secret" = [ "gnome-keyring" ];
      };
    };

    # The locker accepts only a typed password: a fingerprint success would be
    # refused, so keep pam_fprintd out of its stack.
    security.pam.services.spacelock.fprintAuth = false;

    security.polkit.enable = lib.mkDefault true;
  };
}
