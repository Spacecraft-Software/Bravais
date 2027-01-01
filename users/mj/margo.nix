# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: Margo compositor config
#
# ~/.config/margo/config.conf, written only when steelbore.desktops.margo is
# on. Writing it means margo never generates its own first-run config (which
# points at mshell, a shell Bravais does not build). Animations are tuned to
# mango's own defaults (slide in/out, long overshooting curves); the rest of
# the session reuses the Niri stack. `mctl check-config` validates the file
# and `Mod+Ctrl+R` reloads it in place.
{
  config,
  lib,
  pkgs,
  osConfig,
  steelborePalette,
  ...
}:

let
  tiling = import ../../lib/tiling.nix;
  # The drop-down terminal's class, command and height.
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
  # Margo starts no XDG autostart, so Bitwarden's own "start at login" entry
  # is never read. Start it here only while that entry exists, so the in-app
  # setting still decides. The entry's Exec is a store path that may be stale,
  # so run the one on PATH. The wait lets eww's tray come up first.
  bitwardenLogin = pkgs.writeShellScript "bitwarden-login" ''
    [ -f ${lib.escapeShellArg "${config.xdg.configHome}/autostart/bitwarden.desktop"} ] || exit 0
    sleep 3
    exec bitwarden --autostart
  '';
  # margo colors are 0xRRGGBBAA.
  rgba = hex: alpha: "0x${steelborePalette.convert.bareHex hex}${alpha}";
  wallpaperPkg = pkgs.awww or pkgs.swww;
  wallpaperBin = if pkgs ? awww then "awww" else "swww";
in
{
  config = lib.mkIf osConfig.steelbore.desktops.margo.enable {
    xdg.configFile."margo/config.conf".text = ''
      # Managed by Home Manager (users/mj/margo.nix) — edits here are replaced
      # on the next rebuild. Full reference:
      # /run/current-system/sw/share/doc/margo/config.example.conf

      # ── Look ──────────────────────────────────────────────────────────────
      borderpx          = 2
      border_radius     = 10
      # The shared gap inside and out, as every Bravais session
      # (lib/tiling.nix).
      gappih            = ${toString tiling.gap}
      gappiv            = ${toString tiling.gap}
      gappoh            = ${toString tiling.gap}
      gappov            = ${toString tiling.gap}
      focused_opacity   = 1.00
      unfocused_opacity = 0.92
      cursor_size       = 24

      rootcolor       = ${rgba steelborePalette.background "ff"}
      # Only the focused window gets a coloured frame, as on LeftWM (#316)
      # and Niri: unfocused borders are the canvas, so they read as part of
      # the gap. Painting them with the `border` role left no way to tell
      # the focused window under a palette whose `border` and `focus` roles
      # are close hues (BlackPinkPanther's are both pink).
      bordercolor     = ${rgba steelborePalette.background "ff"}
      focuscolor      = ${rgba steelborePalette.focus "ff"}
      # Unset, Margo draws a maximised window's border in its own sage green
      # and the overview on grey; both are palette roles instead.
      maximizescreencolor     = ${rgba steelborePalette.focus "ff"}
      overview_backdrop_color = ${rgba steelborePalette.background "ff"}
      urgentcolor     = ${rgba steelborePalette.error "ff"}
      scratchpadcolor = ${rgba steelborePalette.info "ff"}
      globalcolor     = ${rgba steelborePalette.structure "ff"}
      overlaycolor    = ${rgba steelborePalette.accent "ff"}
      shadowscolor    = ${rgba steelborePalette.background "99"}
      # Inactive group chips are the `surface` fill, not the `border` role:
      # under BlackPinkPanther, Hanzo Steel, Magnetar, Tokyo Night and
      # NavyWhite, `border` is too close to `focus` to tell the active chip
      # apart, while `focus` clears 4.5:1 on `surface` in every adoptable palette.
      group_active_color   = ${rgba steelborePalette.focus "ff"}
      group_inactive_color = ${rgba steelborePalette.surface "ff"}

      shadows              = 1
      shadow_only_floating = 1
      blur                 = 0

      # ── Animations: mango's defaults ──────────────────────────────────────
      # Windows slide in and out; the 0.46,1.0,0.29,1 curve is mango's long
      # ease-out. Movement stays on the bezier clock for mango parity; set
      # animation_clock_move = spring for margo's niri-style physics, which
      # keeps velocity when a move is interrupted mid-flight.
      animations              = 1
      layer_animations        = 1
      animation_type_open     = slide
      animation_type_close    = slide
      animation_fade_in       = 1
      animation_fade_out      = 1
      fadein_begin_opacity    = 0.50
      fadeout_begin_opacity   = 0.80
      tag_animation_direction = 0

      animation_duration_move  = 500
      animation_duration_open  = 400
      animation_duration_tag   = 350
      animation_duration_close = 800
      animation_duration_focus = 120

      animation_curve_move  = 0.46, 1.00, 0.29, 1.00
      animation_curve_open  = 0.46, 1.00, 0.29, 1.00
      animation_curve_tag   = 0.46, 1.00, 0.29, 1.00
      animation_curve_close = 0.08, 0.92, 0.00, 1.00
      animation_curve_focus = 0.46, 1.00, 0.29, 1.00

      animation_clock_move  = bezier
      animation_clock_open  = bezier
      animation_clock_close = bezier
      animation_clock_tag   = bezier
      animation_clock_focus = bezier
      animation_clock_layer = bezier

      # ── Layout ────────────────────────────────────────────────────────────
      # Dwindle, COSMIC's model and the one every Bravais session but Niri
      # follows (docs/tiling-scrolling.md records the scrolling setup it
      # replaced): the first window fills the tag, the second takes half,
      # the third splits that half, and so on. new_is_master = 0 puts a new
      # window in the last, smallest slot, so it splits the newest window
      # as COSMIC does. Super+Ctrl+Space cycles circle_layout; the scroller
      # settings below still apply when a tag is switched to the scroller
      # (Super+S), and the tile settings to master-stack.
      default_layout              = dwindle
      circle_layout               = dwindle, scroller, tile, monocle, grid
      new_is_master               = 0
      default_mfact               = 0.55
      default_nmaster             = 1
      scroller_default_proportion = ${toString tiling.columnProportion}
      scroller_focus_center       = 1
      scroller_proportion_preset  = 0.333, 0.500, 0.667

      # ── Hot corner ────────────────────────────────────────────────────────
      # Top-left opens the overview of every tag, as the corner does under
      # GNOME, Plasma and Niri. Margo arms the 1x1 corner pixel after a
      # 100 ms dwell and ignores it over a fullscreen window (its defaults).
      hot_corner_top_left = toggle_overview

      # ── Input ─────────────────────────────────────────────────────────────
      # us,ara like every other session: Super+Space cycles (bound below),
      # Ctrl+Space too where the option reaches xkb.
      xkb_rules_layout  = us,ara
      xkb_rules_options = grp:ctrl_space_toggle
      repeat_rate      = 35
      repeat_delay     = 250
      tap_to_click     = 1
      tap_and_drag     = 1
      # Natural scrolling, as under Niri and on the X11 sessions (hosts/common.nix).
      # margo defaults to off; the mouse wheel is left alone, as in Niri.
      trackpad_natural_scrolling = 1

      # ── Session environment ───────────────────────────────────────────────
      # `:mango` keeps portal rules written for mango matching.
      env = XDG_CURRENT_DESKTOP, margo:mango
      env = XDG_SESSION_DESKTOP, margo
      env = XDG_SESSION_TYPE,    wayland
      env = NIXOS_OZONE_WL,      1
      env = QT_QPA_PLATFORM,     wayland;xcb

      # ── Startup: the Niri companion stack ─────────────────────────────────
      exec-once = ${pkgs.dbus}/bin/dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
      exec-once = ${wallpaperPkg}/bin/${wallpaperBin}-daemon
      exec-once = ${wallpaperLogin}
      exec-once = eww open bar
      exec-once = dunst
      # NetworkManager tray icon. Margo starts no XDG autostart, which is
      # how Niri gets it; --indicator makes it a StatusNotifierItem for
      # eww's systray (modules/desktops/shared.nix).
      exec-once = ${pkgs.networkmanagerapplet}/bin/nm-applet --indicator
      # Bitwarden in the tray, if its in-app "start at login" is on.
      exec-once = ${bitwardenLogin}
      exec-once = swayosd-server
      # Clipboard history (lib/clipboard-history.nix): the watcher feeds the
      # Ringboard server; Super+Ctrl+V opens the history, floating.
      exec-once = ${clip.waylandWatcher}
      windowrule = isfloating:1,appid:^${clip.appId}$
      # Gantry's screensaver a minute before the lock, as under Niri
      # (users/mj/niri.nix): gone on activity, stopped once gtklock holds.
      exec-once = swayidle -w timeout 240 'steelbore-screensaver start' resume 'steelbore-screensaver stop' timeout 300 'gtklock -d && steelbore-screensaver stop' timeout 360 'mctl dispatch dpms off' resume 'mctl dispatch dpms on' before-sleep 'gtklock -d'
      exec-once = ${pkgs.polkit_gnome}/libexec/polkit-gnome-authentication-agent-1
      exec-once = sh -c "sleep 5 && steelbore-keyring-check"

      # ── Launch ────────────────────────────────────────────────────────────
      # Keys follow the scheme every Bravais session shares
      # (docs/keybindings.md).
      bind = super,Return,spawn,wezterm start
      bind = super,d,spawn,anyrun
      bind = super+shift,d,spawn,rofi -show drun
      bind = super,a,spawn,rofi -show drun
      bind = super+ctrl,b,spawn,wezterm start -- bluetui
      bind = super+shift,b,spawn,overskride
      bind = super+ctrl,a,spawn,wezterm start -- wiremix
      bind = super+ctrl,v,spawn,${clip.waylandGui} toggle
      bind = super+shift,a,spawn,pavucontrol

      # ── Windows ───────────────────────────────────────────────────────────
      bind = super,q,killclient
      bind = super,f,togglefullscreen
      # margo has no maximize action; Super+Shift+F is monocle (one window
      # fills the tag), and Super+T goes back to dwindle.
      bind = super+shift,f,setlayout,monocle
      # Margo turns a client's maximize request into fullscreen, and browsers
      # restore a saved maximized state on every new window, so they opened
      # fullscreen. Ignore their maximize requests; F11 and Super+F still
      # fullscreen them (pkgs/margo/ignore-maximize.patch).
      windowrule = ignore_maximize:1, appid:(?i)^(google-chrome|com\.google\.chrome|chromium|chromium-browser|brave-browser|com\.brave\.browser|microsoft-edge|com\.microsoft\.edge|opera|com\.opera\.opera|browseros|firefox|org\.mozilla\.firefox)([-.].*)?$|^(chrome|brave|msedge)-
      bind = super,v,togglefloating
      # Vim focus keys sit on Super+Alt: plain Super+L locks.
      bind = super+alt,h,focusdir,left
      bind = super+alt,j,focusdir,down
      bind = super+alt,k,focusdir,up
      bind = super+alt,l,focusdir,right
      bind = super,Left,focusdir,left
      bind = super,Down,focusdir,down
      bind = super,Up,focusdir,up
      bind = super,Right,focusdir,right
      bind = super+shift,h,exchange_client,left
      bind = super+shift,j,exchange_client,down
      bind = super+shift,k,exchange_client,up
      bind = super+shift,l,exchange_client,right
      bind = super+shift,Left,exchange_client,left
      bind = super+shift,Down,exchange_client,down
      bind = super+shift,Up,exchange_client,up
      bind = super+shift,Right,exchange_client,right
      bind = super+ctrl,h,movewin,-40,0
      bind = super+ctrl,j,movewin,0,40
      bind = super+ctrl,k,movewin,0,-40
      bind = super+ctrl,l,movewin,40,0
      bind = super+ctrl+shift,h,resizewin,-40,0
      bind = super+ctrl+shift,j,resizewin,0,40
      bind = super+ctrl+shift,k,resizewin,0,-40
      bind = super+ctrl+shift,l,resizewin,40,0
      bind = super,Tab,focusstack,1
      bind = super+shift,Tab,focusstack,-1
      bind = super,z,zoom
      bind = super+ctrl,s,sticky_window
      bind = alt,Tab,mru_next
      bind = alt+shift,Tab,mru_prev
      mousebind = super,lmb,moveresize,curmove
      mousebind = super,rmb,moveresize,curresize

      # ── Tags 1-9 (bitmask arguments) ──────────────────────────────────────
      bind = super,1,view,1
      bind = super,2,view,2
      bind = super,3,view,4
      bind = super,4,view,8
      bind = super,5,view,16
      bind = super,6,view,32
      bind = super,7,view,64
      bind = super,8,view,128
      bind = super,9,view,256
      bind = super,0,view,4294967295
      bind = super+shift,1,tag,1
      bind = super+shift,2,tag,2
      bind = super+shift,3,tag,4
      bind = super+shift,4,tag,8
      bind = super+shift,5,tag,16
      bind = super+shift,6,tag,32
      bind = super+shift,7,tag,64
      bind = super+shift,8,tag,128
      bind = super+shift,9,tag,256
      bind = super,Page_Up,viewtoleft
      bind = super,Page_Down,viewtoright
      bind = super+ctrl,Left,viewtoleft
      bind = super+ctrl,Right,viewtoright
      bind = super+ctrl,Page_Up,tagtoleft
      bind = super+ctrl,Page_Down,tagtoright
      gesturebind = NONE,left,3,viewtoright
      gesturebind = NONE,right,3,viewtoleft
      # Overview gestures, the cross-session scheme in docs/keybindings.md:
      # 3-finger up (GNOME) and 4-finger up/down (Niri, Plasma).
      gesturebind = NONE,up,3,toggle_overview
      gesturebind = NONE,up,4,toggle_overview
      gesturebind = NONE,down,4,toggle_overview
      # Thumb buttons switch tags, as on COSMIC and in every dwindle
      # session (Niri, which scrolls, moves a column instead): back
      # (BTN_SIDE, mouse:275) goes RIGHT and forward (BTN_EXTRA, mouse:276)
      # goes LEFT, the direction modules/desktops/mouse-workspace-nav.nix
      # uses; keep them in step. Bound without a modifier, so apps lose
      # back/forward on these buttons (the same trade niri makes).
      # Super+wheel switches tags too.
      mousebind = NONE,mouse:275,viewtoright
      mousebind = NONE,mouse:276,viewtoleft
      axisbind = super,UP,viewtoleft
      axisbind = super,DOWN,viewtoright

      # ── Layout ────────────────────────────────────────────────────────────
      bind = super,space,cyclekblayout
      bind = super+ctrl,space,switch_layout
      bind = super,t,setlayout,dwindle
      bind = super+shift,t,setlayout,tile
      bind = super,s,setlayout,scroller
      bind = super,m,setlayout,monocle
      bind = super+ctrl,g,setlayout,grid
      bind = super,r,switch_proportion_preset
      bind = super+shift,r,set_proportion,0.500
      bind = super+shift,g,togglegaps
      # Super+W opens the overview, as in every session; groups toggle on
      # Super+Ctrl+W, beside Super+E / Super+Ctrl+E.
      bind = super,w,toggle_overview
      bind = super+ctrl,w,togglegroup
      bind = super,e,changegroupactive,next
      bind = super+ctrl,e,changegroupactive,prev

      # ── Scratchpad ────────────────────────────────────────────────────────
      # The drop-down terminal (lib/dropdown-terminal.nix): Super+` in
      # every session; Super+Ctrl+Return, Margo's own scratchpad key,
      # stays beside them. The rule docks it to the top edge
      # (pkgs/margo/dropdown-scratchpad.patch clamps the offset).
      windowrule = isnamedscratchpad:1,isfloating:1,width:100%,height:${toString dropdown.heightPercent}%,offsety:-100000,appid:^${dropdown.appId}$
      bind = super,grave,toggle_named_scratchpad,^${dropdown.appId}$,none,${dropdown.command}
      bind = super+ctrl,Return,toggle_named_scratchpad,^${dropdown.appId}$,none,${dropdown.command}
      bind = super+ctrl,Escape,unscratchpad

      # ── Screenshots ───────────────────────────────────────────────────────
      bind = NONE,Print,spawn,sh -c 'grim -g "$(slurp)" - | wl-copy'
      bind = shift,Print,spawn,sh -c 'grim - | wl-copy'

      # ── Hardware keys (same helpers as Niri) ──────────────────────────────
      bind = NONE,XF86MonBrightnessUp,spawn,swayosd-client --brightness raise
      bind = NONE,XF86MonBrightnessDown,spawn,swayosd-client --brightness lower
      bind = NONE,XF86AudioRaiseVolume,spawn,swayosd-client --output-volume raise
      bind = NONE,XF86AudioLowerVolume,spawn,swayosd-client --output-volume lower
      bind = NONE,XF86AudioMute,spawn,swayosd-client --output-volume mute-toggle
      bind = NONE,XF86AudioMicMute,spawn,swayosd-client --input-volume mute-toggle
      bind = NONE,XF86AudioPlay,spawn,playerctl play-pause
      bind = NONE,XF86AudioNext,spawn,playerctl next
      bind = NONE,XF86AudioPrev,spawn,playerctl previous
      bind = NONE,XF86AudioStop,spawn,playerctl stop
      # F11 (XF86KbdLightOnOff) is left unbound on purpose: it opens the
      # keyboard settings only in the desktops (docs/keybindings.md); the
      # backlight is Fn+Space, in the firmware. F12, the star key
      # (XF86Favorites), opens the saved browser, and Shift+F12 picks it.
      bind = NONE,XF86Favorites,spawn,steelbore-browser open
      bind = shift,XF86Favorites,spawn,steelbore-browser pick
      bind = NONE,XF86Bluetooth,spawn,steelbore-bt-toggle
      bind = NONE,XF86RFKill,spawn,steelbore-airplane-toggle

      # ── System ────────────────────────────────────────────────────────────
      bind = super,l,spawn,gtklock
      bind = super+shift,c,spawn,steelbore-caffeine
      bind = super+ctrl,t,spawn,steelbore-touchpad-toggle toggle
      bind = super+shift,u,spawn,steelbore-keyring-unlock
      bind = super,F10,dpms,toggle
      bind = super+ctrl,r,reload_config
      bind = super+shift,e,quit
      # The bind lines of this file, as Niri's Mod+Shift+/ hotkey overlay.
      bind = super+shift,slash,spawn,wezterm start --class steelbore-keys -- sh -c "grep -E '^ *(bind|mousebind|gesturebind) =' ~/.config/margo/config.conf | sed 's/^ *//' | less"
    '';
  };
}
