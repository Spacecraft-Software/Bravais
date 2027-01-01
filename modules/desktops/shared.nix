# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Shared bare-WM desktop services
#
# Config and helper wrappers consumed by BOTH bare window managers (Niri and
# LeftWM) live here, so disabling one WM cannot silently strip the other's
# config. First occupants: the dunst notification theme (dunst is spawned by
# Niri's spawn-at-startup AND LeftWM's session script) and the steelbore-*
# shell wrappers that both sessions' key binds call (rfkill toggles, caffeine,
# keyboard-backlight cycle, X11 OSD for LeftWM). steelbore-caffeine alone is
# also installed for Plasma and COSMIC, which bind the same key to it.
{
  config,
  lib,
  pkgs,
  steelborePalette,
  ...
}:

let
  # The bare compositors/WMs that run the shared dunst/eww/helper stack
  # rather than a desktop environment's own.
  bareWm =
    config.steelbore.desktops.leftwm.enable
    || config.steelbore.desktops.niri.enable
    || config.steelbore.desktops.margo.enable;

  # Bluetooth state detector — emits one of `off | on | connected` so the
  # Eww bar (bt/bt_state defpolls) and the toggle OSD share one truth
  # source. `off` = adapter powered down (rfkill only if BlueZ is silent); `on` = radio up but no device
  # reports Connected: yes; `connected` = at least one paired device is
  # linked right now. Iterating `bluetoothctl info` per device is the
  # portable BlueZ way — there is no single built-in "is anything
  # connected?" query. Heavier than a pure rfkill check, but only the
  # known-device list (typically 1–3 entries) is walked every 5 s.
  btState = pkgs.writeShellScriptBin "steelbore-bt-state" ''
    set -eu
    # BlueZ's adapter power is what the desktop settings panels (GNOME,
    # COSMIC, Plasma) show and toggle, so it is the first word. rfkill alone
    # disagreed with them: a ThinkPad lists more than one bluetooth rfkill
    # entry (hci0 and tpacpi), and any blocked one made the bar read "off"
    # while the adapter was powered. Only when BlueZ gives no answer (no
    # daemon, no adapter) does rfkill decide.
    show=$(${pkgs.coreutils}/bin/timeout 2 ${pkgs.bluez}/bin/bluetoothctl show 2>/dev/null || true)
    if echo "$show" | grep -q "Powered: yes"; then
      :
    elif echo "$show" | grep -q "Powered:"; then
      echo off
      exit 0
    else
      rfkill_out=$(${pkgs.util-linux}/bin/rfkill list bluetooth 2>/dev/null || true)
      if [ -z "$rfkill_out" ] || echo "$rfkill_out" | grep -qE "(Soft|Hard) blocked: yes"; then
        echo off
        exit 0
      fi
    fi
    devices=$(${pkgs.bluez}/bin/bluetoothctl devices 2>/dev/null | ${pkgs.gawk}/bin/awk '{print $2}' || true)
    for addr in $devices; do
      if [ -z "$addr" ]; then continue; fi
      if ${pkgs.bluez}/bin/bluetoothctl info "$addr" 2>/dev/null | grep -q "Connected: yes"; then
        echo connected
        exit 0
      fi
    done
    echo on
  '';

  # Radio toggles for the dedicated Bluetooth / airplane-mode keys.
  # rfkill works rootless: /dev/rfkill carries a systemd `uaccess` ACL for
  # the active-session user. Feedback goes through dunstify (dunst is
  # spawned by both sessions), since swayosd has no OSD for radio state.
  # `-r` reuses a fixed notification id so repeated presses replace
  # rather than stack. The off branch uses critical urgency so dunst
  # renders it in red oxide (the dunstrc urgency_critical palette) — the
  # toggle-off event is now as unmistakable as the toggle-on one.
  # Own Bluetooth popup icons: plain SVGs in the Steelbore palette, drawn by
  # dunst. Bare WMs only; COSMIC's OSD is cosmic-osd (modules/core/nix.nix).
  btIconOn = pkgs.writeText "steelbore-bluetooth-on.svg" ''
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="48" height="48">
      <path d="M6.5 7.5l11 9-5.5 4.5V3l5.5 4.5-11 9" fill="none" stroke="${steelborePalette.accent}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
    </svg>
  '';
  btIconOff = pkgs.writeText "steelbore-bluetooth-off.svg" ''
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="48" height="48">
      <path d="M6.5 7.5l11 9-5.5 4.5V3l5.5 4.5-11 9" fill="none" stroke="${steelborePalette.error}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" opacity="0.55"/>
      <path d="M3 3l18 18" stroke="${steelborePalette.error}" stroke-width="2.4" stroke-linecap="round"/>
    </svg>
  '';
  btToggle = pkgs.writeShellScriptBin "steelbore-bt-toggle" ''
    # Flip what the bar and the settings panels show (adapter power), not
    # rfkill entry by entry, which could leave the two disagreeing.
    if [ "$(${btState}/bin/steelbore-bt-state)" = "off" ]; then
      ${pkgs.util-linux}/bin/rfkill unblock bluetooth
      sleep 0.3
      ${pkgs.bluez}/bin/bluetoothctl power on >/dev/null 2>&1 || true
    else
      ${pkgs.bluez}/bin/bluetoothctl power off >/dev/null 2>&1 || true
    fi
    # Settle delay ensures the check below reads the *post*-toggle state.
    sleep 0.3
    if [ "$(${btState}/bin/steelbore-bt-state)" = "off" ]; then
      ${pkgs.dunst}/bin/dunstify -a Bluetooth -r 9911 -u critical -i ${btIconOff} "Bluetooth Off"
    else
      ${pkgs.dunst}/bin/dunstify -a Bluetooth -r 9911 -u normal -i ${btIconOn} "Bluetooth On"
    fi
  '';
  # Wi-Fi radio on/off for the bar's network indicator (right click). Goes
  # through NetworkManager rather than rfkill so NM's own state stays the
  # source of truth. Same fixed-id dunst feedback as the toggles above. A bar
  # click must start it with `setsid -f`: eww kills a click command still
  # running after 200 ms, which would swallow the notification.
  wifiToggle = pkgs.writeShellScriptBin "steelbore-wifi-toggle" ''
    nmcli=${pkgs.networkmanager}/bin/nmcli
    if [ "$($nmcli radio wifi)" = enabled ]; then
      $nmcli radio wifi off
      ${pkgs.dunst}/bin/dunstify -a Wi-Fi -r 9914 -u critical -i network-wireless-disabled "Wi-Fi Off"
    else
      $nmcli radio wifi on
      ${pkgs.dunst}/bin/dunstify -a Wi-Fi -r 9914 -u normal -i network-wireless "Wi-Fi On"
    fi
  '';
  # The eww bars' power button (last on the bar, PRD §6.5): the session
  # actions COSMIC's power applet and Plasma's Leave screen offer, picked in
  # rofi, which every bare WM already ships for its app menu. Lock runs the
  # session's own locker — xss-lock answers logind's lock signal on X11
  # (LeftWM, the same `loginctl lock-session` as its Mod+L), gtklock on the
  # Wayland WMs, whose swayidle does not listen for it. Log out ends the
  # logind session, so greetd comes back, as Super+Shift+E does.
  powerMenu = pkgs.writeShellScriptBin "steelbore-power-menu" ''
    choice=$(printf '%s\n' Lock "Log out" Suspend Restart "Power off" \
      | rofi -dmenu -i -p Power -no-custom) || exit 0
    case "$choice" in
      Lock)
        if [ "''${XDG_SESSION_TYPE:-}" = x11 ]; then
          loginctl lock-session
        else
          gtklock -d
        fi
        ;;
      # The bar inherits the session's id; logind's display session is the
      # fallback should the variable be missing.
      "Log out")
        loginctl terminate-session \
          "''${XDG_SESSION_ID:-$(loginctl show-user "$(id -u)" -p Display --value)}"
        ;;
      Suspend) systemctl suspend ;;
      Restart) systemctl reboot ;;
      "Power off") systemctl poweroff ;;
    esac
  '';
  airplaneToggle = pkgs.writeShellScriptBin "steelbore-airplane-toggle" ''
    ${pkgs.util-linux}/bin/rfkill toggle all
    if ${pkgs.util-linux}/bin/rfkill list wlan | grep -q "Soft blocked: yes"; then
      ${pkgs.dunst}/bin/dunstify -a Airplane -r 9912 -i airplane-mode "Airplane Mode On"
    else
      ${pkgs.dunst}/bin/dunstify -a Airplane -r 9912 -i network-wireless "Airplane Mode Off"
    fi
  '';

  tt = import ../../lib/terminal-theme.nix steelborePalette;

  steelborePkgs = import ../../pkgs {
    inherit pkgs;
    steelboreToml = steelborePalette.tomlFile;
  };

  # Each desktop environment's own session target (the same three Escape
  # Pod's session unit binds to, modules/desktops/mouse-workspace-nav.nix).
  desktopSessionTargets = [
    "gnome-session-initialized.target"
    "cosmic-session.target"
    "plasma-core.target"
  ];

  # The screensaver window: Gantry's `saver run` (the greeter's clock, art
  # and background effect, in the active theme from SPACECRAFT_THEME) in a
  # WezTerm of its own. This config is the whole of that WezTerm's setup, so
  # the user's own terminal settings never leak in: fullscreen from the first
  # frame (no compositor window rule needed in any session), no tab bar,
  # padding or translucency, and the window closes however Gantry exits, as
  # it exits non-zero when stopped by a signal.
  saverWezterm = pkgs.writeText "steelbore-screensaver.lua" ''
    local wezterm = require 'wezterm'
    local config = wezterm.config_builder()
    config.font = wezterm.font '${tt.theme.font}'
    config.font_size = 12.0
    config.enable_tab_bar = false
    config.window_decorations = 'NONE'
    config.window_padding = { left = 0, right = 0, top = 0, bottom = 0 }
    config.window_background_opacity = 1.0
    config.colors = { background = '${steelborePalette.background}' }
    config.exit_behavior = 'Close'
    config.audible_bell = 'Disabled'
    config.check_for_updates = false
    wezterm.on('gui-startup', function(cmd)
      local _, _, window = wezterm.mux.spawn_window(cmd or {})
      window:gui_window():toggle_fullscreen()
    end)
    return config
  '';

  # `steelbore-screensaver start|stop` — what the idle daemons run
  # (swayidle in users/mj/niri.nix and users/mj/margo.nix, steelbore-idle-saver
  # under GNOME, Plasma and COSMIC, below): start shows the screensaver,
  # stop ends it. --always-new-process keeps it out of the user's running
  # WezTerm, so stopping it can never close a real terminal; the PID file
  # makes start idempotent and stop exact. Any key, click or mouse move ends
  # it too (Gantry exits on input). Nothing starts while Caffeine is on.
  # LeftWM shows the same screensaver inside xsecurelock instead (#45).
  screensaver = pkgs.writeShellScriptBin "steelbore-screensaver" ''
    runtime="''${XDG_RUNTIME_DIR:-/tmp}"
    pidfile="$runtime/steelbore-screensaver.pid"
    case "''${1:-start}" in
      start)
        [ -e "$runtime/steelbore-caffeine.active" ] && exit 0
        if [ -s "$pidfile" ] && kill -0 "$(cat "$pidfile")" 2>/dev/null; then
          exit 0
        fi
        ${pkgs.wezterm}/bin/wezterm --config-file ${saverWezterm} start \
          --always-new-process --class steelbore-screensaver \
          -- ${lib.getExe config.services.gantry.package} saver run &
        echo "$!" > "$pidfile"
        ;;
      stop)
        if [ -s "$pidfile" ]; then
          kill "$(cat "$pidfile")" 2>/dev/null || true
          rm -f "$pidfile"
        fi
        ;;
      *)
        echo "usage: steelbore-screensaver start|stop" >&2
        exit 2
        ;;
    esac
  '';

  # X11 idle timers for the LeftWM session (CONSTRAINTS.md #45), mirroring
  # Niri's swayidle config in users/mj/niri.nix: lock at 300 s, monitors off
  # at 360 s. The X server's screensaver fires at 300 s and xss-lock (started
  # by leftwm-session-inner, modules/login/default.nix) runs xsecurelock on it;
  # DPMS powers the panel off at 360 s. With the Caffeine flag present both
  # timers are cleared instead, so one command applies whichever state the
  # flag records — at session start and on every Caffeine toggle.
  xIdle = pkgs.writeShellScriptBin "steelbore-x-idle" ''
    xset=${pkgs.xset or pkgs.xorg.xset}/bin/xset
    if [ -e "''${XDG_RUNTIME_DIR:-/tmp}/steelbore-caffeine.active" ]; then
      "$xset" s off
      "$xset" -dpms
    else
      "$xset" s 300
      "$xset" +dpms
      "$xset" dpms 0 0 360
    fi
  '';

  # Caffeine — keep the machine awake on demand. One toggle for every
  # session, bound to Mod+Shift+C in Niri, LeftWM, Plasma and COSMIC; each
  # session has its own idle owner, so the toggle works through all of them:
  #   - Niri: swayidle (auto lock + screen-off, users/mj/niri.nix). SIGSTOP
  #     pauses it so its idle timers stop advancing; SIGCONT resumes them.
  #   - LeftWM: xss-lock is the idle locker, so steelbore-x-idle clears or
  #     restores the X server's screensaver and DPMS timers.
  #   - Plasma and COSMIC: neither runs swayidle or xss-lock. Instead
  #     kde-inhibit holds an inhibition for as long as it lives, and turning
  #     Caffeine off kills it. Plasma gets the PowerManagement and ScreenSaver
  #     inhibits, the same pair its battery applet's manual block takes.
  #     COSMIC gets only the ScreenSaver inhibit, the one cosmic-idle honours.
  #     Each daemon drops an inhibit when its holder leaves the bus, so a
  #     crashed holder cannot leave the machine stuck awake.
  # This cannot flip the Plasma applet's checkbox or the COSMIC Caffeine
  # applet: both keep their inhibit inside their own process and expose no
  # control. Plasma lists this one under "applications blocking sleep".
  # State is tracked by a runtime-dir flag; dunstify reports the new state
  # (to dunst, or to Plasma's and COSMIC's own notification servers).
  caffeineToggle = pkgs.writeShellScriptBin "steelbore-caffeine" ''
    state="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-caffeine.active"
    holder="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-caffeine.holder"
    # Re-applies the X timers for the new flag state; only where xss-lock
    # runs, i.e. a LeftWM session (Niri's Xwayland has no idle locker).
    apply_x() {
      if ${pkgs.procps}/bin/pgrep -u "$(id -u)" -x xss-lock >/dev/null; then
        ${xIdle}/bin/steelbore-x-idle
      fi
    }
    # setsid gives the holder its own process group, so stopping it also
    # stops the `sleep` it runs and nothing is left orphaned.
    hold_start() {
      case "''${XDG_CURRENT_DESKTOP:-}" in
        *KDE*) what="--power --screenSaver" ;;
        *COSMIC*) what="--screenSaver" ;;
        *) return 0 ;;
      esac
      # shellcheck disable=SC2086 # $what is two flags on purpose
      ${pkgs.util-linux}/bin/setsid         ${pkgs.kdePackages.kde-cli-tools}/bin/kde-inhibit $what         ${pkgs.coreutils}/bin/sleep infinity </dev/null >/dev/null 2>&1 &
      echo "$!" > "$holder"
    }
    hold_stop() {
      if [ -e "$holder" ]; then
        kill -TERM -- "-$(cat "$holder")" 2>/dev/null || true
        rm -f "$holder"
      fi
    }
    # dunst replaces by a fixed ID. Plasma's and COSMIC's servers do not: a
    # replace of an ID whose popup already expired updates the history entry
    # silently, so only the first toggle was ever shown. There, close the last
    # one and post a fresh one, remembering the ID the server handed back.
    notify() {
      case "''${XDG_CURRENT_DESKTOP:-}" in
        *KDE*|*COSMIC*)
          last="''${XDG_RUNTIME_DIR:-/tmp}/steelbore-caffeine.notification"
          if [ -s "$last" ]; then
            ${pkgs.dunst}/bin/dunstify -C "$(cat "$last")" || true
          fi
          ${pkgs.dunst}/bin/dunstify -p -a Caffeine -i "$1" "$2" > "$last" || true
          ;;
        *) ${pkgs.dunst}/bin/dunstify -a Caffeine -r 9913 -i "$1" "$2" ;;
      esac
    }
    if [ -e "$state" ]; then
      ${pkgs.procps}/bin/pkill -CONT -x swayidle || true
      hold_stop
      rm -f "$state"
      apply_x
      notify caffeine-cup-empty "Caffeine off — idle lock/blank resumed"
    else
      ${pkgs.procps}/bin/pkill -STOP -x swayidle || true
      hold_start
      : > "$state"
      apply_x
      notify caffeine-cup-full "Caffeine on — staying awake"
    fi
  '';

  # Keyboard-backlight cycle. Cycles tpacpi::kbd_backlight 0→1→2→0. No key
  # runs it now: the T490s's XF86KbdLightOnOff key (F11) opens the keyboard
  # settings in GNOME, Plasma and COSMIC and does nothing in the WMs, and the
  # firmware's Fn+Space sets the backlight by itself; kept for scripts and
  # keyboards that need it. The brightnessctl udev
  # rule (below) makes /sys/class/leds/tpacpi::kbd_backlight/brightness
  # group-writable (input), so this runs rootless.
  kbdLightCycle = pkgs.writeShellScriptBin "steelbore-kbd-light-cycle" ''
    dev=tpacpi::kbd_backlight
    cur=$(cat "/sys/class/leds/$dev/brightness")
    max=$(cat "/sys/class/leds/$dev/max_brightness")
    echo $(( (cur + 1) % (max + 1) )) > "/sys/class/leds/$dev/brightness"
  '';

  # Output-scale stepper — walks the focused output's scale one rung along
  # the 1.0…2.0 fractional ladder over niri's IPC and reports the result via
  # dunst. Bound to Mod+Shift+Minus/Equal in users/mj/niri.nix. `niri msg
  # output … scale` is a *temporary* change: niri forgets it on the next
  # config reload, so the persistent value is the `output "eDP-1"` block in
  # that same file and this is the preview control for it. Snaps to the
  # nearest rung first because niri's `auto` scale can land anywhere.
  outputScale = pkgs.writers.writeNuBin "steelbore-output-scale" ''
    # SPDX-License-Identifier: GPL-3.0-or-later
    # Steelbore Bravais — step the focused output's scale up or down.
    const STEPS = [1.0 1.25 1.5 1.75 2.0]

    # Move the focused output one rung along the scale ladder
    def main [
        direction: string # "up" or "down"
    ] {
        let out = (^niri msg --json focused-output | from json)
        let cur = ($out.logical.scale | into float)
        let idx = (
            $STEPS
            | enumerate
            | each { |r| { index: $r.index dist: (($r.item - $cur) | math abs) } }
            | sort-by dist
            | first
            | get index
        )
        let last = (($STEPS | length) - 1)
        let next = (match $direction {
            "up" => ([($idx + 1) $last] | math min)
            "down" => ([($idx - 1) 0] | math max)
            _ => { error make { msg: $"unknown direction '($direction)': expected up or down" } }
        })
        let scale = ($STEPS | get $next)
        ^niri msg output $out.name scale $scale
        # Physical pixels are invariant; report the new logical size.
        let width = ($out.logical.width * $cur / $scale | math round)
        let height = ($out.logical.height * $cur / $scale | math round)
        (^${pkgs.dunst}/bin/dunstify -a Scale -r 9914 -i video-display
            $"Scale ($scale)" $"($out.name): ($width)x($height) logical")
    }
  '';

  # Keyboard-layout state — emits the active layout's display name (e.g.
  # "English (US)" / "Arabic" on Niri and Margo, or the xkb layout code on
  # X11). Backs the Eww language indicator (both eww.nix and leftwm.nix).
  # Niri: `niri msg --json keyboard-layouts` reports the configured layout
  # names plus which index is active — parsed with jaq (already a system
  # package, modules/packages/system.nix). Margo: `mctl get keyboard-layout`
  # over $MARGO_SOCKET; `mctl` by bare name (margo.nix installs it) so this
  # script never drags the compositor into a closure without Margo. Margo
  # fills the name on the first key event only, so until then the first
  # `xkb_rules_layout` code in its config stands in. Without this branch
  # Margo fell through to xkb-switch, which cannot read Xwayland's
  # keyboard, and the bar showed "??". LeftWM/X11: xkb toggle state
  # lives in the X server itself, not a config file, so a *live* read needs
  # xkb-switch (-p prints the active layout) rather than `setxkbmap -query`
  # (which only echoes the static config, not which of the two is active).
  #
  # `--code` prints the short lowercase code instead ("us", "ar"), the
  # spelling Plasma and COSMIC show in their panels; the eww bars use it so
  # every session labels the layout the same way.
  layoutState = pkgs.writeShellScriptBin "steelbore-layout-state" ''
    set -eu
    layout_name() {
    # A Niri that answers, not a set NIRI_SOCKET: the variable outlives a
    # Niri session in the systemd user environment (dropdown-terminal.nix).
    if [ -S "''${NIRI_SOCKET:-}" ] \
      && ${pkgs.niri}/bin/niri msg version >/dev/null 2>&1; then
      ${pkgs.niri}/bin/niri msg --json keyboard-layouts 2>/dev/null \
        | ${pkgs.jaq}/bin/jaq -r '.names[.current_idx] // "??"' 2>/dev/null || echo "??"
    elif [ -n "''${MARGO_SOCKET:-}" ]; then
      name=$(mctl get keyboard-layout 2>/dev/null \
        | ${pkgs.jaq}/bin/jaq -r '.keyboard_layout // ""' 2>/dev/null || true)
      if [ -z "$name" ]; then
        name=$(${pkgs.gnused}/bin/sed -n \
          's/^[[:space:]]*xkb_rules_layout[[:space:]]*=[[:space:]]*\([^,[:space:]]*\).*/\1/p' \
          "''${XDG_CONFIG_HOME:-$HOME/.config}/margo/config.conf" 2>/dev/null | head -n 1 || true)
      fi
      echo "''${name:-??}"
    else
      ${pkgs.xkb-switch}/bin/xkb-switch -p 2>/dev/null || echo "??"
    fi
    }
    name=$(layout_name)
    if [ "''${1:-}" = --code ]; then
      # Niri and Margo report display names, xkb-switch an XKB code
      # (possibly with a variant, "us(intl)"); the code is the layout part.
      case "$name" in
        *Arabic* | ara* | ar) echo ar ;;
        *"English (US)"* | us | us\(*) echo us ;;
        *) printf '%s\n' "''${name%%(*}" | ${pkgs.coreutils}/bin/tr -d ' ' \
             | ${pkgs.coreutils}/bin/tr '[:upper:]' '[:lower:]' ;;
      esac
    else
      printf '%s\n' "$name"
    fi
  '';

  # Workspaces for the Niri and Margo eww bar (users/mj/eww.nix), which have
  # no panel of their own to show them; LeftWM's bar gets its tags from
  # leftwm-state instead.
  #
  #   steelbore-bar-workspaces listen   one JSON array per change, for a
  #                                     `deflisten`: [{"idx":1,"focused":
  #                                     true,"busy":true}, ...]
  #   steelbore-bar-workspaces focus N  switch to workspace / tag N
  #
  # Niri: the workspaces of the focused output, re-read on every event of
  # `niri msg event-stream` that names workspaces or windows. Margo: tags 1-9
  # of the active output from `mctl get state` (busy = a client carries the
  # tag's bit), re-read on every `mctl watch state` frame and once a second
  # when the stream is down. An array is printed only when it changed.
  # `niri` and `mctl` come from PATH: each compositor's own copy matches its
  # IPC, and this never pulls a compositor into a closure without it.
  barWorkspaces = pkgs.writeShellScriptBin "steelbore-bar-workspaces" ''
    set -u
    jaq=${pkgs.jaq}/bin/jaq

    # Asked once: the variable outlives a Niri session in the systemd user
    # environment, so only a Niri that answers counts (dropdown-terminal.nix).
    niri=false
    if [ -S "''${NIRI_SOCKET:-}" ] && niri msg version >/dev/null 2>&1; then
      niri=true
    fi

    current() {
      if [ "$niri" = true ]; then
        niri msg -j workspaces 2>/dev/null | $jaq -c '
          ([.[] | select(.is_focused) | .output][0]) as $o
          | [.[] | select(.output == $o)] | sort_by(.idx)
          | map({idx, focused: .is_active, busy: (.active_window_id != null)})'
      elif [ -n "''${MARGO_SOCKET:-}" ]; then
        mctl get state 2>/dev/null | $jaq -c '
          ([.outputs[] | select(.active)][0] // .outputs[0]) as $o
          | ($o.active_tag_mask // 0) as $m
          | [.clients[] | select(.monitor == $o.name) | .tags] as $ct
          | [range(1; (.tag_count // 9) + 1) as $i
             | (reduce range(1; $i) as $_ (1; . * 2)) as $bit
             | {idx: $i,
                focused: ((($m / $bit) | floor) % 2 == 1),
                busy: ([$ct[] | select(((. / $bit) | floor) % 2 == 1)] | length > 0)}]'
      fi
    }

    last=""
    emit() {
      now=$(current) || return 0
      [ -n "$now" ] || return 0
      if [ "$now" != "$last" ]; then
        printf '%s\n' "$now"
        last=$now
      fi
    }

    case "''${1:-}" in
      listen)
        emit
        if [ "$niri" = true ]; then
          while :; do
            niri msg -j event-stream 2>/dev/null | while IFS= read -r ev; do
              case "$ev" in
                *Workspace* | *Window*) emit ;;
              esac
            done
            sleep 1
          done
        elif [ -n "''${MARGO_SOCKET:-}" ]; then
          while :; do
            mctl watch state 2>/dev/null | while IFS= read -r _; do emit; done
            sleep 1
            emit
          done
        fi
        ;;
      focus)
        n=''${2:?workspace number}
        if [ "$niri" = true ]; then
          niri msg action focus-workspace "$n"
        elif [ -n "''${MARGO_SOCKET:-}" ]; then
          mctl tags "$((1 << (n - 1)))"
        fi
        ;;
      *)
        echo "usage: steelbore-bar-workspaces listen | focus N" >&2
        exit 2
        ;;
    esac
  '';

  # Keyring helpers, split in two on purpose.
  #
  # The old single `steelbore-keyring-unlock` conflated "open the keyring" with
  # "tell me whether the keyring is sane". Only the second is routinely useful:
  # greetd authenticates by password (modules/hardware/fingerprint.nix pins
  # `greetd.fprintAuth = false`), so pam_gnome_keyring auto-unlocks at login and
  # the keyring is normally already open. The unlock path is a rescue, not a
  # routine.
  #
  # It also piped the password into `gnome-keyring-daemon --unlock --replace`.
  # `--replace` KILLS the PAM-seeded daemon and takes over org.freedesktop.secrets:
  # every client holding an open Secret.Session has its object vaporised, which
  # is precisely the shape of the "No such secret item at path" failure the probe
  # below was written to detect. Read the gnome-keyring source before reaching
  # for that flag again: `--unlock` WITHOUT `--replace` is not an alternative
  # either -- discover_other_daemon() runs only for `--start`/`--replace`
  # (daemon/gkd-main.c), so a bare `--unlock` starts a RIVAL daemon rather than
  # handing the password to the running one, and `--start` + `--unlock` is
  # rejected outright in-code.
  #
  # The supported route is the Secret Service Unlock prompt, driven below.

  # Read-only diagnosis. No password, no prompt, no side effects -- safe to run
  # unattended at session start, which is the point: the 2026-07-25 failure was
  # invisible until browsers had already destroyed their own keys.
  #
  # Three distinct failure modes, in the order they bite:
  #
  #   1. No `default` alias at all. ReadAlias returns "/" and every
  #      Chromium-family lookup fails outright. The previous version reported
  #      SUCCESS here: `locked` came back empty and the `= "true"` test simply
  #      did not match, so it fell through to "Keyring unlocked".
  #   2. The alias points at the WRONG collection. Chromium-family Safe Storage
  #      keys resolve through the *default* alias, not through "login". On
  #      2026-08-18 `~/.local/share/keyrings/default` said "Default" -- a
  #      107-byte, zero-item keyring auto-created moments earlier -- while the
  #      real data lived elsewhere. The previous version checked only the
  #      alias's lock state, never its identity, so this passed.
  #   3. The alias is correct AND unlocked and it is STILL broken: a collection
  #      can index an item that no longer materialises on the bus. Every lookup
  #      that would match fails with "No such secret item at path: ..." instead
  #      of returning a result. Chromium reads that as "no key exists", mints a
  #      fresh Safe Storage key, and silently invalidates every stored cookie
  #      and password. Checks 1 and 2 stayed green through exactly that failure
  #      on 2026-07-25, which is why the probe exists.
  #
  # Exit codes: 0 ok, 2 locked, 3 no/wrong alias, 4 dangling items.
  keyringCheck = pkgs.writeShellScriptBin "steelbore-keyring-check" ''
    set -u
    notify=1
    [ "''${1:-}" = "--quiet" ] && notify=0

    # $1=urgency $2=icon $3=summary $4=body. Also prints, so the script is
    # usable from a terminal and legible in `journalctl`.
    say() {
      printf '%s: %s\n' "$3" "$4"
      if [ "$notify" = 1 ]; then
        ${pkgs.dunst}/bin/dunstify -a Keyring -u "$1" -r 9914 -i "$2" "$3" "$4" || true
      fi
    }

    default_coll=$(${pkgs.systemd}/bin/busctl --user call org.freedesktop.secrets \
      /org/freedesktop/secrets org.freedesktop.Secret.Service ReadAlias s default \
      2>/dev/null | ${pkgs.coreutils}/bin/cut -d'"' -f2)

    if [ -z "$default_coll" ] || [ "$default_coll" = "/" ]; then
      say critical dialog-error "Keyring: no default collection" \
        "The 'default' alias is unset — browsers cannot resolve a Safe Storage key at all. See USER_MANUAL 7.7 for the repair."
      exit 3
    fi

    case "$default_coll" in
      */collection/login) ;;
      *)
        say critical dialog-warning "Keyring: default is not 'login'" \
          "The default alias points at $default_coll. Chromium-family Safe Storage keys live behind this alias and will not reach the login keyring."
        exit 3
        ;;
    esac

    locked=$(${pkgs.systemd}/bin/busctl --user get-property org.freedesktop.secrets \
      "$default_coll" org.freedesktop.Secret.Collection Locked 2>/dev/null \
      | ${pkgs.coreutils}/bin/cut -d' ' -f2)
    if [ "$locked" = "true" ]; then
      say critical dialog-warning "Keyring: default collection locked" \
        "Browsers cannot reach their Safe Storage keys. Unlock with Mod+Shift+U (steelbore-keyring-unlock)."
      exit 2
    fi

    # A browser that has simply never run yields no match and no error -- only
    # the dangling case writes this message to stderr, so match on the message
    # rather than on the exit status. NOTE: this matches an unstructured
    # libsecret string and is therefore version-fragile; it earned its place by
    # catching the 2026-07-25 failure that both checks above missed.
    broken=""
    for probe in "application chrome" "application brave" "application chromium" \
                 "app_id com.opera.Opera"; do
      # shellcheck disable=SC2086 -- probe is an attribute/value pair, split intentionally
      err=$(${pkgs.libsecret}/bin/secret-tool search --all $probe 2>&1 >/dev/null)
      case "$err" in
        *"No such secret item at path"*) broken="$broken ''${probe#* }" ;;
      esac
    done

    if [ -n "$broken" ]; then
      say critical dialog-warning "Keyring: dangling item(s) —''${broken}" \
        "These lookups fail with 'No such secret item'. Affected browsers will mint a NEW Safe Storage key on next launch and drop every saved login. Rebuild the login keyring before starting them."
      exit 4
    fi

    say low changes-allow "Keyring OK" "default -> $default_coll, unlocked, no dangling items."
  '';

  # The Secret Service Unlock flow REQUIRES one D-Bus connection held open
  # across Unlock() -> Prompt.Prompt() -> Prompt.Completed. gnome-keyring
  # destroys a Prompt object as soon as the connection that created it drops,
  # so `busctl call` -- which opens a fresh connection per invocation -- CANNOT
  # drive it: the second call finds the prompt already gone. That failure is
  # visible in the journal as
  #   Gcr: couldn't find the callback for prompting operation /org/gnome/keyring/Prompt/pN
  # Hence a real D-Bus client rather than shell.
  #
  # The password never enters this process. gcr-prompter (gcr 3, D-Bus-activated
  # as org.gnome.keyring.SystemPrompter -- see modules/core/keyring.nix, which
  # pins it) collects it and hands it to the daemon directly. That also retires
  # the old dmenu-bar password prompt, whose UI shape was indistinguishable from
  # a phishing prompt.
  #
  # Rust-first exception (AGENTS.md): Python is pragmatic today. The migration
  # target is `adit`, already reserved at flake.nix as the askpass replacement.
  keyringUnlockHelper =
    pkgs.writers.writePython3Bin "steelbore-keyring-unlock-helper"
      {
        libraries = [ pkgs.python3Packages.pygobject3 ];
        # E402: gi.require_version must run before the gi.repository import.
        flakeIgnore = [
          "E501"
          "E402"
        ];
      }
      ''
        import sys
        import gi
        gi.require_version("Gio", "2.0")
        from gi.repository import Gio, GLib

        BUS = "org.freedesktop.secrets"
        SVC = "/org/freedesktop/secrets"
        I_SVC = "org.freedesktop.Secret.Service"
        I_COLL = "org.freedesktop.Secret.Collection"
        I_PROMPT = "org.freedesktop.Secret.Prompt"
        I_PROPS = "org.freedesktop.DBus.Properties"

        conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)


        def call(path, iface, method, args, rtype):
            return conn.call_sync(
                BUS, path, iface, method, args,
                GLib.VariantType(rtype) if rtype else None,
                Gio.DBusCallFlags.NONE, 30000, None)


        alias = sys.argv[1] if len(sys.argv) > 1 else "default"
        coll = call(SVC, I_SVC, "ReadAlias", GLib.Variant("(s)", (alias,)), "(o)")[0]
        if coll == "/":
            print("no-alias")
            sys.exit(3)

        # PyGObject auto-unpacks the reply, so indexing a "(v)" already yields the
        # plain Python bool -- do NOT call .get_boolean() on it.
        locked = call(coll, I_PROPS, "Get",
                      GLib.Variant("(ss)", (I_COLL, "Locked")), "(v)")[0]
        if not locked:
            print("already-unlocked")
            sys.exit(0)

        _unlocked, prompt = call(SVC, I_SVC, "Unlock",
                                 GLib.Variant("(ao)", ([coll],)), "(aoo)")
        if prompt == "/":
            print("unlocked")
            sys.exit(0)

        loop = GLib.MainLoop()
        state = {"dismissed": True}


        def completed(_c, _sender, _path, _iface, _signal, params):
            state["dismissed"] = params[0]
            loop.quit()


        conn.signal_subscribe(BUS, I_PROMPT, "Completed", prompt, None,
                              Gio.DBusSignalFlags.NONE, completed)
        # window_id "" = no parent window; gcr-prompter self-parents.
        call(prompt, I_PROMPT, "Prompt", GLib.Variant("(s)", ("",)), None)
        # gcr-prompter self-quits on a 10 s inactivity timeout, so a walked-away-from
        # dialog never emits Completed. Bound the wait rather than hanging forever.
        GLib.timeout_add_seconds(120, lambda: (loop.quit(), False)[1])
        loop.run()

        print("dismissed" if state["dismissed"] else "unlocked")
        sys.exit(1 if state["dismissed"] else 0)
      '';

  # Thin wrapper: raise the prompt, translate the outcome, then hand off to the
  # read-only check so a successful unlock is also a verified one.
  keyringUnlock = pkgs.writeShellScriptBin "steelbore-keyring-unlock" ''
    set -u
    ${keyringUnlockHelper}/bin/steelbore-keyring-unlock-helper || rc=$?
    rc=''${rc:-0}
    case "$rc" in
      0) ;;
      1)
        ${pkgs.dunst}/bin/dunstify -a Keyring -u normal -r 9914 -i dialog-information \
          "Keyring: unlock cancelled" "The prompt was dismissed; the keyring is still locked."
        exit 1
        ;;
      3)
        ${pkgs.dunst}/bin/dunstify -a Keyring -u critical -r 9914 -i dialog-error \
          "Keyring: no default collection" "Nothing to unlock — the 'default' alias is unset."
        exit 3
        ;;
      *)
        ${pkgs.dunst}/bin/dunstify -a Keyring -u critical -r 9914 -i dialog-error \
          "Keyring: unlock failed" "The Secret Service returned an error. See: journalctl --user -t gcr-prompter"
        exit "$rc"
        ;;
    esac
    exec ${keyringCheck}/bin/steelbore-keyring-check
  '';

  # X11 OSD for LeftWM — swayosd is Wayland-only (wlr-layer-shell), so
  # LeftWM hotkeys route through this wrapper instead. Performs the
  # wpctl/brightnessctl action AND emits a dunstify progress-bar popup
  # (replace-id → HUD feel). Niri keeps swayosd directly; this wrapper
  # is only called from LeftWM binds.
  #
  # Usage: steelbore-osd <action>
  #   volume-up | volume-down | volume-mute | mic-mute
  #   brightness-up | brightness-down
  osd = pkgs.writeShellScriptBin "steelbore-osd" ''
    set -eu
    # dunst draws the bar from the value hint (progress_bar in the dunstrc),
    # in its own geometry, so no glyph has to match the font. Above 100 %
    # (wpctl allows it) the bar stays full and the text tells the truth.
    popup() { # $1=app $2=replace-id $3=icon $4=label $5=percent
      v=$5
      if [ "$v" -gt 100 ]; then v=100; fi
      ${pkgs.dunst}/bin/dunstify -a "$1" -r "$2" -i "$3" -h "int:value:$v" "$4 $5%"
    }
    volume() {
      ${pkgs.wireplumber}/bin/wpctl get-volume @DEFAULT_AUDIO_SINK@ | ${pkgs.gawk}/bin/awk '{printf "%d", $2 * 100 + 0.5}'
    }
    # `brightnessctl -m` prints device,class,current,PERCENT%,max.
    brightness() {
      ${pkgs.brightnessctl}/bin/brightnessctl -m info | cut -d, -f4 | tr -d %
    }
    case "$1" in
      volume-up)
        ${pkgs.wireplumber}/bin/wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+
        popup Volume 9901 audio-volume-high Volume "$(volume)"
        ;;
      volume-down)
        ${pkgs.wireplumber}/bin/wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-
        popup Volume 9901 audio-volume-medium Volume "$(volume)"
        ;;
      volume-mute)
        ${pkgs.wireplumber}/bin/wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle
        if ${pkgs.wireplumber}/bin/wpctl get-volume @DEFAULT_AUDIO_SINK@ | grep -q MUTED; then
          ${pkgs.dunst}/bin/dunstify -a Volume -r 9901 -i audio-volume-muted "Muted"
        else
          ${pkgs.dunst}/bin/dunstify -a Volume -r 9901 -i audio-volume-high "Unmuted"
        fi
        ;;
      mic-mute)
        ${pkgs.wireplumber}/bin/wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle
        if ${pkgs.wireplumber}/bin/wpctl get-volume @DEFAULT_AUDIO_SOURCE@ | grep -q MUTED; then
          ${pkgs.dunst}/bin/dunstify -a Mic -r 9902 -i microphone-sensitivity-muted "Mic Muted"
        else
          ${pkgs.dunst}/bin/dunstify -a Mic -r 9902 -i microphone-sensitivity-high "Mic Unmuted"
        fi
        ;;
      brightness-up)
        ${pkgs.brightnessctl}/bin/brightnessctl -q set +10%
        popup Brightness 9903 display-brightness Brightness "$(brightness)"
        ;;
      brightness-down)
        ${pkgs.brightnessctl}/bin/brightnessctl -q set 10%-
        popup Brightness 9903 display-brightness-low Brightness "$(brightness)"
        ;;
      *)
        echo "Usage: steelbore-osd {volume-up|volume-down|volume-mute|mic-mute|brightness-up|brightness-down}" >&2
        exit 1
        ;;
    esac
  '';
in
{
  config = lib.mkMerge [
    # Cyclorama sets the wallpaper on every desktop (pkgs/cyclorama), so it is on
    # PATH whenever any desktop is; the WMs' login lines call it by store path.
    { environment.systemPackages = [ steelborePkgs.cyclorama ]; }
    # The browser key (F12, the star key; Shift+F12 picks which browser) is
    # bound in all six sessions (docs/keybindings.md), so the helper is on
    # PATH whenever any desktop is. It carries rofi by store path.
    { environment.systemPackages = [ steelborePkgs.steelbore-browser ]; }
    # Caffeine is the one helper the desktop environments share with the bare
    # WMs: Plasma and COSMIC bind Mod+Shift+C to it too (users/mj/plasma.nix,
    # users/mj/desktop-theme.nix), so it must be on PATH when only they are on.
    (lib.mkIf (config.steelbore.desktops.plasma.enable || config.steelbore.desktops.cosmic.enable) {
      environment.systemPackages = [ caffeineToggle ];
    })
    # The keyring rescue is shared the same way: GNOME, Plasma and COSMIC
    # bind Super+Shift+U to it (users/mj/gnome.nix, users/mj/plasma.nix,
    # users/mj/desktop-theme.nix), as the WMs do.
    (lib.mkIf (
      config.steelbore.desktops.gnome.enable
      || config.steelbore.desktops.plasma.enable
      || config.steelbore.desktops.cosmic.enable
    ) { environment.systemPackages = [ keyringUnlock ]; })
    # The screensaver under the desktop environments. swayidle starts it on
    # Niri and Margo, but it cannot serve these: KWin and cosmic-comp speak
    # its ext-idle-notify-v1, Mutter does not (GNOME publishes idle time on
    # the session bus instead). steelbore-idle-saver uses whichever the
    # session has, at the same 4 minutes as the WMs, one minute before each
    # desktop's own lock. Plasma on X11 has neither source and gets none.
    #
    # Bound to each desktop's own session target, as Escape Pod's unit is,
    # never graphical-session.target: that would start it under Niri and
    # Margo beside swayidle. The saver's WezTerm runs inside this unit's
    # cgroup, so stopping the unit (logout) ends it; ExecStopPost clears the
    # PID file. A clean exit means "no idle source here", so only a failure
    # restarts it.
    (lib.mkIf
      (
        config.steelbore.desktops.gnome.enable
        || config.steelbore.desktops.plasma.enable
        || config.steelbore.desktops.cosmic.enable
      )
      {
        environment.systemPackages = [ screensaver ];
        systemd.user.services.steelbore-idle-saver = {
          description = "Steelbore screensaver on idle (GNOME, Plasma, COSMIC)";
          partOf = desktopSessionTargets;
          after = desktopSessionTargets;
          wantedBy = desktopSessionTargets;
          serviceConfig = {
            ExecStart = "${lib.getExe steelborePkgs.steelbore-idle-saver} --timeout 240 --saver ${lib.getExe screensaver}";
            ExecStopPost = "${lib.getExe screensaver} stop";
            Restart = "on-failure";
            RestartSec = 2;
          };
        };
      }
    )
    # Ratspace binds the radio, keyring and keyboard-backlight keys too, without
    # taking the rest of the bare WMs' stack.
    (lib.mkIf (config.steelbore.desktops.ratspace.enable && !bareWm) {
      environment.systemPackages = [
        btToggle
        airplaneToggle
        keyringUnlock
        pkgs.brightnessctl
      ];
      services.udev.packages = [ pkgs.brightnessctl ];
    })
    (lib.mkIf bareWm {
      # Dunst notification configuration
      # dunst reads $XDG_CONFIG_DIRS/dunst/dunstrc (built with SYSCONFDIR
      # /etc/xdg) and never /etc/dunst: written there, this file was ignored
      # and every popup fell back to dunst's built-in blue box.
      environment.etc."xdg/dunst/dunstrc".text = ''
        # Steelbore Dunst Configuration
        [global]
        monitor = 0
        follow = mouse
        width = 350
        height = (0, 150)
        origin = top-right
        offset = (10, 40)

        transparency = 5
        padding = 16
        horizontal_padding = 16
        frame_width = 2
        frame_color = "${steelborePalette.accent}"
        separator_color = frame

        font = "Hack Nerd Font 12"
        line_height = 0
        markup = full
        format = "<b>%s</b>\n%b"
        alignment = left

        icon_position = left
        max_icon_size = 48

        # steelbore-osd's volume and brightness popups send a value hint; dunst
        # draws it as a bar in the urgency's `highlight` colour.
        progress_bar = true
        progress_bar_height = 10
        progress_bar_frame_width = 1

        [urgency_low]
        background = "${steelborePalette.background}"
        foreground = "${steelborePalette.info}"
        timeout = 5

        [urgency_normal]
        background = "${steelborePalette.background}"
        foreground = "${steelborePalette.foreground}"
        highlight = "${steelborePalette.accent}"
        timeout = 10

        [urgency_critical]
        background = "${steelborePalette.background}"
        foreground = "${steelborePalette.error}"
        frame_color = "${steelborePalette.error}"
        timeout = 0
      '';

      # Shared helper wrappers — installed for whichever bare WM(s)
      # are enabled. Both Niri and LeftWM binds reference these by
      # bare name (they land on PATH via environment.systemPackages).
      environment.systemPackages = [
        btState
        btToggle
        wifiToggle
        airplaneToggle
        caffeineToggle
        xIdle
        screensaver
        kbdLightCycle
        outputScale
        osd
        # Screen brightness: CLI, terminal slider and the eww bars' popup
        # (Rust, pkgs/steelbore-brightness).
        (import ../../pkgs { inherit pkgs; }).steelbore-brightness
        layoutState
        barWorkspaces
        powerMenu
        keyringCheck
        keyringUnlock
        # Explicit on both sessions (already system-wide via core
        # audio, but listed here for clarity — LeftWM binds need them).
        pkgs.brightnessctl # C — display + keyboard backlight
        pkgs.playerctl # MPRIS media control
        # nm-applet (C, GTK3) — the NetworkManager tray icon. Its XDG
        # autostart entry hides itself under GNOME, KDE and COSMIC, which
        # have their own, so in a bare WM it is the network menu. Niri
        # runs XDG autostart (niri.service wants xdg-desktop-autostart
        # .target) and gets it from that entry; Margo and LeftWM start no
        # autostart, so their session scripts spawn it with --indicator.
        # Listed here so none of this depends on COSMIC's module, which
        # happens to install the same package.
        pkgs.networkmanagerapplet
      ];

      # brightnessctl udev rules make /sys/class/backlight (group
      # `video`) and /sys/class/leds (group `input`) group-writable,
      # so the display + keyboard backlight are controllable rootless.
      # User `mj` is in both groups. swayosd-server's brightness
      # backend (Niri) also relies on the backlight being
      # `video`-writable. Moved here from niri.nix so LeftWM gets the
      # same ACL.
      services.udev.packages = [ pkgs.brightnessctl ];
    })
  ];
}
