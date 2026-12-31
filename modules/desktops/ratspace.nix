# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Ratspace, a terminal-first Wayland desktop (Rust)
#
# Packaged from the `ratspace` flake input. Upstream ships no session file, so
# the greeter entry and `start-ratspace` are made here. The settings go to
# /etc/xdg/ratspace/ratspace.toml; a user's ~/.config/ratspace/ratspace.toml
# replaces that file as a whole.
#
# Ratspace has no screen locker: it does not implement ext-session-lock, so
# nothing locks this session on idle, on suspend or with Super+L.
{
  config,
  lib,
  pkgs,
  ratspace,
  steelborePalette,
  ...
}:

let
  # Two clipboard history tests write one database from several threads and
  # give up after a 1 s lock wait. They fail in every build here (the builder's
  # TMPDIR is a loop image, constraint #28), so they are skipped; the rest run.
  # crane writes the test command into checkPhase, so the skips go there.
  skips = lib.concatStringsSep " " [
    "--skip=clipboard_history::tests::instances_record_to_the_same_list"
    "--skip=clipboard_history::tests::instances_starting_together_all_open_the_file"
  ];
  package = ratspace.packages.${pkgs.stdenv.hostPlatform.system}.ratspace.overrideAttrs (old: {
    checkPhase =
      assert lib.assertMsg (lib.hasInfix "--features tty " old.checkPhase)
        "ratspace: the test command changed; revisit the skipped tests";
      lib.replaceStrings [ "--features tty " ] [ "--features tty -- ${skips} " ] old.checkPhase;
  });
  p = steelborePalette;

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
    (picker "d")
    (picker "a")
    (picker "c")
    (key "y" "ToggleComponent" // { component = "clipboard"; })
    (key "Enter" "SpawnTerminal")
    (chord "shift" "Enter" "ToggleTerminalFocus")
    (chord "shift" "e" "Detach") # back to the greeter; programs keep running
    (key "q" "ClosePane")
    (chord "shift" "q" "CloseWindow")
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
    (key "=" "IncreasePaneFontSize")
    (key "-" "DecreasePaneFontSize")
    (key "0" "ResetPaneFontSize")
    (chord "shift" "=" "IncreaseFontSize")
    (chord "shift" "-" "DecreaseFontSize")
    (chord "shift" "0" "ResetFontSize")
    (popup "ctrl" "a" [ "wiremix" ])
    (popup "ctrl" "b" [ "bluetui" ])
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

  # The bar reads the i3bar protocol; the clock is ISO 8601 (Standard §14).
  barConfig = pkgs.writeText "ratspace-i3status.conf" ''
    general {
      output_format = "i3bar"
      colors = false
      interval = 5
    }
    order += "cpu_usage"
    order += "memory"
    order += "battery all"
    order += "tztime local"
    cpu_usage { format = "cpu %usage" }
    memory { format = "ram %percentage_used" }
    battery all {
      format = "bat %percentage"
      format_down = ""
    }
    tztime local { format = "%Y-%m-%d %H:%M:%S %z" }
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
    # us/ara on Super+Space or Ctrl+Space, as in the other sessions.
    keyboard = {
      layout = "us,ara";
      options = "grp:win_space_toggle,grp:ctrl_space_toggle";
    };
    bar.command = [
      (lib.getExe pkgs.i3status)
      "-c"
      "${barConfig}"
    ];
    bindings.multiplexer = {
      leader = "super";
      inherit keys;
    };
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
      i3status # Status bar feed (C)
      xwayland-satellite # X11 apps (Rust); Ratspace starts it on demand
    ]);

    environment.etc."xdg/ratspace/ratspace.toml".source = settings;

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

    security.polkit.enable = lib.mkDefault true;
  };
}
