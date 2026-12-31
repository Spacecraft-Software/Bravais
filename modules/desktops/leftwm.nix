# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — LeftWM Tiling Window Manager (X11)
{
  primaryUser,
  config,
  lib,
  pkgs,
  steelborePalette,
  steelboreIdentity,
  brandingSrc,
  ...
}:

{
  options.steelbore.desktops.leftwm = {
    enable = lib.mkEnableOption "LeftWM tiling window manager (X11)";
    compositor = lib.mkOption {
      type = lib.types.enum [
        "picom"
        "ricom"
      ];
      default = "picom";
      description = ''
        The compositor the theme starts. `ricom` is a young Rust port of picom,
        built from source; `ricomctl` joins the system packages with it.
      '';
    };
  };

  config = lib.mkIf config.steelbore.desktops.leftwm.enable (
    let
      cfg = config.steelbore.desktops.leftwm;
      # The drop-down terminal's command and height (lib/dropdown-terminal.nix).
      dropdown = import ../../lib/dropdown-terminal.nix;
      # The shared gap (lib/tiling.nix). LeftWM puts `margin` on every side
      # of every window and `workspace_margin` inside the screen edge, so
      # half the gap for each gives the gap between windows and at the edge
      # (two 8 px margins made 16 px until 2026-12-13).
      tiling = import ../../lib/tiling.nix;
      halfGap = toString (tiling.gap / 2);
      # The clipboard history's watcher, GUI and window (lib/clipboard-history.nix).
      clip = import ../../lib/clipboard-history.nix;
      # The monitor glyphs, shared with the other bars (lib/bar-glyphs.nix).
      barGlyphs = import ../../lib/bar-glyphs.nix;
      dropdownHeight = toString (dropdown.heightPercent / 100.0);
      # Event-driven feed for the audio / mic / backlight / lock-key indicators
      # in the bar below. Referenced by absolute store path in its `deflisten`,
      # exactly as `leftwm-state` is: a bare name would resolve against the
      # PATH the theme's `up` script happens to inherit, not a login shell's.
      beacon = (import ../../pkgs { inherit pkgs; }).steelbore-beacon;

      # The bar title is the OS name in the banner's capitals ("STEELBORE
      # OS"), read from lib/identity.nix, never a literal. toJSON renders it as a double-quoted literal with `"` and `\`
      # escaped, which is also how yuck reads a string. Kept identical to the
      # Niri bar's binding in users/mj/eww.nix (constraint #26: both bars in step).
      titleYuck = builtins.toJSON (lib.toUpper steelboreIdentity.name);
      # The title's typeface, as on every bar (lib/banner-font.nix).
      bannerFont = (import ../../lib/banner-font.nix).family;
      # The network-rate expression, shared with the Niri bar.
      netRate = import ../../lib/eww-net-rate.nix;

      # The emblem before the title — kept identical to the Niri bar's
      # binding in users/mj/eww.nix (constraint #26).
      logoPng = "${
        (import ../../pkgs {
          inherit pkgs;
          branding = brandingSrc;
        }).steelbore-branding.override
          { fill = steelborePalette.foreground; }
      }/share/pixmaps/${steelboreIdentity.logo}.png";

      # Keep skippy-xd's upstream configuration and tune only its colors and
      # the paging view used by the LeftWM hot corner.
      skippyConfig = pkgs.writeText "leftwm-steelbore-skippy-xd.rc" ''
        [system]
        daemonPath = /tmp/skippy-xd-fifo
        clientPath = /tmp/skippy-xd-fofi
        clientList = _NET_CLIENT_LIST
        pseudoTrans = true

        [multimonitor]
        showOnlyCurrentMonitor = false
        showOnlyCurrentScreen = true

        [layout]
        switchLayout = xd
        exposeLayout = cosmos
        switchWaitDuration = 100
        switchCycleDuringWait = false
        switchCycleDesktops = false
        exposeCycleDesktops = false
        distance = 50
        allowUpscale = false

        [display]
        animationDuration = 200
        animationRefresh = 60
        background = ${steelborePalette.background}
        preservePages = true
        includeFrame = true
        cornerRadius = 0
        icon = true
        iconPlace = left left
        iconSize = 48

        [filler]
        tint = ${steelborePalette.structure}
        iconPlace = mid mid
        iconSize = 48

        [normal]
        tint = ${steelborePalette.background}
        tintOpacity = 0
        opacity = 255

        [highlight]
        tint = ${steelborePalette.accent}
        tintOpacity = 50
        opacity = 255

        [shadow]
        tint = ${steelborePalette.structure}
        tintOpacity = 0
        opacity = 160

        [multiselect]
        tint = ${steelborePalette.focus}
        tintOpacity = 50
        opacity = 255

        [panel]
        show = true
        backgroundTinting = true
        reserveSpace = true

        [desktop]
        show = true
        backgroundTinting = true

        [label]
        show = true
        option = windowClass
        offsetX = 0
        offsetY = -5
        width = 0.8
        border = ${steelborePalette.border}
        background = ${steelborePalette.surface}
        backgroundHighlight = ${steelborePalette.surfaceAlt}
        opacity = 128
        text = ${steelborePalette.foreground}
        textOutline = ${steelborePalette.background}
        font = Hack Nerd Font-11:weight=bold

        [bindings]
        enforceFocus = true
        pivotLockingTime = 0
        moveMouse = false
        keysUp = Up
        keysDown = Down
        keysLeft = Left
        keysRight = Right
        keysSelect = Return space
        keysCancel = Escape
        keysNext = n
        keysPrev = p
        keysIconify = 1
        keysShade = 2
        keysClose = 3
        miwMouse1 = focus
        miwMouse2 = close-ewmh
        miwMouse3 = iconify
        miwMouse4 = keysNext
        miwMouse5 = keysPrev
      '';

      # The LeftWM Themes wiki strongly recommends that
      # `~/.config/leftwm/themes/current` be a symlink rather than a real
      # directory — leftwm 0.5.x's path resolution intermittently fails to
      # find `current/up` when `current` is a directory containing files
      # (observed: "Global up script failed: IO error: No such file or
      # directory"). Ship the theme as one nix-store derivation and expose
      # it via a single xdg.configFile symlink.
      # Liquid template rendered by `leftwm-state -w 0 -n -t <path>` into
      # Eww yuck widget DSL. Each tag becomes a clickable button that calls
      # `leftwm-command 'SendWorkspaceToTag 0 <index>'` to switch tags.
      # The four CSS classes match tag states from LeftWM's DisplayState JSON:
      #   mine    — tag is owned by the active display AND focused
      #   visible — tag is shown on some display but not focused
      #   busy    — tag has windows but is not shown on any display
      #   (else)  — tag is empty and not shown
      workspaceTemplate = pkgs.writeText "leftwm-workspace-template.liquid" ''
        (box :orientation "h" :class "workspaces" :space-evenly true
        {% for tag in workspace.tags %}
        {% if tag.mine %}
          (button :class "ws-button-mine" :onclick "leftwm-command 'SendWorkspaceToTag 0 {{tag.index}}'" "{{ tag.name }}")
        {% elsif tag.visible %}
          (button :class "ws-button-visible" :onclick "leftwm-command 'SendWorkspaceToTag 0 {{tag.index}}'" "{{ tag.name }}")
        {% elsif tag.busy %}
          (button :class "ws-button-busy" :onclick "leftwm-command 'SendWorkspaceToTag 0 {{tag.index}}'" "{{ tag.name }}")
        {% else %}
          (button :class "ws-button" :onclick "leftwm-command 'SendWorkspaceToTag 0 {{tag.index}}'" "{{ tag.name }}")
        {% endif %}
        {% endfor %}
        )
      '';

      # Passed to picom with --config: it never looks in the theme folder, and
      # picom 13 exits at startup when no config names a backend.
      picomConfig = pkgs.writeText "leftwm-steelbore-picom.conf" ''
        # Steelbore Picom Configuration
        backend = "glx";
        vsync = true;

        # Opacity
        active-opacity = 1.0;
        inactive-opacity = 0.95;
        frame-opacity = 1.0;

        # Fading
        fading = true;
        fade-delta = 5;
        fade-in-step = 0.03;
        fade-out-step = 0.03;

        # Rounded corners
        corner-radius = 0;

        # Shadows
        shadow = false;
      '';

      # ricom's equivalent of picomConfig. The canvas behind the windows is the
      # `background` role, and inactive windows are dimmed to the same 95%.
      ricomConfig = (pkgs.formats.toml { }).generate "leftwm-steelbore-ricom.toml" {
        # Not "gl": that backend leaves Cyclorama's wallpaper black, and the
        # whole screen black on an X server that cannot share pixmaps with the
        # GPU (Xvfb). XRender only lacks effects that are off here anyway.
        backend = "xrender";
        background =
          let
            c = steelborePalette.convert.srgbaChannels steelborePalette.background;
          in
          map builtins.fromJSON [
            c.red
            c.green
            c.blue
          ];
        anim = {
          open = "fade";
          close = "fade";
          show = "fade";
          hide = "fade";
          move = "none";
          duration = 0.17;
        };
        shadow.enabled = false;
        blur.enabled = false;
        dim = {
          enabled = true;
          strength = 0.05;
          focus = "ewmh";
        };
        # No overlays, and none of the global Super+Shift keys the FPS display
        # grabs by default.
        fps.hotkey = "";
        osd.enabled = false;
        font.path = "";
      };

      ricom = (import ../../pkgs { inherit pkgs; }).ricom;
      compositorCommand =
        {
          picom = "${pkgs.picom}/bin/picom --config ${picomConfig}";
          ricom = "${ricom}/bin/ricom --config ${ricomConfig}";
        }
        .${cfg.compositor};

      # Stops the compositor the theme started and waits for it to exit: a new
      # one refuses to start while the old one still owns the compositor
      # selection. `up` and `down` both run it, so a theme reload applies a new
      # config. It matches either name, so a reload can also switch compositors.
      # The PID file keeps its picom name for both, so a session started before
      # ricom was an option can switch too.
      stopCompositor = pkgs.writeShellScript "leftwm-steelbore-stop-compositor" ''
        compositor_pidfile="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-picom.pid"
        # A stale PID can have been reused since the last session.
        if [ -r "$compositor_pidfile" ] &&
          IFS= read -r compositor_pid < "$compositor_pidfile" &&
          IFS= read -r compositor_process < "/proc/$compositor_pid/comm" &&
          { [ "$compositor_process" = picom ] || [ "$compositor_process" = ricom ]; }; then
          kill "$compositor_pid" 2>/dev/null || true
          tries=0
          while kill -0 "$compositor_pid" 2>/dev/null && [ "$tries" -lt 20 ]; do
            ${pkgs.coreutils}/bin/sleep 0.1
            tries=$((tries + 1))
          done
        fi
        rm -f "$compositor_pidfile"
      '';

      steelboreTheme = pkgs.linkFarm "leftwm-steelbore-theme" [
        # up — runs after leftwm has initialised and is managing the
        # display. Launches the Eww bar, dunst OSD, and the compositor
        # here (rather than before `exec leftwm` in leftwm-session-inner)
        # so the GTK dock window registers with an active WM.
        {
          name = "up";
          path = pkgs.writeShellScript "leftwm-steelbore-up" ''
            ${stopCompositor}
            ${compositorCommand} &
            echo $! > "''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-picom.pid"
            ${pkgs.dunst}/bin/dunst &
            # Clipboard history (lib/clipboard-history.nix): the X11 watcher
            # feeds the Ringboard server. `up` re-runs on every LoadTheme,
            # so a previous watcher goes first.
            ${pkgs.procps}/bin/pkill -x ${clip.x11Watcher} || true
            ${clip.x11Watcher} &
            # Start eww daemon first, then open the bar. `eww daemon` forks
            # into the background on its own; eww open waits until the daemon
            # is ready before returning — no sleep/wait needed here.
            ${pkgs.eww}/bin/eww --config "$HOME/.config/eww-leftwm" daemon
            ${pkgs.eww}/bin/eww --config "$HOME/.config/eww-leftwm" open bar

            # LeftWM has no workspace overview. The top-left corner mirrors
            # GNOME, Plasma, Niri and Margo; see docs/keybindings.md. `up`
            # re-runs on every LoadTheme, so stop a previous pair first rather
            # than stacking a second daemon and corner watcher.
            hotcorner_pidfile="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-hotcorner.pid"
            if [ -r "$hotcorner_pidfile" ]; then
              while IFS= read -r pid; do
                kill "$pid" 2>/dev/null || true
              done < "$hotcorner_pidfile"
            fi
            ${pkgs.skippy-xd}/bin/skippy-xd --config ${skippyConfig} --start-daemon &
            skippy_pid=$!
            ${pkgs.xdotool}/bin/xdotool behave_screen_edge --delay 150 --quiesce 750 top-left exec ${pkgs.skippy-xd}/bin/skippy-xd --config ${skippyConfig} --paging &
            corner_pid=$!
            printf '%s\n%s\n' "$skippy_pid" "$corner_pid" > "$hotcorner_pidfile"

            # Side-button workspace nav. LeftWM is started by startx and has no
            # systemd graphical session at all, so the user unit in
            # modules/desktops/mouse-workspace-nav.nix — which is wanted by the
            # GNOME/COSMIC/Plasma session targets — can never fire here. Start
            # the same command by hand and record the pid so `down` can stop it;
            # without that, a leftwm session that ends leaves Escape Pod holding an
            # EVIOCGRAB on the mouse.
            ${lib.optionalString config.steelbore.desktops.mouseWorkspaceNav.enable ''
              mouse_pidfile="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-escapepod.pid"
              # LoadTheme re-runs `up`. Keep the original PID: a second
              # Escape Pod exits on its instance lock and must not replace it.
              if [ -r "$mouse_pidfile" ] &&
                IFS= read -r mouse_pid < "$mouse_pidfile" &&
                IFS= read -r mouse_process < "/proc/$mouse_pid/comm" &&
                [ "$mouse_process" = escapepod ] &&
                kill -0 "$mouse_pid" 2>/dev/null; then
                :
              else
                ${config.steelbore.desktops.mouseWorkspaceNav.command} &
                echo $! > "$mouse_pidfile"
              fi
            ''}
          '';
        }
        {
          name = "down";
          path = pkgs.writeShellScript "leftwm-steelbore-down" ''
            ${stopCompositor}
            # Ask the daemon to stop before killing it, under a timeout: the
            # client opens the daemon's FIFO with a blocking write, which never
            # returns if a stale FIFO outlived a dead daemon.
            ${pkgs.coreutils}/bin/timeout 2 ${pkgs.skippy-xd}/bin/skippy-xd --config ${skippyConfig} --stop-daemon 2>/dev/null || true
            hotcorner_pidfile="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-hotcorner.pid"
            if [ -r "$hotcorner_pidfile" ]; then
              while IFS= read -r pid; do
                kill "$pid" 2>/dev/null || true
              done < "$hotcorner_pidfile"
              rm -f "$hotcorner_pidfile"
            fi
            pidfile="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-leftwm-escapepod.pid"
            # A stale PID can have been reused since the last session.
            if [ -r "$pidfile" ] &&
              IFS= read -r mouse_pid < "$pidfile" &&
              IFS= read -r mouse_process < "/proc/$mouse_pid/comm" &&
              [ "$mouse_process" = escapepod ]; then
              kill "$mouse_pid" 2>/dev/null || true
            fi
            rm -f "$pidfile"
            exit 0
          '';
        }
        {
          name = "theme.ron";
          path = pkgs.writeText "leftwm-steelbore-theme.ron" ''
            // Steelbore LeftWM Theme
            //
            // Only the focused window gets a coloured frame, as on Niri,
            // whose focus ring rings the focused window alone. Unfocused
            // borders are the canvas, so they read as part of the gap:
            // under a palette whose `border` and `focus` roles are close
            // hues (BlackPinkPanther's are both pink), painting every
            // window left no way to tell which one had focus.
            (
                border_width: 2,
                margin: ${halfGap},
                workspace_margin: Some(${halfGap}),
                default_border_color: "${steelborePalette.background}",
                floating_border_color: "${steelborePalette.background}",
                focused_border_color: "${steelborePalette.focus}",
                on_new_window_cmd: None,
            )
          '';
        }
        {
          name = "picom.conf";
          path = picomConfig;
        }
      ];
    in
    {
      # Enable X11. LeftWM is intentionally NOT registered via
      # services.xserver.windowManager.leftwm.enable — that path generates an
      # xsession .desktop whose Exec just runs `leftwm` directly. greetd does
      # not start Xorg (unlike SDDM/GDM/LightDM), so leftwm panics with a null
      # display pointer in a respawn loop. We register our own xsession in
      # modules/login/default.nix that wraps with startx instead.
      services.xserver.enable = true;

      # Wires up the per-user X plumbing startx needs:
      #   - /etc/X11/xinit/xserverrc telling xinit how to launch Xorg
      #   - services.xserver.exportConfiguration → /etc/X11/xorg.conf.d/*
      #   - xorg.xinit on systemPackages
      # Without this, `startx` in our session wrapper (start-leftwm)
      # launches an Xorg that never finishes initializing
      # and the session hangs indefinitely.
      services.xserver.displayManager.startx.enable = true;

      # Screen locker (CONSTRAINTS.md #45). gtklock is Wayland-only — under
      # X it exits with "Your compositor doesn't support ext-session-lock" —
      # so LeftWM locks with xsecurelock, driven by xss-lock from
      # leftwm-session-inner (modules/login/default.nix), with Gantry's
      # screensaver drawn inside its lock window. It authenticates against
      # its own `xsecurelock` PAM service (CONSTRAINTS.md #9; the package is
      # rebuilt for it there, as nixpkgs builds it against `login`);
      # enableGnomeKeyring re-opens the login keyring on a password unlock,
      # for gtklock's reason in modules/core/security.nix.
      security.pam.services.xsecurelock.enableGnomeKeyring = true;

      # LeftWM and companion packages
      environment.systemPackages =
        with pkgs;
        [
          leftwm
          leftwm-theme
          leftwm-config

          # Launcher (rlaunch — Rust, X11)
          rlaunch
          rofi # Fallback launcher (also useful in scripts)
          dmenu # Minimal launcher

          # Status bar — Eww (Rust, cross-platform; shared with Niri)
          eww

          # Status bar — Polybar kept for transition; remove once Eww is stable

          # Compositor: picom is deliberately absent. Its package ships an XDG
          # autostart entry that every desktop runs without a config, and it
          # fails there. The theme's `up` script starts it by store path.

          # Notifications + utilities (cross-platform with Niri where applicable)
          dunst # Notification daemon (X11 + Wayland)
          xss-lock # Idle/sleep lock trigger for xsecurelock (C; no Rust X11 locker in nixpkgs)
          feh # Wallpaper / image viewer (X11)
          xclip # Clipboard
          xsel # Clipboard
          maim # Screenshot
          xdotool # X11 automation
          skippy-xd # Exposé / desktop paging overview for the hot corner (C)
          numlockx # NumLock control
          xkb-switch # Query/cycle live XKB layout group (eww lang indicator)
        ]
        # ricomctl, to inspect and steer the running compositor. The package
        # ships no autostart entry, so nothing starts ricom in other desktops.
        ++ lib.optional (cfg.compositor == "ricom") ricom;

      # LeftWM configuration
      home-manager.users.${primaryUser}.xdg.configFile = {
        "leftwm/config.ron".text = ''
          // Steelbore LeftWM Configuration
          // The Spacecraft Software Standard — X11 Tiling

          #![enable(implicit_some)]
          (
              modkey: "Mod4",
              mousekey: "Mod4",
              workspaces: [],
              tags: ["1", "2", "3", "4", "5", "6", "7", "8", "9"],
              max_window_width: None,
              // Dwindle first: the layout every tag starts in, COSMIC's model
              // and the one every Bravais session but Niri follows (main
              // window half the screen, the rest split recursively). The
              // rest cycle on Mod+Ctrl+Space, in LeftWM's own default order.
              // The field was left out under leftwm 0.5.4, whose bundled
              // lefthk-core 0.2 parsed the config with a schema of its own
              // and fell back to a default keymap when `layouts` did not
              // fit it; since 0.5.5 the lefthk worker reads the config with
              // leftwm's own parser (`leftwm::load`), so there is one schema.
              layouts: [
                  "Dwindle",
                  "MainAndVertStack",
                  "MainAndHorizontalStack",
                  "RightMainAndVertStack",
                  "Fibonacci",
                  "EvenHorizontal",
                  "EvenVertical",
                  "Grid",
                  "MainAndDeck",
                  "CenterMain",
                  "CenterMainBalanced",
                  "CenterMainFluid",
                  "Monocle",
              ],
              layout_mode: Tag,
              insert_behavior: Bottom,
              scratchpad: [
                  // wezterm, not rio — rio renders blank under leftwm's
                  // startx-spawned Xorg; WezTerm supports X11 (see below).
                  // Keep this distinct from regular terminals: LeftWM tracks the
                  // scratchpad by the spawned process PID. It is the drop-down
                  // terminal every session shares (lib/dropdown-terminal.nix):
                  // the full width and top part of the workspace. A float is
                  // a share of the workspace, an integer a pixel count.
                  // `value` is the program alone and `args` its arguments:
                  // LeftWM 0.5.5 spawns `value` with no shell, so a whole
                  // command line there names a program that does not exist.
                  (name: "Terminal", value: "${dropdown.program}", args: ${builtins.toJSON dropdown.args}, x: 0, y: 0, width: 1.0, height: ${dropdownHeight}),
              ],
              // Ringboard's history window floats; by class, and by title
              // in case the X11 class differs (lib/clipboard-history.nix).
              window_rules: [
                  (window_class: "^${clip.appId}$", spawn_floating: true),
                  (window_title: "${clip.titleRegex}", spawn_floating: true),
              ],
              disable_current_tag_swap: false,
              disable_tile_drag: false,
              disable_window_snap: false,
              focus_behaviour: Sloppy,
              focus_new_windows: true,
              single_window_border: true,
              sloppy_mouse_follows_focus: true,
              auto_derive_workspaces: true,
              keybind: [
                  // Session
                  (command: Execute, value: "loginctl kill-session $XDG_SESSION_ID", modifier: ["modkey", "Shift"], key: "e"),
                  // Lock via logind so xss-lock runs xsecurelock — the same path as
                  // the idle and before-sleep locks (CONSTRAINTS.md #45).
                  // Mod+L is the lock key in every Bravais session
                  // (docs/keybindings.md); Ctrl+Alt+L stays as an alias.
                  (command: Execute, value: "loginctl lock-session", modifier: ["modkey"], key: "l"),
                  (command: Execute, value: "loginctl lock-session", modifier: ["Control", "Alt"], key: "l"),
                  // Caffeine — keep awake: clears the X idle timers (mirrors Niri).
                  (command: Execute, value: "steelbore-caffeine", modifier: ["modkey", "Shift"], key: "c"),
                  // Touchpad off / on — the kernel's input `inhibited` flag, as in every session.
                  (command: Execute, value: "steelbore-touchpad-toggle toggle", modifier: ["modkey", "Control"], key: "t"),
                  // Keyring unlock — a RESCUE path, not a routine one: greetd
                  // authenticates by password, so pam_gnome_keyring auto-unlocks
                  // at login. Use this when something locked the keyring
                  // mid-session, or when steelbore-keyring-check (spawned by
                  // leftwm-session-inner) reports trouble.
                  (command: Execute, value: "steelbore-keyring-unlock", modifier: ["modkey", "Shift"], key: "u"),
                  // Applications
                  // Mod+Return launches WezTerm — the default terminal across
                  // every Bravais desktop. Rio's wgpu backend prefers Wayland and
                  // renders nothing visible under LeftWM's startx-spawned Xorg;
                  // WezTerm's X11 backend remains available here.
                  (command: Execute, value: "wezterm start", modifier: ["modkey"], key: "Return"),
                  (command: Execute, value: "rlaunch", modifier: ["modkey"], key: "d"),
                  (command: Execute, value: "rofi -show drun", modifier: ["modkey", "Shift"], key: "d"),
                  // Mod+A is the app menu too, the app-grid key GNOME and
                  // COSMIC ship.
                  (command: Execute, value: "rofi -show drun", modifier: ["modkey"], key: "a"),
                  // Audio and Bluetooth, as in every session: Mod+Ctrl for the
                  // TUI in WezTerm, Mod+Shift for the GUI.
                  (command: Execute, value: "wezterm start -- wiremix", modifier: ["modkey", "Control"], key: "a"),
                  // Clipboard history (Ringboard's X11 GUI), as Super+Ctrl+V
                  // everywhere.
                  (command: Execute, value: "${clip.x11Gui} toggle", modifier: ["modkey", "Control"], key: "v"),
                  (command: Execute, value: "pavucontrol", modifier: ["modkey", "Shift"], key: "a"),
                  (command: Execute, value: "wezterm start -- bluetui", modifier: ["modkey", "Control"], key: "b"),
                  (command: Execute, value: "overskride", modifier: ["modkey", "Shift"], key: "b"),

                  // Window management
                  (command: CloseWindow, value: "", modifier: ["modkey"], key: "q"),
                  (command: ToggleFullScreen, value: "", modifier: ["modkey"], key: "f"),
                  // Mod+V floats, as under Niri and Margo.
                  (command: ToggleFloating, value: "", modifier: ["modkey"], key: "v"),

                  // Focus / Move — only Up/Down survive. lefthk-core 0.2.2's
                  // BaseCommand enum is missing FocusWindowLeft, FocusWindowRight,
                  // MoveWindowLeft, and MoveWindowRight; including any of those
                  // panics lefthk's parser and disables every keybinding. With
                  // focus_behaviour: Sloppy, mouse hover already covers
                  // left/right focus; tile-drag handles left/right window moves.
                  (command: FocusWindowUp, value: "", modifier: ["modkey", "Alt"], key: "k"),
                  (command: FocusWindowDown, value: "", modifier: ["modkey", "Alt"], key: "j"),
                  (command: FocusWindowUp, value: "", modifier: ["modkey"], key: "Up"),
                  (command: FocusWindowDown, value: "", modifier: ["modkey"], key: "Down"),
                  (command: MoveWindowUp, value: "", modifier: ["modkey", "Shift"], key: "k"),
                  (command: MoveWindowDown, value: "", modifier: ["modkey", "Shift"], key: "j"),

                  // Layouts. Mod+Space switches the keyboard layout (us/ara) in
                  // every Bravais session, so the tiling layouts take Ctrl.
                  // Ctrl+Space still switches too (grp:ctrl_space_toggle).
                  (command: Execute, value: "xkb-switch -n", modifier: ["modkey"], key: "space"),
                  (command: NextLayout, value: "", modifier: ["modkey", "Control"], key: "space"),
                  (command: PreviousLayout, value: "", modifier: ["modkey", "Control", "Shift"], key: "space"),

                  // Workspaces
                  // Accept the combo the side-button remap emits. modkey is
                  // Mod4, so ["modkey","Control"]+Left == Super+Ctrl+Left, which
                  // is what modules/desktops/mouse-workspace-nav.nix turns
                  // BTN_SIDE/BTN_EXTRA into — the same combo Plasma and COSMIC
                  // already use for this action by default. Typing it works too.
                  (command: FocusPreviousTag, value: "", modifier: ["modkey", "Control"], key: "Left"),
                  (command: FocusNextTag, value: "", modifier: ["modkey", "Control"], key: "Right"),
                  (command: GotoTag, value: "1", modifier: ["modkey"], key: "1"),
                  (command: GotoTag, value: "2", modifier: ["modkey"], key: "2"),
                  (command: GotoTag, value: "3", modifier: ["modkey"], key: "3"),
                  (command: GotoTag, value: "4", modifier: ["modkey"], key: "4"),
                  (command: GotoTag, value: "5", modifier: ["modkey"], key: "5"),
                  (command: GotoTag, value: "6", modifier: ["modkey"], key: "6"),
                  (command: GotoTag, value: "7", modifier: ["modkey"], key: "7"),
                  (command: GotoTag, value: "8", modifier: ["modkey"], key: "8"),
                  (command: GotoTag, value: "9", modifier: ["modkey"], key: "9"),
                  (command: MoveToTag, value: "1", modifier: ["modkey", "Shift"], key: "1"),
                  (command: MoveToTag, value: "2", modifier: ["modkey", "Shift"], key: "2"),
                  (command: MoveToTag, value: "3", modifier: ["modkey", "Shift"], key: "3"),
                  (command: MoveToTag, value: "4", modifier: ["modkey", "Shift"], key: "4"),
                  (command: MoveToTag, value: "5", modifier: ["modkey", "Shift"], key: "5"),
                  (command: MoveToTag, value: "6", modifier: ["modkey", "Shift"], key: "6"),
                  (command: MoveToTag, value: "7", modifier: ["modkey", "Shift"], key: "7"),
                  (command: MoveToTag, value: "8", modifier: ["modkey", "Shift"], key: "8"),
                  (command: MoveToTag, value: "9", modifier: ["modkey", "Shift"], key: "9"),

                  // Resize
                  (command: IncreaseMainWidth, value: "5", modifier: ["modkey"], key: "equal"),
                  (command: DecreaseMainWidth, value: "5", modifier: ["modkey"], key: "minus"),

                  // Scratchpad: the drop-down terminal, Mod+` as in every
                  // session
                  (command: ToggleScratchPad, value: "Terminal", modifier: ["modkey"], key: "grave"),

                  // Multimedia + hardware hotkeys (mirror Niri). lefthk-core
                  // has no `allow-when-locked` analog — these will not fire
                  // while xsecurelock is engaged (the X locker grabs the keyboard).
                  // swayosd is Wayland-only (wlr-layer-shell), so volume +
                  // brightness route through steelbore-osd (a dunstify-based
                  // progress-bar popup) instead. Radio toggles + kbd-backlight
                  // cycle use the same shared wrappers as Niri.
                  (command: Execute, value: "steelbore-osd volume-up",      modifier: [], key: "XF86AudioRaiseVolume"),
                  (command: Execute, value: "steelbore-osd volume-down",    modifier: [], key: "XF86AudioLowerVolume"),
                  (command: Execute, value: "steelbore-osd volume-mute",    modifier: [], key: "XF86AudioMute"),
                  (command: Execute, value: "steelbore-osd mic-mute",       modifier: [], key: "XF86AudioMicMute"),
                  (command: Execute, value: "playerctl play-pause",        modifier: [], key: "XF86AudioPlay"),
                  (command: Execute, value: "playerctl next",              modifier: [], key: "XF86AudioNext"),
                  (command: Execute, value: "playerctl previous",          modifier: [], key: "XF86AudioPrev"),
                  (command: Execute, value: "steelbore-osd brightness-up",   modifier: [], key: "XF86MonBrightnessUp"),
                  (command: Execute, value: "steelbore-osd brightness-down", modifier: [], key: "XF86MonBrightnessDown"),
                  // F11 (XF86KbdLightOnOff) is left unbound on purpose (it opens
                  // keyboard settings only in the desktops). F12, the star key
                  // (XF86Favorites): the saved browser, Shift+F12 picks it.
                  (command: Execute, value: "steelbore-browser open",        modifier: [], key: "XF86Favorites"),
                  (command: Execute, value: "steelbore-browser pick",        modifier: ["Shift"], key: "XF86Favorites"),
                  (command: Execute, value: "steelbore-bt-toggle",         modifier: [], key: "XF86Bluetooth"),
                  (command: Execute, value: "steelbore-airplane-toggle",    modifier: [], key: "XF86RFKill"),
                  // Screenshots (mirror Niri's Print / Mod+Print; maim is the
                  // X11 grabber — grim is Wayland-only). Print drag-selects a
                  // region (maim -s), Mod+Print grabs the focused window and
                  // Shift+Print the whole screen, as in every session. `&&`
                  // chaining means a cancelled selection (maim exits non-zero)
                  // writes no empty file and skips the clipboard. tee-free: maim
                  // writes $f directly, then xclip loads it into the clipboard as
                  // image/png. $HOME (not ~) so the shell always expands it.
                  (command: Execute, value: "f=$HOME/Pictures/Screenshots/$(date +%Y-%m-%d_%H-%M-%S).png; mkdir -p $HOME/Pictures/Screenshots && maim -s $f && xclip -selection clipboard -t image/png $f", modifier: [], key: "Print"),
                  (command: Execute, value: "f=$HOME/Pictures/Screenshots/$(date +%Y-%m-%d_%H-%M-%S).png; mkdir -p $HOME/Pictures/Screenshots && maim -i $(xdotool getactivewindow) $f && xclip -selection clipboard -t image/png $f", modifier: ["modkey"], key: "Print"),
                  (command: Execute, value: "f=$HOME/Pictures/Screenshots/$(date +%Y-%m-%d_%H-%M-%S).png; mkdir -p $HOME/Pictures/Screenshots && maim $f && xclip -selection clipboard -t image/png $f", modifier: ["Shift"], key: "Print"),
                  // Overview: skippy-xd paging, as the top-left corner opens it;
                  // Super+W is KWin's Overview too, and a three- or
                  // four-finger swipe up sends it (mouse-workspace-nav.nix).
                  (command: Execute, value: "${pkgs.skippy-xd}/bin/skippy-xd --config ${skippyConfig} --paging", modifier: ["modkey"], key: "w"),
                  // Keybinding help — mirrors Niri's `show-hotkey-overlay`.
                  // Pipes a HM-rendered keybind summary through rofi -dmenu.
                  (command: Execute, value: "rofi -dmenu -i -markup-rows -theme ~/.config/rofi/keybinds.rasi < ~/.config/leftwm/keybinds.txt", modifier: ["modkey", "Shift"], key: "slash"),
              ],
              state_path: None,
          )
        '';

        # LeftWM theme — single symlink to a nix-store directory containing
        # all theme files. See the steelboreTheme let-binding above.
        "leftwm/themes/current".source = steelboreTheme;

        # Keybinding help text — piped through `rofi -dmenu` by the
        # Mod+Shift+Slash bind above. Kept manually in sync with the
        # keybind array (lefthk-core has no introspection API to generate
        # this automatically). One line per bind; rofi -markup-rows
        # renders the leading `<b>...</b>` as bold.
        "leftwm/keybinds.txt".text = ''
          <b>Session</b>
          Mod+Shift+E           Exit LeftWM
          Mod+L                 Lock screen (xsecurelock; Ctrl+Alt+L too)
          Mod+Shift+C           Toggle Caffeine (keep awake)
          Mod+Ctrl+T            Touchpad off / on
          Mod+Shift+U           Unlock keyring

          <b>Applications</b>
          Mod+Return            Terminal (WezTerm)
          Mod+D                 Launcher (rlaunch)
          Mod+A / Mod+Shift+D   App menu (rofi)
          Mod+Ctrl+A            Audio mixer (wiremix)
          Mod+Shift+A           Audio mixer (pavucontrol)
          Mod+Ctrl+V            Clipboard history (Ringboard)
          Mod+Ctrl+B            Bluetooth (bluetui)
          Mod+Shift+B           Bluetooth (overskride)

          <b>Window management</b>
          Mod+Q                 Close focused window
          Mod+F                 Toggle fullscreen
          Mod+V                 Toggle floating
          Mod+Alt+K / Mod+Up   Focus window up
          Mod+Alt+J / Mod+Down Focus window down
          Mod+Shift+K           Move window up
          Mod+Shift+J           Move window down

          <b>Layouts</b>
          Mod+Space             Switch keyboard layout (us/ara; Ctrl+Space too)
          Mod+Ctrl+Space        Next layout
          Mod+Ctrl+Shift+Space  Previous layout

          <b>Workspaces</b>
          Mod+W / top-left      Overview of all workspaces (skippy-xd)
          3/4-finger swipe      Workspaces (left/right), overview (up)
          Mod+1..9              Switch to workspace 1-9
          Mod+Shift+1..9        Move window to workspace 1-9
          Mod+Ctrl+Left/Right   Previous / next workspace

          <b>Resize</b>
          Mod+Equal             Increase main width
          Mod+Minus             Decrease main width

          <b>Scratchpad</b>
          Mod+Grave             Toggle the drop-down terminal

          <b>Screenshots</b>
          Print                 Region select → file + clipboard (maim -s)
          Mod+Print             Focused window → file + clipboard (maim -i)
          Shift+Print           Full screen → file + clipboard (maim)

          <b>Multimedia / hardware keys</b>
          XF86AudioRaiseVolume  Volume up (steelbore-osd)
          XF86AudioLowerVolume  Volume down (steelbore-osd)
          XF86AudioMute         Mute toggle (steelbore-osd)
          XF86AudioMicMute      Mic mute toggle (steelbore-osd)
          XF86AudioPlay         Play/pause (playerctl)
          XF86AudioNext         Next track (playerctl)
          XF86AudioPrev         Previous track (playerctl)
          XF86MonBrightnessUp   Brightness up (steelbore-osd)
          XF86MonBrightnessDown Brightness down (steelbore-osd)
          XF86Favorites          Open the browser (F12, star key)
          Shift+XF86Favorites    Choose the browser (rofi)
          XF86Bluetooth          Bluetooth toggle (rfkill)
          XF86RFKill             Airplane mode toggle (rfkill)

          <b>Help</b>
          Mod+Shift+Slash        Show this keybinding help (rofi)
        '';

        # ═══════════════════════════════════════════════════════════════════════════
        # ROFI — keybinding-help theme (Steelbore palette).
        # Consumed by the Mod+Shift+Slash bind above:
        #   rofi -dmenu -i -markup-rows -theme ~/.config/rofi/keybinds.rasi < keybinds.txt
        # Without this file rofi aborts with "Failed to open theme". Colors come
        # from steelborePalette (already #RRGGBB); font matches the bars. The
        # window centers by default (no `location`), so nothing hardcodes it.
        # ═══════════════════════════════════════════════════════════════════════════
        "rofi/keybinds.rasi".text = ''
          * {
              bg:      ${steelborePalette.background};
              fg:      ${steelborePalette.foreground};
              accent:  ${steelborePalette.accent};
              background-color: transparent;
              text-color:       @fg;
              font: "DejaVuSansM Nerd Font 12";
          }

          window {
              background-color: @bg;
              border:           2px;
              border-color:     @accent;
              border-radius:    8px;
              padding:          16px;
              width:            46%;
          }

          mainbox { spacing: 10px; children: [ inputbar, listview ]; }

          inputbar {
              children:     [ prompt, entry ];
              spacing:      8px;
              padding:      0px 0px 8px 0px;
              border:       0px 0px 2px 0px;
              border-color: @accent;
          }
          prompt { text-color: @accent; }
          entry  { placeholder: "Filter keybindings…"; placeholder-color: @accent; }

          listview {
              lines:     16;
              scrollbar: false;
              spacing:   2px;
          }

          element {
              padding:          3px 6px;
              border-radius:    4px;
              background-color: transparent;
              text-color:       @fg;
          }
          element selected {
              background-color: @accent;
              text-color:       @bg;
          }
          element-text {
              markup:           true;
              background-color: transparent;
          }
        '';

        # ═══════════════════════════════════════════════════════════════════════════
        # EWW — LeftWM (X11) status bar.
        # Lives under eww-leftwm/ (a separate Eww config directory) so it
        # doesn't collide with the Niri Eww config in users/mj/eww.nix.
        # Launched via `eww open bar --config ~/.config/eww-leftwm` from
        # the LeftWM session startup script (modules/login/default.nix).
        # ═══════════════════════════════════════════════════════════════════════════
        "eww-leftwm/eww.yuck".text = ''
          ;; Steelbore Eww — LeftWM bar widget

          ;; UTC offset appended so the reading is unambiguous rather than a bare
          ;; local time (Standard §14.3 permits local as a display companion; the
          ;; offset is what keeps it honest). Derived, never hardcoded: `%-:::z`
          ;; is GNU date's minimal-precision offset with padding suppressed, so
          ;; Asia/Bahrain renders "UTC+3" rather than "UTC+03", a half-hour zone
          ;; would render "UTC+5:30", and travelling changes it on its own. The
          ;; `-` flag is what avoids a second process per second just to strip a
          ;; leading zero.
          (defpoll time    :interval "1s"  "date '+%Y-%m-%d %H:%M:%S UTC%-:::z'")
          (defpoll cpu     :interval "3s"  "top -bn1 -d 0.1 | awk '/^%Cpu/ {printf \"%d\", $2 + $4}'")
          (defpoll memory  :interval "5s"  "free | awk '/^Mem/ {printf \"%d\", $3 / $2 * 100}'")
          (defpoll battery :interval "30s" "cat /sys/class/power_supply/BAT0/capacity 2>/dev/null || echo --")

          ;; Bluetooth — three-state via the shared `steelbore-bt-state`
          ;; helper (modules/desktops/shared.nix): off = rfkill soft-blocked,
          ;; on = radio up but no device linked, connected = a paired device
          ;; reports Connected: yes. `bt` emits the matching Nerd Font glyph
          ;; from the shell (yuck literals don't parse \uXXXX): nf-md-
          ;; bluetooth_off (U+F00B2) for off, nf-fa-bluetooth (U+F293) for on,
          ;; nf-md-bluetooth_connect (U+F00B1) for connected. `bt_state`
          ;; carries the word for the CSS class (bt-off=violet, bt-on=orange,
          ;; bt-connected=green). 5 s; radio + link changes are user-
          ;; initiated and cheap to re-check.
          (defpoll bt :interval "5s"
            "case $(steelbore-bt-state) in off) printf '\\xF3\\xB0\\x82\\xB2';; connected) printf '\\xF3\\xB0\\x82\\xB1';; *) printf '\\xF3\\xB0\\x82\\xAF';; esac")
          (defpoll bt_state :interval "5s" "steelbore-bt-state")

          ;; Network up/down. Scans /sys/class/net/* (skipping lo) for the
          ;; first interface whose operstate is "up" — works on any host
          ;; without hardcoding ifnames. `net` emits a Nerd Font glyph at the
          ;; shell level: nf-fa-wifi (U+F1EB) when the up iface is wireless
          ;; (wl*/wlan*), nf-fa-ethernet (U+EF44) for a wired one, nf-fa-plane
          ;; (U+F072) when none. `net_state` gives "up"/"down" for the CSS
          ;; class (net-up = green, net-down = red). 5 s; reads operstate which
          ;; the kernel updates on link events.
          (defpoll net :interval "5s"
            "for IF in /sys/class/net/*; do [ \"$IF\" = /sys/class/net/lo ] && continue; [ \"$(cat \"$IF/operstate\" 2>/dev/null)\" = up ] || continue; IFACE=\"$(basename \"$IF\")\"; case \"$IFACE\" in wl*|wlan*) printf '\\xEF\\x87\\xAB';; *) printf '\\xEE\\xBD\\x84';; esac; exit 0; done; printf '\\xEF\\x81\\xB2'")
          (defpoll net_state :interval "5s"
            "for IF in /sys/class/net/*; do [ \"$IF\" = /sys/class/net/lo ] && continue; if [ \"$(cat \"$IF/operstate\" 2>/dev/null)\" = up ]; then echo up; exit 0; fi; done; echo down")

          ;; Caffeine — mirrors the `steelbore-caffeine` toggle (here it
          ;; clears or restores the X idle timers via steelbore-x-idle;
          ;; under Niri it pauses swayidle). State is a flag file under XDG_RUNTIME_DIR
          ;; so the bar can read it rootless. `caf` emits nf-md-coffee_outline
          ;; (U+F06CA) when active (staying awake) or nf-md-coffee_off
          ;; (U+F0FAA) when idle; `caf_state` selects the CSS class (caf-on =
          ;; green, caf-off = violet). 3 s so the indicator flips within a blink
          ;; of the Mod+Shift+C toggle.
          (defpoll caf :interval "3s"
            "if [ -e \"$XDG_RUNTIME_DIR/steelbore-caffeine.active\" ] || [ -e \"/tmp/steelbore-caffeine.active\" ]; then printf '\\xF3\\xB0\\x9B\\x8A'; else printf '\\xF3\\xB0\\xBE\\xAA'; fi")
          (defpoll caf_state :interval "3s"
            "if [ -e \"$XDG_RUNTIME_DIR/steelbore-caffeine.active\" ] || [ -e \"/tmp/steelbore-caffeine.active\" ]; then echo on; else echo off; fi")

          ;; Clipboard history — nf-md-clipboard_text U+F014C. Static glyph:
          ;; the icon opens Ringboard and shows no state.
          (defpoll clip :interval "3600s" "printf '\\xF3\\xB0\\x85\\x8C'")

          ;; Keyboard language indicator — the active layout's short code ("us",
          ;; "ar") from the shared `steelbore-layout-state --code` helper
          ;; (modules/desktops/shared.nix), read live via xkb-switch on X11;
          ;; the same label as the Niri bar, Plasma and COSMIC. The code
          ;; doubles as the CSS class key. 1 s so it updates promptly after
          ;; Ctrl+Space.
          (defpoll lang :interval "1s" "steelbore-layout-state --code")

          ;; Static metric glyphs — emitted once (the icon never changes),
          ;; polled on a long interval so eww re-evaluates the constant only
          ;; hourly. nf-oct-cpu (U+F4BC), nf-fa-memory (U+EFC5), nf-md-battery
          ;; (U+F0079). Shell printf carries the UTF-8 bytes for the same
          ;; reason as the dynamic glyphs above.
          (defpoll cpu-icon :interval "3600s" "printf '${barGlyphs.cpu.printf}'")
          (defpoll ram-icon :interval "3600s" "printf '${barGlyphs.ram.printf}'")
          (defpoll bat-icon :interval "3600s" "printf '\\xF3\\xB0\\x81\\xB9'")
          (defpoll power-icon :interval "3600s" "printf '\\xF3\\xB0\\x90\\xA5'")  ;; nf-md-power U+F0425
          (defpoll net-down-icon :interval "3600s" "printf '${barGlyphs.netDown.printf}'")
          (defpoll net-up-icon   :interval "3600s" "printf '${barGlyphs.netUp.printf}'")

          ;; LeftWM IPC — event-driven workspace and window-title updates via
          ;; `leftwm-state`, which streams JSON from LeftWM's Unix domain socket
          ;; ($XDG_RUNTIME_DIR/leftwm/current_state.sock). `deflisten` reads
          ;; each new line, updating the variable instantly on every state change
          ;; (no polling). NEVER pass `-n` here: it keeps the template's newlines,
          ;; and because deflisten takes every LINE as a new value, `leftwm-ws`
          ;; then only ever held the closing `)` and no tag buttons rendered.
          ;; Without it, each state change is one line of yuck.

          (deflisten leftwm-ws "${pkgs.leftwm}/bin/leftwm-state -w 0 -t ${workspaceTemplate}")
          (deflisten window-title "${pkgs.leftwm}/bin/leftwm-state -w 0 -s '{{ window_title }}'")

          ;; Hardware state — one event-driven feed. `steelbore-beacon`
          ;; (pkgs/steelbore-beacon) blocks on three kernel event sources — the
          ;; PulseAudio mainloop, EV_LED from the keyboard's evdev node, and
          ;; POLLPRI on the backlight's `actual_brightness` — and writes one JSON
          ;; line per change. `deflisten` rather than `defpoll` because all four
          ;; indicators react to function keys: a poll slow enough to be cheap
          ;; visibly lags the keypress, and one fast enough to feel instant wakes
          ;; the CPU all day for state that changes a handful of times an hour.
          ;; FnLock is deliberately absent — this ThinkPad's EC handles Fn+Esc
          ;; entirely, exposing no sysfs attribute and emitting no KEY_FN_ESC, so
          ;; an indicator could only guess and would silently drift after resume.
          ;; :initial keeps the bar renderable before the first line lands, and if
          ;; the daemon is missing altogether.
          (deflisten beacon
            :initial '{"volume":0,"muted":false,"mic":0,"mic_muted":false,"brightness":100,"caps":false,"num":false}'
            "${beacon}/bin/steelbore-beacon")

          ;; Static indicator glyphs — same shell-printf idiom and long interval as
          ;; the cpu/ram/battery icons above (yuck literals don't parse \uXXXX).
          ;; All are nf-md-*, whose ink sits inside its advance like md-battery's,
          ;; so the labels below omit the literal space before the value for the
          ;; same reason the battery label does.
          (defpoll ico-vol-high  :interval "3600s" "printf '\\xF3\\xB0\\x95\\xBE'")  ;; nf-md-volume_high U+F057E
          (defpoll ico-vol-med   :interval "3600s" "printf '\\xF3\\xB0\\x96\\x80'")  ;; nf-md-volume_medium U+F0580
          (defpoll ico-vol-low   :interval "3600s" "printf '\\xF3\\xB0\\x95\\xBF'")  ;; nf-md-volume_low U+F057F
          (defpoll ico-vol-mute  :interval "3600s" "printf '\\xF3\\xB0\\x96\\x81'")  ;; nf-md-volume_off U+F0581
          (defpoll ico-mic-on    :interval "3600s" "printf '\\xF3\\xB0\\x8D\\xAC'")  ;; nf-md-microphone U+F036C
          (defpoll ico-mic-off   :interval "3600s" "printf '\\xF3\\xB0\\x8D\\xAD'")  ;; nf-md-microphone_off U+F036D
          (defpoll ico-bright    :interval "3600s" "printf '\\xF3\\xB0\\x83\\xA0'")  ;; nf-md-brightness_5 U+F00E0
          (defpoll ico-caps      :interval "3600s" "printf '\\xF3\\xB0\\x98\\xB2'")  ;; nf-md-apple_keyboard_caps U+F0632
          (defpoll ico-num       :interval "3600s" "printf '\\xF3\\xB0\\x8E\\xA5'")  ;; nf-md-numeric U+F03A5

          (defwidget bar []
            ;; `steelbore-bar` scopes the button reset in the user gtk.css
            ;; (users/mj/desktop-theme.nix) — see the button rule below.
            (centerbox :orientation "h" :class "steelbore-bar"
              ;; Brand at the far left, always — the same fixed label as the Niri
              ;; bar (users/mj/eww.nix) — then the tags, then the focused window.
              ;; :space-evenly false packs them from the left; the eww default
              ;; (true) gave each child an equal share and pushed the title out
              ;; against the clock.
              (box :orientation "h" :spacing 12 :space-evenly false :halign "start"
                ;; Emblem and banner open the app menu, as the Kickoff button
                ;; carrying them does on Plasma (Super+Shift+D / Super+A).
                (button :class "launcher" :onclick "setsid -f rofi -show drun"
                  (box :orientation "h" :spacing 10 :space-evenly false
                    (image :class "logo" :path "${logoPng}" :image-width 18 :image-height 18)
                    (label :class "title" :text ${titleYuck})))
                ;; eww packs a literal from the top of a vertical box; center it with
                ;; the labels beside it.
                (literal :content leftwm-ws :valign "center")
                ;; :limit-width (characters, with an ellipsis) is the eww way to cap
                ;; the title; GTK CSS has no max-width/text-overflow to do it. 45 keeps
                ;; a gap before the centred clock after the brand and nine tags.
                (label :class "window-title" :halign "start" :limit-width 45
                       :visible {window-title != ""} :text window-title))
              ;; The clock opens Calinator, as on the Niri bar.
              (button :onclick "setsid -f wezterm start -- calinator"
                (label :class "clock" :text time))
              ;; :space-evenly false — eww boxes default to true, which spreads
              ;; the indicators across the whole right-hand third of the bar.
              (box :orientation "h" :spacing 10 :space-evenly false :halign "end" :class "metrics"
                ;; Monitors first, as on every panel (docs/keybindings.md, "Bars").
                ;; Threshold colors: amber = warning, red = dangerous; CPU/RAM
                ;; climb, so high is bad. The label word is replaced by its Nerd
                ;; Font glyph (cpu-icon/ram-icon).
                ;;
                ;; Spacing matches the Niri bar (users/mj/eww.nix, which has
                ;; the measurements): items 10 px apart, every monitor icon and
                ;; value 3 px apart, .metric-icon-wide paying back the cpu and
                ;; memory glyphs' overflow — ~4 px icon-to-digit everywhere.
                (button :onclick "setsid -f wezterm start -- btm"
                  (box :orientation "h" :spacing 3 :space-evenly false
                    (label :class {cpu >= 90 ? "metric-crit metric-icon-wide" : cpu >= 75 ? "metric-warn metric-icon-wide" : "metric metric-icon-wide"} :text cpu-icon)
                    (label :class {cpu >= 90 ? "metric-crit" : cpu >= 75 ? "metric-warn" : "metric"} :text "''${cpu}%")))
                (button :onclick "setsid -f wezterm start -- btm"
                  (box :orientation "h" :spacing 3 :space-evenly false
                    (label :class {memory >= 90 ? "metric-crit metric-icon-wide" : memory >= 75 ? "metric-warn metric-icon-wide" : "metric metric-icon-wide"} :text ram-icon)
                    (label :class {memory >= 90 ? "metric-crit" : memory >= 75 ? "metric-warn" : "metric"} :text "''${memory}%")))
                ;; Network, down then up, from lib/eww-net-rate.nix (shared
                ;; with the Niri bar). No threshold colour. Opens rustnet.
                (button :onclick "setsid -f wezterm start -- rustnet"
                  (box :orientation "h" :spacing 10 :space-evenly false
                    (box :orientation "h" :spacing 3 :space-evenly false
                      (label :class "metric metric-icon-net" :text net-down-icon)
                      (label :class "metric" :text {${netRate "NET_DOWN"}}))
                    (box :orientation "h" :spacing 3 :space-evenly false
                      (label :class "metric metric-icon-net" :text net-up-icon)
                      (label :class "metric" :text {${netRate "NET_UP"}}))))
                ;; System tray — SNI/D-Bus protocol. Works natively on X11
                ;; (LeftWM); known issues on Wayland (not used here).
                (systray :class "tray" :icon-size 16 :spacing 4 :space-evenly false :prepend-new true)
                ;; Keyboard language. Text and color from `lang` (us = accent,
                ;; ar = foreground). Right click cycles — matches the Ctrl+Space toggle.
                (button :onrightclick "xkb-switch -n"
                  (label :class {lang == "ar" ? "lang-ar" : "lang-en"} :text lang))
                ;; Clipboard history. Left click opens ringboard-tui in a
                ;; terminal, right click opens Ringboard's window (X11 build),
                ;; the one Mod+Ctrl+V toggles.
                (button :onclick "setsid -f wezterm start -- ringboard-tui" :onrightclick "setsid -f ${clip.x11Gui} toggle"
                  (label :class "clip" :text clip))
                ;; Bluetooth — glyph from `bt`, color from bt_state (3-state:
                ;; off=red, on=dim steel blue, connected=green). Left click
                ;; opens bluetui; right click toggles the radio, like the
                ;; XF86Bluetooth key.
                (button :onclick "setsid -f wezterm start -- bluetui" :onrightclick "setsid -f steelbore-bt-toggle"
                  (label :class {bt_state == "off" ? "bt-off" : bt_state == "connected" ? "bt-connected" : "bt-on"} :text bt))
                ;; Caffeine — glyph from `caf`,
                ;; color from caf_state (on=green, off=red). Right click toggles.
                (button :onrightclick "steelbore-caffeine"
                  (label :class {caf_state == "on" ? "caf-on" : "caf-off"} :text caf))
                ;; Network — glyph from `net`, color from net_state. Left click
                ;; opens the NetworkManager TUI; right click toggles Wi-Fi.
                (button :onclick "setsid -f wezterm start -- nmtui" :onrightclick "setsid -f steelbore-wifi-toggle"
                  (label :class {net_state == "down" ? "net-down" : "net-up"} :text net))
                ;; Hardware indicators. Icon and value are SEPARATE labels inside a small
                ;; box, not one interpolated string, because these glyphs disagree about
                ;; their own metrics: volume_high overflows its 600-unit advance by 150
                ;; and brightness_5 by 339, while volume_medium (+19) and volume_low
                ;; (+112) sit inside theirs. A literal space therefore renders a gap that
                ;; visibly changes width as the volume crosses 66% and 33%, and no space
                ;; lets the overflowing ink run into the first digit. `:spacing` is
                ;; measured in pixels and does not care what the glyph does, so the gap
                ;; is identical in every state. This is why the md-battery precedent
                ;; (RSB +50, no space) does NOT generalise to other nf-md-* icons —
                ;; measure with fontTools before assuming it does.
                (box :class "beacon-group" :orientation "h" :spacing 10 :space-evenly false
                  ;; Caps Lock / Num Lock — rendered only while engaged, so presence
                  ;; rather than color carries the meaning (Standard §18.2.1); the color
                  ;; is reinforcement, not the signal.
                  (label :class "ind-lock" :visible {beacon.caps} :text ico-caps)
                  (label :class "ind-lock" :visible {beacon.num}  :text ico-num)
                  ;; Volume and microphone — green while live, red while muted. The glyph
                  ;; changes with the state too (volume_off / microphone_off), so muted
                  ;; reads correctly without relying on color alone.
                  ;; Left click opens wiremix; right click toggles mute.
                  (button :onclick "setsid -f wezterm start -- wiremix" :onrightclick "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"
                    (box :orientation "h" :spacing 3 :space-evenly false
                      (label :class {beacon.muted ? "ind-muted ind-wide" : beacon.volume >= 66 ? "ind-live ind-wide" : "ind-live"}
                             :text {beacon.muted ? ico-vol-mute : beacon.volume >= 66 ? ico-vol-high : beacon.volume >= 33 ? ico-vol-med : ico-vol-low})
                      (label :class {beacon.muted ? "ind-muted" : "ind-live"} :text "''${beacon.volume}%")))
                  (button :onclick "setsid -f wezterm start -- wiremix" :onrightclick "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"
                    (box :orientation "h" :spacing 3 :space-evenly false
                      (label :class {beacon.mic_muted ? "ind-muted ind-wide" : "ind-live"}
                             :text {beacon.mic_muted ? ico-mic-off : ico-mic-on})
                      (label :class {beacon.mic_muted ? "ind-muted" : "ind-live"} :text "''${beacon.mic}%")))
                  ;; Display backlight. Left click opens the slider popup (window
                  ;; `brightness` below), right click the terminal slider, the wheel
                  ;; steps 5 %.
                  (eventbox :onclick "setsid -f steelbore-brightness popup" :onrightclick "setsid -f wezterm start -- steelbore-brightness tui" :onscroll "steelbore-brightness {} -q"
                    (box :orientation "h" :spacing 3 :space-evenly false
                      (label :class "ind-bright ind-bright-icon" :text ico-bright)
                      (label :class "ind-bright" :text "''${beacon.brightness}%"))))
                ;; Battery, then power, as on every panel. Drains, so low is bad; "--"
                ;; (no battery) stays neutral. Icon and value 3 px apart like
                ;; the rest; md-battery's ink fits its advance (RSB +50).
                (box :orientation "h" :spacing 3 :space-evenly false
                  (label :class {battery == "--" ? "metric" : battery <= 15 ? "metric-crit" : battery <= 30 ? "metric-warn" : "metric"} :text bat-icon)
                  (label :class {battery == "--" ? "metric" : battery <= 15 ? "metric-crit" : battery <= 30 ? "metric-warn" : "metric"} :text "''${battery}%"))
                ;; Power, last on every bar (COSMIC's applet, GNOME's system menu,
                ;; Plasma's Leave button): lock, log out, suspend, restart or power
                ;; off, picked in rofi (steelbore-power-menu, modules/desktops/shared.nix).
                (button :onclick "setsid -f steelbore-power-menu"
                  (label :class "power" :text power-icon)))))

          ;; The brightness slider, a small window under the bar's right end,
          ;; opened and closed by `steelbore-brightness popup`. The handle follows
          ;; `beacon`, so the keys move it too. :max is 101 because eww's scale
          ;; keeps a page of 1 below its upper bound.
          (defwidget brightness-popup []
            (box :class "brightness-popup" :orientation "h" :spacing 10 :space-evenly false
              (label :class "ind-bright ind-bright-icon" :text ico-bright)
              (scale :class "brightness-slider" :hexpand true :min 1 :max 101 :round-digits 0
                     :value {beacon.brightness} :timeout "1s"
                     :onchange "steelbore-brightness set {} -q")
              (label :class "ind-bright" :text "''${beacon.brightness}%")
              (eventbox :onclick "setsid -f steelbore-brightness popup close"
                (label :class "brightness-close" :text "x"))))

          (defwindow brightness
            :monitor 0
            :geometry (geometry :x "-8px" :y "38px" :width "320px" :height "40px" :anchor "top right")
            :stacking "fg"
            :windowtype "dialog"
            :wm-ignore true
            (brightness-popup))

          (defwindow bar
            :monitor 0
            :geometry (geometry :x      "0"
                                :y      "0"
                                :width  "100%"
                                :height "32px"
                                :anchor "top center")
            :stacking    "fg"
            :reserve     (struts :distance "34px" :side "top")
            :windowtype  "dock"
            :wm-ignore   false
            (bar))
        '';

        "eww-leftwm/eww.scss".text = ''
          $background:    ${steelborePalette.background};
          $foreground: ${steelborePalette.foreground};
          $accent:   ${steelborePalette.accent};
          $success: ${steelborePalette.success};
          $info:  ${steelborePalette.info};
          $error:    ${steelborePalette.error};
          $warning: ${steelborePalette.warning};

          * {
              font-family: "DejaVuSansM Nerd Font", monospace;
              font-size: 13px;
              font-weight: bold;
          }

          window {
              background-color: $background;
              color: $foreground;
              border-bottom: 2px solid $accent;
              padding: 0 12px;
          }

          // Clickable indicators (lang/caffeine/bluetooth/network) are GTK
          // buttons. This reset alone LOSES to the user gtk.css (USER priority
          // outranks eww's APPLICATION priority), so its background part is
          // repeated there, scoped to .steelbore-bar. Strip Adwaita's
          // relief/background/padding so they read as
          // flat colored glyphs like the Niri bar's plain labels. The state
          // color lives on the child label (eww.yuck: (label :class ...)), so
          // it is never overridden by button chrome or the theme's button fg.
          button {
              background-color: transparent;
              background-image: none;
              border: none;
              box-shadow: none;
              border-radius: 0;  // else the tag underline curves up at both ends
              outline: none;
              padding: 0;
              margin: 0;
              min-height: 0;
              min-width: 0;
          }

          // margin, not window padding: GTK ignores padding on the toplevel.
          // The 2 px margins move the emblem up and the banner down by 1 px each,
          // onto the center line of the text beside them.
          .logo   { margin-left: 12px; margin-bottom: 2px; }
          // The banner font (lib/banner-font.nix), at its one weight: bold here
          // would only smear it.
          .title  { color: $foreground; font-family: "${bannerFont}"; font-weight: normal; margin-top: 2px; }
          .power  { color: $foreground; font-size: 16px; min-width: 18px; }
          // Space after the monitors, before the tray, marking the group: with
          // the box's 10 px spacing it makes 18 px, as before the beacon group.
          .tray { margin-left: 8px; }
          // oct-cpu / fa-memory ink overflow (users/mj/eww.nix explains).
          .metric-icon-wide { margin-right: 6px; }
          // md-download_network / md-upload_network overflow by 232 (3 px).
          .metric-icon-net { margin-right: 3px; }
          .clock  { color: $info; }
          .metrics { padding-right: 12px; }
          .metric      { color: $success; }  // normal
          .metric-warn { color: $warning; }  // >=75% cpu/ram, <=30% battery
          .metric-crit { color: $error; }     // >=90% cpu/ram, <=15% battery

          // Radio / network / mode indicators — colors only (glyphs come from
          // the Nerd Font codepoints emitted in eww.yuck). Bluetooth is
          // three-state: off = red oxide (disabled), on = dim steel blue
          // (radio up, nothing linked), connected = radium green (active
          // link). Network stays two-state: up = green, down = red. Caffeine
          // mirrors the toggle: on = green (staying awake), off = red.
          .bt-off       { color: $info; }   // off is a state, not a fault
          .bt-on        { color: $accent; }
          .bt-connected { color: $success; }
          .net-up   { color: $success; }
          .net-down { color: $error; }
          // Fixed width for the icon glyphs (bluetooth, caffeine, network). Their ink
          // is wider than their advance and differs per glyph, and the click area
          // around the label clips drawing to its box, so a glyph wider than its box
          // lost a slice. The width goes on the labels themselves: GTK ignores
          // min-width on an eventbox. The glyph centres in the box, so a swap (wifi/
          // ethernet, coffee/coffee-off) never moves its neighbours.
          .bt-off, .bt-on, .bt-connected,
          .clip,
          .caf-on, .caf-off,
          .net-up, .net-down { min-width: 22px; }
          .clip    { color: $accent; }
          .caf-on  { color: $success; }
          .caf-off { color: $info; }   // off is a state, not a fault

          // Keyboard language — en = steel blue (default), ar = molten amber
          // (secondary layout, draws the eye when active).
          // Hardware indicators fed by steelbore-beacon. Text sits on the canvas,
          // never on a surface fill (Standard §11.0.1) — same reason the metrics
          // above do. On Void Navy: success 16.75:1, error 5.77:1,
          // warning 6.41:1, all clear of the 4.5:1 AA floor.
          //
          // Line comments, not /* */: a block comment survives SCSS into the CSS
          // GTK parses, and GTK rejects ANY non-ASCII byte inside one with a
          // misleading "unknown @ rule" -- the section sign and em dash above
          // would be enough. SCSS strips // entirely, so it never reaches GTK.
          .ind-live   { color: $success; }
          .ind-muted  { color: $error; }
          .ind-bright { color: $success; }  // matches .metric (cpu/ram/battery)
          // Glyphs whose ink runs past their advance (fontTools, 13px DejaVuSansM
          // Nerd Font): volume_high, volume_off and microphone_off by 148/1000 em
          // (1.9px), brightness_5 by 339 (4.4px). Each icon label is pushed right by
          // its overflow so the ink-to-digit gap is ~4px everywhere, like microphone
          // and volume_medium, whose ink fits.
          .ind-wide { margin-right: 2px; }
          .ind-bright-icon { margin-right: 5px; }
          .ind-lock   { color: $warning; }
          // Separates the beacon cluster from the radio/network icons on its
          // left (18 px with the box's spacing); the battery follows at the
          // plain 10 px.
          .beacon-group { margin-left: 8px; }

          // The brightness popup and its slider (role tokens only).
          .brightness-popup { padding: 4px 12px; border: 2px solid ${steelborePalette.structure}; }
          .brightness-slider trough { min-width: 180px; min-height: 6px; background-image: none; background-color: $background; border: 1px solid ${steelborePalette.structure}; }
          .brightness-slider trough highlight { background-image: none; background-color: $accent; border: none; }
          .brightness-slider slider { min-width: 14px; min-height: 14px; margin: -5px 0; background-image: none; background-color: $foreground; border: 1px solid ${steelborePalette.structure}; }
          .brightness-close { color: $foreground; min-width: 18px; }

          .lang-en { color: $accent; }
          .lang-ar { color: $foreground; }

          // ── LeftWM workspace buttons ──────────────────────────────────────
          // mine    = active/focused tag on the current display
          // visible = shown on some display but not focused
          // busy    = has windows but not shown on any display
          // (else)  = empty tag
          // The tag underline is an inset box-shadow, not border-bottom: the user
          // gtk.css sets `border-color` on every button at USER priority, which
          // outranks this file and would recolour a border to the theme's.
          // The space around a tag number is padding: eww trims a label's leading
          // space but not its trailing one, which put the number off center.
          .workspaces {
              padding: 0 4px;
          }

          .ws-button-mine {
              color: $foreground;
              box-shadow: inset 0 -2px $foreground;
              padding: 0 8px;
          }

          .ws-button-visible {
              color: $info;
              box-shadow: inset 0 -2px $info;
              padding: 0 8px;
          }

          .ws-button-busy {
              color: $accent;
              padding: 0 8px;
          }

          .ws-button {
              color: $accent;
              opacity: 0.5;
              padding: 0 8px;
          }

          // ── Focused window title ──────────────────────────────────────────
          // Width is capped by :limit-width in eww.yuck. Never add web-only
          // properties (max-width, text-overflow, overflow, white-space) here:
          // GTK's CSS parser rejects the whole stylesheet over one unknown
          // property, and the bar then renders unstyled -- no colors, no
          // border, theme-default everything.
          .window-title {
              color: $foreground;
          }

          // ── System tray ───────────────────────────────────────────────────
          .tray {
              padding: 0 4px;
          }
        '';
      };

    }
  );
}
