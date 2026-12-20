# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: Niri compositor + bars + OSD/idle user configs
# Split from home.nix in Phase D (elegance plan 3.1); zero behavior change.
{
  config,
  lib,
  pkgs,
  steelborePalette,
  ...
}:

let
  tiling = import ../../lib/tiling.nix;
  # Wallpaper daemon: upstream renamed swww → awww. On unstable both
  # exist (swww is a deprecation alias that warns); on stable 25.11
  # only swww. The `or`-fallback picks the right package per channel;
  # binary names follow the package name (awww/awww-daemon vs
  # swww/swww-daemon), so wallpaperBin tracks. Mirrors the system-wide
  # logic in modules/desktops/niri.nix.
  wallpaperPkg = pkgs.awww or pkgs.swww;
  wallpaperBin = if pkgs ? awww then "awww" else "swww";
  # The drop-down terminal's class and height (lib/dropdown-terminal.nix).
  dropdown = import ../../lib/dropdown-terminal.nix;
  clip = import ../../lib/clipboard-history.nix;
  wallpaper = import ../../lib/wallpaper.nix;
  # Cyclorama (pkgs/cyclorama) shows the login wallpaper; it waits for the daemon
  # itself and paints the `background` fill if the image is missing.
  cyclorama =
    (import ../../pkgs {
      inherit pkgs;
      steelboreToml = steelborePalette.tomlFile;
    }).cyclorama;
  # The login wallpaper as one store script, so the image path is quoted once
  # by escapeShellArg and never passes through a compositor's own quoting
  # (Niri's KDL strings, Margo's `sh -c`). The channel's own awww is passed
  # explicitly, and the fill is bare hex (Margo reads `#` as a comment).
  wallpaperLogin = pkgs.writeShellScript "cyc-login" ''
    exec ${lib.getExe cyclorama} apply \
      --awww ${wallpaperPkg}/bin/${wallpaperBin} \
      --fill ${steelborePalette.convert.bareHex steelborePalette.background} \
      ${lib.escapeShellArg "${config.home.homeDirectory}/${wallpaper.file}"}
  '';
  dropdownHeight = toString (dropdown.heightPercent / 100.0);
in
{
  xdg.configFile = {
    "swayosd/config.toml".text = ''
      [server]
      max_volume = 100
      style = "/home/mj/.config/swayosd/style.css"
    '';

    # swayidle — idle management under Niri (spawned via the Niri config's
    # spawn-at-startup "swayidle" "-w"). Auto-locks then blanks on idle, and
    # locks before suspend. The Caffeine toggle (Mod+Shift+C → steelbore-
    # caffeine, defined in modules/desktops/niri.nix) SIGSTOPs swayidle to
    # keep the machine awake on demand. niri restores monitors on input, but
    # the explicit resume power-on is a harmless safety net.
    # Gantry's screensaver (steelbore-screensaver, modules/desktops/shared.nix)
    # comes up a minute before the lock and goes on any activity; once
    # gtklock holds the screen it is stopped, so nothing animates unseen.
    "swayidle/config".text = ''
      timeout 240 'steelbore-screensaver start' resume 'steelbore-screensaver stop'
      timeout 300 'gtklock -d && steelbore-screensaver stop'
      timeout 360 'niri msg action power-off-monitors' resume 'niri msg action power-on-monitors'
      before-sleep 'gtklock -d'
    '';

    "swayosd/style.css".text = ''
      /* Steelbore SwayOSD theme — Void Navy / Molten Amber */
      window#osd {
        padding: 12px 18px;
        border-radius: 12px;
        border: 1px solid ${steelborePalette.accent};
        background-color: ${steelborePalette.background};
      }

      window#osd #container {
        margin: 14px;
      }

      window#osd image,
      window#osd label {
        color: ${steelborePalette.foreground};
      }

      window#osd progressbar {
        min-height: 6px;
        border-radius: 999px;
        background: transparent;
      }

      window#osd trough {
        min-height: 6px;
        border-radius: 999px;
        background-color: ${steelborePalette.accent};
      }

      window#osd progress {
        min-height: 6px;
        border-radius: 999px;
        background-color: ${steelborePalette.foreground};
      }

      /* Muted state — desaturate the bar to the warning color. */
      window#osd progressbar:disabled progress {
        background-color: ${steelborePalette.error};
      }
    '';

    # ═══════════════════════════════════════════════════════════════════════════
    # NIRI — User configuration
    # ═══════════════════════════════════════════════════════════════════════════
    "niri/config.kdl".text = ''
      // Steelbore Niri User Configuration

      // XDG_CURRENT_DESKTOP routes xdg-desktop-portal lookups (see
      // xdg.portal.config.niri in modules/theme/dark-mode.nix). Niri
      // imports these into the systemd user env at session start.
      environment {
          XDG_CURRENT_DESKTOP "niri"
      }

      // The panel is 1920x1080 over 310 mm (~157 DPI). Left to `auto`, niri
      // rounds that to a 1.25 scale and lays the desktop out as 1536x864,
      // which blurs Xwayland and every client without fractional-scale
      // support. Pin 1:1. Mod+Shift+Minus/Equal step it live through
      // steelbore-output-scale, but niri forgets `niri msg output` changes on
      // the next config reload — so whatever should persist goes here.
      output "eDP-1" {
          scale 1.0
      }

      // Every colour below is a palette role, and each one Niri would
      // otherwise draw from its own defaults (greys, a blue, a dark red) is
      // set, so nothing on screen falls outside the palette. Focus is the
      // `focus` role (Acid Lime, the Standard's focus indicator), unfocused
      // windows the `border` role, urgent the `error` role: the same roles
      // as Margo's borders and GNOME's Pop Shell hint.
      layout {
          gaps ${toString tiling.gap}
          // Shown behind windows before the wallpaper loads.
          background-color "${steelborePalette.background}"
          focus-ring {
              // off  — uncomment to disable; presence of the block enables it
              width 2
              active-color "${steelborePalette.focus}"
              inactive-color "${steelborePalette.border}"
              urgent-color "${steelborePalette.error}"
          }
          // Where a moved column will land: the focus role, half transparent.
          insert-hint {
              color "${steelborePalette.focus}80"
          }
          border { off; }
          // Default column width
          default-column-width { proportion ${toString tiling.columnProportion}; }
          // Center focused column when it changes
          center-focused-column "on-overflow"
      }

      // The overview (Mod+O) sits on the palette's canvas, not Niri's grey.
      overview {
          backdrop-color "${steelborePalette.background}"
      }

      // Clients (Chrome, Cursor, other Electron apps) persist their own
      // "was maximized" state and re-request it on every launch, which
      // overrides default-column-width above — resizing by hand never sticks.
      // Refuse the request globally so windows always open at the configured
      // proportion. Since niri 25.11 a client's set_maximized maps to the
      // "maximized to edges" state, refused only by open-maximized-to-edges
      // false — open-maximized false merely declines the full-width column
      // (already the default) and lets the client request through (verified
      // against niri v26.04 src/handlers/xdg_shell.rs). Keep both so older
      // niri, where open-maximized was the blocker, stays covered.
      // open-fullscreen is deliberately left alone so media players and
      // presentations can still launch fullscreen.
      window-rule {
          open-maximized false
          open-maximized-to-edges false
      }

      // Ringboard's history window floats over the layout.
      window-rule {
          match app-id="^${clip.appId}$"
          open-floating true
      }

      // The drop-down terminal: floating, the full width and top part of
      // the screen, held to the top edge (lib/dropdown-terminal.nix).
      // steelbore-dropdown (Mod+Grave) hides and shows it.
      window-rule {
          match app-id="^${dropdown.appId}$"
          open-floating true
          default-column-width { proportion 1.0; }
          default-window-height { proportion ${dropdownHeight}; }
          default-floating-position x=0 y=0 relative-to="top"
      }

      // Startup. Cyclorama waits for the wallpaper daemon to bind its socket,
      // then shows the image; the wallpaper is a loose file in ~ (not
      // Nix-managed), so it paints the solid background-role fill if the file
      // is ever missing.
      spawn-at-startup "${wallpaperPkg}/bin/${wallpaperBin}-daemon"
      spawn-at-startup "${wallpaperLogin}"
      spawn-at-startup "eww" "open" "bar"
      spawn-at-startup "dunst"
      // Clipboard history (lib/clipboard-history.nix): the watcher feeds the
      // Ringboard server; Mod+Ctrl+V opens the history.
      spawn-at-startup "${clip.waylandWatcher}"
      // OSD daemon for the dedicated brightness/volume keys (binds below).
      // Auto-reads ~/.config/swayosd/{config.toml,style.css}.
      spawn-at-startup "swayosd-server"
      // Idle daemon — auto lock + screen-off (config: ~/.config/swayidle/config).
      // Toggle off on demand with Mod+Shift+C (Caffeine).
      spawn-at-startup "swayidle" "-w"
      // Load SSH key into gitway-agent once per session. With no TTY but
      // DISPLAY/WAYLAND_DISPLAY set, gitway-add uses $SSH_ASKPASS
      // (ksshaskpass) automatically. Cached for 24 h per the agent TTL.
      spawn-at-startup "gitway-add" "/home/mj/.ssh/id_ed25519"
      // Polkit authentication agent — shows password dialogs for privileged
      // ops (fingerprint enrollment, Flatpak installs, etc.).
      spawn-at-startup "${pkgs.polkit_gnome}/libexec/polkit-gnome-authentication-agent-1"
      // Diagnose the keyring before any browser can mint a fresh Safe Storage
      // key off a broken one — the 2026-07-25 failure was invisible until the
      // browsers had already destroyed their own keys. Read-only; notifies via
      // dunst on trouble. The delay lets pam_gnome_keyring's daemon settle.
      spawn-at-startup "sh" "-c" "sleep 5 && steelbore-keyring-check"

      input {
          keyboard {
              xkb {
                  layout "us,ara"
                  // grp:ctrl_space_toggle drives switching under X11/LeftWM, but
                  // is a no-op in Niri (Niri grabs keys for its own binds before
                  // xkbcommon's group-toggle action fires). The Mod+Space bind in
                  // `binds` below does the switching here. Kept for X11 parity.
                  options "grp:ctrl_space_toggle"
              }
          }
          touchpad {
              tap
              accel-speed 0.3
              natural-scroll
          }
      }

      // Key bindings.
      //
      // `hotkey-overlay-title="..."` populates Niri's show-hotkey-overlay
      // cheatsheet. Binds WITHOUT a title are still active but hidden
      // from the overlay — used here for secondary aliases (vim-style
      // movement that mirrors arrow-key binds, mouse-wheel workspace
      // nav, individual workspace 2-9 numbers that share the title of
      // the Mod+1 anchor entry).
      binds {
          // Session
          Mod+Shift+E hotkey-overlay-title="Exit niri" { quit; }
          Mod+L hotkey-overlay-title="Lock the Screen: gtklock" { spawn "gtklock"; }
          Mod+Shift+C hotkey-overlay-title="Toggle Caffeine (keep awake)" { spawn "steelbore-caffeine"; }
          Mod+Ctrl+T hotkey-overlay-title="Toggle the touchpad" { spawn "steelbore-touchpad-toggle" "toggle"; }
          // `Slash` is Niri's KDL name for the `/` key (US layout produces
          // `?` when shifted) — consistent with our use of symbolic names
          // (Minus, Equal, Return) elsewhere in the bind table.
          Mod+Shift+Slash hotkey-overlay-title="Show Important Hotkeys" { show-hotkey-overlay; }

          // Keyboard layout — toggle us ⇄ ara. Niri's native action (see the xkb
          // note above for why the grp: toggle alone doesn't switch here).
          Mod+Space hotkey-overlay-title="Switch Keyboard Layout (us/ara)" { switch-layout "next"; }

          // Keyring unlock — a RESCUE path, not a routine one: greetd
          // authenticates by password, so pam_gnome_keyring auto-unlocks at
          // login and the keyring is normally already open. Use this when
          // something locked it mid-session, or when steelbore-keyring-check
          // (run at startup above) reports trouble. Both live in
          // modules/desktops/shared.nix.
          // (Mod+Shift+K is already move-window-up, so Unlock gets +U instead.)
          Mod+Shift+U hotkey-overlay-title="Unlock Keyring" { spawn "steelbore-keyring-unlock"; }

          // Applications
          Mod+Return hotkey-overlay-title="Open a Terminal: WezTerm" { spawn "wezterm" "start"; }
          // The drop-down terminal (modules/desktops/dropdown-terminal.nix).
          Mod+Grave hotkey-overlay-title="Drop-down Terminal: WezTerm" { spawn "steelbore-dropdown"; }
          Mod+D hotkey-overlay-title="Run an Application: anyrun" { spawn "anyrun"; }
          Mod+Shift+D hotkey-overlay-title="Application Menu: rofi" { spawn "rofi" "-show" "drun"; }
          // Mod+A too, the app-grid key GNOME and COSMIC ship (silent alias).
          Mod+A { spawn "rofi" "-show" "drun"; }

          // Bluetooth managers (BlueZ clients; stack enabled in
          // modules/hardware/bluetooth.nix). The XF86Bluetooth key below
          // only toggles the radio (rfkill) — these connect/pair devices.
          Mod+Ctrl+B hotkey-overlay-title="Bluetooth Manager (TUI): bluetui" { spawn "wezterm" "start" "--" "bluetui"; }
          Mod+Shift+B hotkey-overlay-title="Bluetooth Manager (GUI): overskride" { spawn "overskride"; }

          // Audio mixers / output switchers (PipeWire; Niri has no audio
          // applet). The XF86Audio* keys above only adjust volume/mute via
          // swayosd — these switch the output device and per-app routing.
          Mod+Ctrl+A hotkey-overlay-title="Audio Mixer (TUI): wiremix" { spawn "wezterm" "start" "--" "wiremix"; }
          Mod+Ctrl+V hotkey-overlay-title="Clipboard History: Ringboard" { spawn "${clip.waylandGui}" "toggle"; }
          Mod+Shift+A hotkey-overlay-title="Audio Mixer (GUI): pavucontrol" { spawn "pavucontrol"; }

          // Window management
          Mod+Q hotkey-overlay-title="Close Focused Window" { close-window; }
          // Mod+F is fullscreen in every Bravais session (docs/keybindings.md);
          // maximize takes the Shift variant.
          Mod+F hotkey-overlay-title="Fullscreen Window" { fullscreen-window; }
          Mod+Shift+F hotkey-overlay-title="Maximize Column" { maximize-column; }

          // Floating
          Mod+V hotkey-overlay-title="Toggle Window Floating" { toggle-window-floating; }
          Mod+Shift+V hotkey-overlay-title="Switch Focus Floating/Tiling" { switch-focus-between-floating-and-tiling; }

          // Overview
          Mod+O hotkey-overlay-title="Open the Overview" { toggle-overview; }
          // Mod+W: the overview key of every other session.
          Mod+W { toggle-overview; }

          // Focus — arrow-key primaries appear in the overlay; vim
          // duplicates are silent secondary aliases.
          Mod+Left  hotkey-overlay-title="Focus Column to the Left"  { focus-column-left; }
          Mod+Right hotkey-overlay-title="Focus Column to the Right" { focus-column-right; }
          Mod+Up    hotkey-overlay-title="Focus Window Up"           { focus-window-up; }
          Mod+Down  hotkey-overlay-title="Focus Window Down"         { focus-window-down; }
          // Vim focus keys sit on Mod+Alt: plain Mod+L locks (docs/keybindings.md).
          Mod+Alt+H { focus-column-left; }
          Mod+Alt+L { focus-column-right; }
          Mod+Alt+K { focus-window-up; }
          Mod+Alt+J { focus-window-down; }

          // Move windows — Mod+Ctrl+arrows primaries (matches Niri's
          // default-config idioms); Mod+Shift+arrows and vim variants
          // are silent secondary aliases for muscle memory.
          Mod+Ctrl+Left  hotkey-overlay-title="Move Column Left"   { move-column-left; }
          Mod+Ctrl+Right hotkey-overlay-title="Move Column Right"  { move-column-right; }
          Mod+Ctrl+Up    hotkey-overlay-title="Move Window Up"     { move-window-up; }
          Mod+Ctrl+Down  hotkey-overlay-title="Move Window Down"   { move-window-down; }
          Mod+Shift+Left  { move-column-left; }
          Mod+Shift+Right { move-column-right; }
          Mod+Shift+Up    { move-window-up; }
          Mod+Shift+Down  { move-window-down; }
          Mod+Shift+H { move-column-left; }
          Mod+Shift+L { move-column-right; }
          Mod+Shift+K { move-window-up; }
          Mod+Shift+J { move-window-down; }

          // Consume / Expel (column-folding) — square brackets per the
          // Niri default-config idiom. `BracketLeft`/`BracketRight` are
          // Niri's KDL names for `[`/`]`.
          Mod+BracketLeft  hotkey-overlay-title="Consume Window into Column" { consume-or-expel-window-left; }
          Mod+BracketRight hotkey-overlay-title="Expel Window into New Column" { consume-or-expel-window-right; }

          // Workspaces (Mod+1 is the anchor; 2-9 share the same
          // semantic title so the overlay isn't flooded).
          Mod+1 hotkey-overlay-title="Switch to Workspace 1-9" { focus-workspace 1; }
          Mod+2 { focus-workspace 2; }
          Mod+3 { focus-workspace 3; }
          Mod+4 { focus-workspace 4; }
          Mod+5 { focus-workspace 5; }
          Mod+6 { focus-workspace 6; }
          Mod+7 { focus-workspace 7; }
          Mod+8 { focus-workspace 8; }
          Mod+9 { focus-workspace 9; }
          Mod+Shift+1 hotkey-overlay-title="Move Column to Workspace 1-9" { move-column-to-workspace 1; }
          Mod+Shift+2 { move-column-to-workspace 2; }
          Mod+Shift+3 { move-column-to-workspace 3; }
          Mod+Shift+4 { move-column-to-workspace 4; }
          Mod+Shift+5 { move-column-to-workspace 5; }
          Mod+Shift+6 { move-column-to-workspace 6; }
          Mod+Shift+7 { move-column-to-workspace 7; }
          Mod+Shift+8 { move-column-to-workspace 8; }
          Mod+Shift+9 { move-column-to-workspace 9; }

          // Workspace navigation (relative)
          Mod+Page_Down hotkey-overlay-title="Switch Workspace Down" { focus-workspace-down; }
          Mod+Page_Up   hotkey-overlay-title="Switch Workspace Up"   { focus-workspace-up; }
          Mod+Ctrl+Page_Down hotkey-overlay-title="Move Column to Workspace Down" { move-column-to-workspace-down; }
          Mod+Ctrl+Page_Up   hotkey-overlay-title="Move Column to Workspace Up"   { move-column-to-workspace-up; }
          Mod+Tab hotkey-overlay-title="Switch to Previous Workspace" { focus-workspace-previous; }
          // Mouse-wheel workspace nav (silent — secondary, mouse-only).
          Mod+WheelScrollDown { focus-workspace-down; }
          Mod+WheelScrollUp   { focus-workspace-up; }
          // Side-button COLUMN nav (silent — secondary, mouse-only).
          // MouseBack is BTN_SIDE and MouseForward is BTN_EXTRA — the two extra
          // buttons under the thumb on most mice, X11 buttons 8 and 9.
          //
          // These move between COLUMNS, not workspaces, so that the thumb
          // buttons read the same way in every session: back = RIGHT, forward =
          // LEFT. That direction was chosen by use rather than derived from the
          // button names, so do not "correct" it on sight; the evdev remap in
          // modules/desktops/mouse-workspace-nav.nix is swapped to match, and
          // the two must move together.
          // Under GNOME and Plasma the same two buttons move columns too, and
          // under COSMIC and LeftWM (no column strip) they switch workspaces,
          // via an evdev remap
          // (modules/desktops/mouse-workspace-nav.nix) because none of those can
          // bind a mouse button natively. Niri CAN, so it is deliberately left
          // out of that module — the remapper grabs the device and re-emits, so
          // running it here would consume these buttons before niri saw them.
          //
          // Those desktops have horizontal workspaces. Niri does not: its
          // workspaces stack vertically and it has no horizontal workspace axis
          // at all, so matching the *direction* means binding the horizontal
          // thing niri does have. The wheel binds above keep workspace
          // switching, so nothing is lost.
          //
          // Deliberately bound WITHOUT Mod, which is what makes them useful
          // one-handed — and which has a real cost: niri grabs these buttons
          // compositor-wide, so applications never see them and browser/file-
          // manager back-forward navigation stops working entirely. Add `Mod+`
          // to both lines to get that back at the price of needing the modifier.
          // `MouseSide`/`MouseExtra` are NOT valid niri key names; only
          // MouseBack/MouseForward (and MouseLeft/Right/Middle) parse.
          MouseBack    { focus-column-right; }
          MouseForward { focus-column-left; }

          // Resize
          Mod+R     hotkey-overlay-title="Switch Preset Column Widths" { switch-preset-column-width; }
          Mod+Minus hotkey-overlay-title="Decrease Column Width" { set-column-width "-10%"; }
          Mod+Equal hotkey-overlay-title="Increase Column Width" { set-column-width "+10%"; }

          // Output scale, one rung of 1.0/1.25/1.5/1.75/2.0 at a time. Live
          // and temporary — see the `output "eDP-1"` block for the default.
          Mod+Shift+Minus hotkey-overlay-title="Decrease Output Scale" { spawn "steelbore-output-scale" "down"; }
          Mod+Shift+Equal hotkey-overlay-title="Increase Output Scale" { spawn "steelbore-output-scale" "up"; }

          // Screenshots
          Print     hotkey-overlay-title="Take a Screenshot" { screenshot; }
          Mod+Print hotkey-overlay-title="Screenshot Window" { screenshot-window; }
          Shift+Print hotkey-overlay-title="Screenshot the Whole Screen" { screenshot-screen; }

          // Dedicated / multimedia keys. Kept out of the hotkey overlay
          // (labelled hardware keys, not Mod-chords) and allow-when-locked
          // so they work over gtklock. Mirrors modules/desktops/niri.nix;
          // packages + udev rule + rfkill wrappers are system-level there.
          //
          // Brightness (display) — swayosd OSD bar
          XF86MonBrightnessUp   allow-when-locked=true { spawn "swayosd-client" "--brightness" "raise"; }
          XF86MonBrightnessDown allow-when-locked=true { spawn "swayosd-client" "--brightness" "lower"; }
          // Volume / mic — swayosd OSD bar (capped at 100% via config.toml)
          XF86AudioRaiseVolume  allow-when-locked=true { spawn "swayosd-client" "--output-volume" "raise"; }
          XF86AudioLowerVolume  allow-when-locked=true { spawn "swayosd-client" "--output-volume" "lower"; }
          XF86AudioMute         allow-when-locked=true { spawn "swayosd-client" "--output-volume" "mute-toggle"; }
          // Mic mute — wpctl performs the actual toggle. swayosd's
          // --input-volume mute-toggle is a no-op on this PipeWire build
          // (exits 0 without flipping source mute; verified 2026-07-07),
          // so we still call it just to pop the OSD bar. The
          // steelbore-audio-led daemon watches PipeWire mute state and
          // lights platform::micmute automatically once wpctl flips it.
          XF86AudioMicMute      allow-when-locked=true { spawn "sh" "-c" "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle && swayosd-client --input-volume mute-toggle"; }
          // Media (MPRIS) — playerctl, no OSD
          XF86AudioPlay { spawn "playerctl" "play-pause"; }
          XF86AudioNext { spawn "playerctl" "next"; }
          XF86AudioPrev { spawn "playerctl" "previous"; }
          XF86AudioStop { spawn "playerctl" "stop"; }
          // F11, the ThinkPad T490s keyboard key, emits XF86KbdLightOnOff; it
          // opens the keyboard settings, as in every session (the backlight
          // itself is Fn+Space, in the firmware). Niri has no settings app,
          // so GNOME Settings' Keyboard page stands in (docs/keybindings.md).
          // XF86KbdBrightnessUp/Down remain for keyboards with separate keys.
          XF86KbdLightOnOff hotkey-overlay-title="Keyboard Settings" { spawn "gnome-control-center" "keyboard"; }
          // F12, the star key (XF86Favorites): the saved browser; Shift picks
          // which one, live (steelbore-browser, pkgs/steelbore-browser).
          XF86Favorites hotkey-overlay-title="Open the Browser" { spawn "steelbore-browser" "open"; }
          Shift+XF86Favorites hotkey-overlay-title="Choose the Browser" { spawn "steelbore-browser" "pick"; }
          XF86KbdBrightnessUp   allow-when-locked=true { spawn "brightnessctl" "--device=tpacpi::kbd_backlight" "set" "+1"; }
          XF86KbdBrightnessDown allow-when-locked=true { spawn "brightnessctl" "--device=tpacpi::kbd_backlight" "set" "1-"; }
          // Radios — rfkill toggles with dunst feedback (wrappers in shared.nix)
          XF86Bluetooth allow-when-locked=true { spawn "steelbore-bt-toggle"; }
          XF86RFKill    allow-when-locked=true { spawn "steelbore-airplane-toggle"; }
       }
    '';
  };
}
