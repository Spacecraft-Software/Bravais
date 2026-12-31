# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: Eww status bar (Niri / Wayland variant)
# Extracted from niri.nix in the Eww refactor (elegance plan 6.1).
# LeftWM ships its own Eww config in modules/desktops/leftwm.nix under
# eww-leftwm/ and launches with `eww open bar --config ~/.config/eww-leftwm`.
{
  lib,
  pkgs,
  steelborePalette,
  steelboreIdentity,
  brandingSrc,
  ...
}:

let
  # Event-driven feed for the audio / mic / backlight / lock-key indicators.
  # Referenced by absolute store path in the `deflisten` below, as the LeftWM
  # bar does for `leftwm-state`: a bare name would resolve against whatever
  # PATH the compositor happened to export, which is not the same environment
  # a login shell gets.
  beacon = (import ../../pkgs { inherit pkgs; }).steelbore-beacon;

  # The bar title is the OS name in the banner's capitals ("STEELBORE OS"),
  # read from lib/identity.nix, never a literal; the edition stays out of the
  # bar. toJSON renders it as a double-quoted literal with `"` and `\`
  # escaped, which is also how yuck reads a string. Kept identical to the
  # LeftWM bar's binding in modules/desktops/leftwm.nix (constraint #26: both
  # bars in step).
  titleYuck = builtins.toJSON (lib.toUpper steelboreIdentity.name);
  # The title's typeface, as on every bar (lib/banner-font.nix).
  bannerFont = (import ../../lib/banner-font.nix).family;
  # The network-rate expression, shared with the LeftWM bar.
  netRate = import ../../lib/eww-net-rate.nix;
  # The monitor glyphs, shared with the other bars (lib/bar-glyphs.nix).
  barGlyphs = import ../../lib/bar-glyphs.nix;
  # Ringboard's GUI command for this display server (lib/clipboard-history.nix).
  clip = import ../../lib/clipboard-history.nix;

  # The emblem before the title, as the Plasma, GNOME and COSMIC panels show
  # it: the Branding repo's mark recoloured from the palette's `foreground`
  # role, built exactly as modules/theme/branding.nix builds it, so the
  # store path is the one already in the system closure. Kept identical to
  # the LeftWM bar (constraint #26).
  logoPng = "${
    (import ../../pkgs {
      inherit pkgs;
      branding = brandingSrc;
    }).steelbore-branding.override
      { fill = steelborePalette.foreground; }
  }/share/pixmaps/${steelboreIdentity.logo}.png";
in
{
  xdg.configFile = {
    # ═══════════════════════════════════════════════════════════════════════════
    # EWW — Niri (Wayland) status bar.
    # Niri spawns `eww open bar` at startup (niri/config.kdl spawn-at-startup).
    # ═══════════════════════════════════════════════════════════════════════════
    "eww/eww.yuck".text = ''
      ;; Steelbore Eww — Niri bar widget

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

      ;; Caffeine — mirrors the `steelbore-caffeine` toggle (SIGSTOP/
      ;; SIGCONT of swayidle). State is a flag file under XDG_RUNTIME_DIR
      ;; so the bar can read it rootless. `caf` emits nf-md-coffee_outline
      ;; (U+F06CA) when active (staying awake) or nf-md-coffee_off
      ;; (U+F0FAA) when idle; `caf_state` selects the CSS class (caf-on =
      ;; green, caf-off = violet). 3 s so the indicator flips within a blink
      ;; of the Mod+Shift+C toggle.
      (defpoll caf :interval "3s"
        "if [ -e \"$XDG_RUNTIME_DIR/steelbore-caffeine.active\" ] || [ -e \"/tmp/steelbore-caffeine.active\" ]; then printf '\\xF3\\xB0\\x9B\\x8A'; else printf '\\xF3\\xB0\\xBE\\xAA'; fi")
      (defpoll caf_state :interval "3s"
        "if [ -e \"$XDG_RUNTIME_DIR/steelbore-caffeine.active\" ] || [ -e \"/tmp/steelbore-caffeine.active\" ]; then echo on; else echo off; fi")

      ;; Clipboard history — nf-md-clipboard_text U+F014C. Static glyph: the
      ;; icon opens Ringboard and shows no state.
      (defpoll clip :interval "3600s" "printf '\\xF3\\xB0\\x85\\x8C'")

      ;; Keyboard language indicator — the active layout's short code ("us",
      ;; "ar") from the shared `steelbore-layout-state --code` helper
      ;; (modules/desktops/shared.nix), the label Plasma and COSMIC show.
      ;; The code doubles as the CSS class key. 1 s so it updates promptly
      ;; after Mod+Space.
      (defpoll lang :interval "1s" "steelbore-layout-state --code")

      ;; Workspaces of the focused output (Niri) or tags 1-9 (Margo), one JSON
      ;; array per change from `steelbore-bar-workspaces`
      ;; (modules/desktops/shared.nix): [{"idx":1,"focused":true,"busy":true}].
      ;; Event-driven like `beacon` below, so a switch shows at once.
      (deflisten workspaces :initial "[]" "steelbore-bar-workspaces listen")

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

      ;; One layout for every session's bar (docs/keybindings.md, "Bars"):
      ;;   left    emblem, OS name, workspaces
      ;;   centre  clock (opens Calinator)
      ;;   right   cpu, ram | tray | layout | radios, audio, light | battery
      ;; the order the Plasma, GNOME and COSMIC panels use, monitors first and
      ;; battery last.
      (defwidget bar []
        (centerbox :orientation "h"
          (box :orientation "h" :spacing 10 :space-evenly false :halign "start"
            ;; Emblem and banner open the app menu, as the Kickoff button
            ;; carrying them does on Plasma (Super+Shift+D / Super+A).
            (eventbox :class "launcher" :onclick "setsid -f rofi -show drun"
              (box :orientation "h" :spacing 10 :space-evenly false
                (image :class "logo" :path "${logoPng}" :image-width 18 :image-height 18)
                (label :class "title" :text ${titleYuck})))
            ;; The same tag classes as the LeftWM bar: mine = focused,
            ;; busy = holds windows, plain = empty.
            (box :orientation "h" :class "workspaces" :space-evenly false
              (for ws in workspaces
                (eventbox :onclick "steelbore-bar-workspaces focus ''${ws.idx}"
                  (label :class {ws.focused ? "ws-button-mine" : ws.busy ? "ws-button-busy" : "ws-button"}
                         :text " ''${ws.idx} ")))))
          ;; The clock opens Calinator, the terminal calendar (flake.nix).
          (eventbox :onclick "setsid -f wezterm start -- calinator"
            (label :class "clock" :text time))
          (box :orientation "h" :spacing 10 :space-evenly false :halign "end" :class "metrics"
            ;; Threshold colors: amber = warning, red = dangerous. CPU/RAM climb
            ;; (high is bad). The label word is replaced by its Nerd Font glyph
            ;; (cpu-icon/ram-icon). CPU and RAM open bottom on click.
            ;;
            ;; Spacing, the same on both eww bars (constraint #26): items sit
            ;; 10 px apart, as in the beacon group, and every monitor is icon
            ;; and value as two labels 3 px apart, like the beacon indicators
            ;; (whose comment below explains why a literal space cannot do it).
            ;; oct-cpu and fa-memory overflow their 600-unit advance by 400
            ;; and 438 (5.2/5.7 px at 13 px), which .metric-icon-wide pays
            ;; back; md-download_network and md-upload_network overflow by
            ;; 232 (3 px), paid back by .metric-icon-net; md-battery fits. The
            ;; visible icon-to-digit gap is then ~4 px on every item.
            (eventbox :onclick "setsid -f wezterm start -- btm"
              (box :orientation "h" :spacing 3 :space-evenly false
                (label :class {cpu >= 90 ? "metric-crit metric-icon-wide" : cpu >= 75 ? "metric-warn metric-icon-wide" : "metric metric-icon-wide"} :text cpu-icon)
                (label :class {cpu >= 90 ? "metric-crit" : cpu >= 75 ? "metric-warn" : "metric"} :text "''${cpu}%")))
            (eventbox :onclick "setsid -f wezterm start -- btm"
              (box :orientation "h" :spacing 3 :space-evenly false
                (label :class {memory >= 90 ? "metric-crit metric-icon-wide" : memory >= 75 ? "metric-warn metric-icon-wide" : "metric metric-icon-wide"} :text ram-icon)
                (label :class {memory >= 90 ? "metric-crit" : memory >= 75 ? "metric-warn" : "metric"} :text "''${memory}%")))
            ;; Network, down then up, from lib/eww-net-rate.nix. A rate has no
            ;; "too high", so no threshold colour. A click opens rustnet, the
            ;; per-connection monitor (modules/packages/networking.nix).
            (eventbox :onclick "setsid -f wezterm start -- rustnet"
              (box :orientation "h" :spacing 10 :space-evenly false
                (box :orientation "h" :spacing 3 :space-evenly false
                  (label :class "metric metric-icon-net" :text net-down-icon)
                  (label :class "metric" :text {${netRate "NET_DOWN"}}))
                (box :orientation "h" :spacing 3 :space-evenly false
                  (label :class "metric metric-icon-net" :text net-up-icon)
                  (label :class "metric" :text {${netRate "NET_UP"}}))))
            ;; System tray. eww's `systray` is its own StatusNotifierItem
            ;; host *and* watcher (Rust, no extra daemon), so Bitwarden,
            ;; Claude Desktop and every other SNI app lands here under Niri
            ;; and Margo, which have no panel of their own.
            (systray :class "tray" :icon-size 16 :spacing 4 :space-evenly false :prepend-new true)
            ;; Keyboard language. Text and color from `lang` (us = accent,
            ;; ar = foreground). Right click cycles the layout, like
            ;; Mod+Space: niri if it is the compositor, otherwise Margo's
            ;; dispatcher.
            (eventbox :onrightclick "sh -c 'niri msg action switch-layout next 2>/dev/null || mctl dispatch cyclekblayout'"
              (label :class {lang == "ar" ? "lang-ar" : "lang-en"} :text lang))
            ;; Clipboard history. Left click opens ringboard-tui in a
            ;; terminal, right click opens Ringboard's window (the same one
            ;; Mod+Ctrl+V toggles). Both under `setsid -f`, like the TUIs
            ;; below.
            (eventbox :onclick "setsid -f wezterm start -- ringboard-tui" :onrightclick "setsid -f ${clip.waylandGui} toggle"
              (label :class "clip" :text clip))
            ;; Bluetooth — glyph from `bt`, color from bt_state (3-state:
            ;; off=red, on=dim steel blue, connected=green). Left click
            ;; opens bluetui (every TUI launch is `setsid -f`: eww kills a
            ;; click command still running after 200 ms, which is the whole
            ;; life of a terminal); right click toggles the radio, like the
            ;; XF86Bluetooth key.
            (eventbox :onclick "setsid -f wezterm start -- bluetui" :onrightclick "setsid -f steelbore-bt-toggle"
              (label :class {bt_state == "off" ? "bt-off" : bt_state == "connected" ? "bt-connected" : "bt-on"} :text bt))
            ;; Caffeine — glyph from `caf`,
            ;; color from caf_state (on=green, off=red). Toggled by
            ;; Mod+Shift+C → steelbore-caffeine.
            (eventbox :onrightclick "steelbore-caffeine"
              (label :class {caf_state == "on" ? "caf-on" : "caf-off"} :text caf))
            ;; Network — glyph from `net`, color from net_state.
            ;; Left click opens nmtui; right click toggles the Wi-Fi radio.
            ;; Both radio toggles run under `setsid -f` so their dunst
            ;; message survives eww's 200 ms click-command kill.
            (eventbox :onclick "setsid -f wezterm start -- nmtui" :onrightclick "setsid -f steelbore-wifi-toggle"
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
              ;; Left click opens wiremix; right click toggles mute (the
              ;; XF86Audio keys' action), and the glyph flips with it.
              (eventbox :onclick "setsid -f wezterm start -- wiremix" :onrightclick "swayosd-client --output-volume mute-toggle"
                (box :orientation "h" :spacing 3 :space-evenly false
                  (label :class {beacon.muted ? "ind-muted ind-wide" : beacon.volume >= 66 ? "ind-live ind-wide" : "ind-live"}
                         :text {beacon.muted ? ico-vol-mute : beacon.volume >= 66 ? ico-vol-high : beacon.volume >= 33 ? ico-vol-med : ico-vol-low})
                  (label :class {beacon.muted ? "ind-muted" : "ind-live"} :text "''${beacon.volume}%")))
              (eventbox :onclick "setsid -f wezterm start -- wiremix" :onrightclick "swayosd-client --input-volume mute-toggle"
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
            ;; Battery, then power, as on every other panel. Drains, so low is bad;
            ;; "--" (no battery) stays neutral. Icon and value 3 px apart like
            ;; the rest; md-battery's ink fits its advance (RSB +50).
            (box :orientation "h" :spacing 3 :space-evenly false
              (label :class {battery == "--" ? "metric" : battery <= 15 ? "metric-crit" : battery <= 30 ? "metric-warn" : "metric"} :text bat-icon)
              (label :class {battery == "--" ? "metric" : battery <= 15 ? "metric-crit" : battery <= 30 ? "metric-warn" : "metric"} :text "''${battery}%"))
            ;; Power, last on every bar (COSMIC's applet, GNOME's system menu,
            ;; Plasma's Leave button): lock, log out, suspend, restart or power
            ;; off, picked in rofi (steelbore-power-menu, modules/desktops/shared.nix).
            (eventbox :onclick "setsid -f steelbore-power-menu"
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
        :geometry (geometry :x "8px" :y "4px" :width "320px" :height "40px" :anchor "top right")
        :stacking "overlay"
        :exclusive false
        (brightness-popup))

      (defwindow bar
        :monitor 0
        :geometry (geometry :x      "0"
                            :y      "0"
                            :width  "100%"
                            :height "32px"
                            :anchor "top center")
        :stacking  "fg"
        :exclusive true
        (bar))
    '';

    "eww/eww.scss".text = ''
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

      // margin, not window padding: GTK ignores padding on the toplevel,
      // which left the title flush against (and clipped by) the screen edge.
      // The 2 px margins move the emblem up and the banner down by 1 px each,
      // onto the center line of the text beside them.
      .logo   { margin-left: 12px; margin-bottom: 2px; }
      // The banner font (lib/banner-font.nix), at its one weight: bold here
      // would only smear it.
      .title  { color: $foreground; font-family: "${bannerFont}"; font-weight: normal; margin-top: 2px; }
      .power  { color: $foreground; font-size: 16px; min-width: 18px; }
      .clock  { color: $info; }
      .metrics { padding-right: 12px; }
      // Space after the monitors, before the tray, marking the group: with
      // the box's 10 px spacing it makes 18 px, as before the beacon group.
      .tray { margin-left: 8px; }
      // oct-cpu / fa-memory ink overflow (see the widget comment).
      .metric-icon-wide { margin-right: 6px; }
      // md-download_network / md-upload_network overflow by 232 (3 px).
      .metric-icon-net { margin-right: 3px; }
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

      .tray { padding: 0 4px; }

      // Workspaces / tags, as the LeftWM bar draws them: the focused one
      // underlined in the foreground, busy ones in the accent, empty ones dim.
      // An inset shadow rather than a border, matching that bar.
      .ws-button-mine { color: $foreground; box-shadow: inset 0 -2px $foreground; padding: 0 4px; }
      .ws-button-busy { color: $accent; padding: 0 4px; }
      .ws-button      { color: $accent; opacity: 0.5; padding: 0 4px; }

      // The brightness popup and its slider (role tokens only).
      .brightness-popup { padding: 4px 12px; border: 2px solid ${steelborePalette.structure}; }
      .brightness-slider trough { min-width: 180px; min-height: 6px; background-image: none; background-color: $background; border: 1px solid ${steelborePalette.structure}; }
      .brightness-slider trough highlight { background-image: none; background-color: $accent; border: none; }
      .brightness-slider slider { min-width: 14px; min-height: 14px; margin: -5px 0; background-image: none; background-color: $foreground; border: 1px solid ${steelborePalette.structure}; }
      .brightness-close { color: $foreground; min-width: 18px; }

      .lang-en { color: $accent; }
      .lang-ar { color: $foreground; }
    '';
  };
}
