# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — the drop-down terminal (Super+`)
#
# WezTerm has no drop-down mode of its own, so each session supplies one
# around a WezTerm window started with its own class (lib/dropdown-terminal.nix):
#
#   LeftWM, Margo  their native scratchpad (modules/desktops/leftwm.nix,
#                  users/mj/margo.nix) — nothing from this module
#   GNOME          the Quake Terminal extension, installed here, set up in
#                  users/mj/gnome.nix
#   Niri, Plasma,  `steelbore-dropdown`, below: none has a scratchpad, so
#   COSMIC         the script hides and shows the window through the
#                  compositor itself (niri msg; kdotool, which drives KWin;
#                  steelbore-cosmic-dropdown, a zcosmic_toplevel_manager_v1
#                  client in pkgs/steelbore-cosmic-unmax). COSMIC minimizes
#                  it and pins it (sticky, floating) to bring it back, but
#                  cannot place or size it.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  dropdown = import ../../lib/dropdown-terminal.nix;
  inherit (dropdown) appId command heightPercent;
  jaq = lib.getExe pkgs.jaq;
  kdotool = lib.getExe' pkgs.kdotool "kdotool";
  cosmicDropdown = "${
    (import ../../pkgs { inherit pkgs; }).steelbore-cosmic-unmax
  }/bin/steelbore-cosmic-dropdown";

  # Starts the drop-down when none is open, hides it when it has focus, and
  # brings it to the current workspace and focuses it otherwise. `niri` is
  # taken from PATH: the compositor's own copy matches its IPC.
  toggle = pkgs.writeShellScriptBin "steelbore-dropdown" ''
    set -eu
    app=${lib.escapeShellArg appId}

    niri_toggle() {
      wins=$(niri msg -j windows)
      win=$(printf '%s' "$wins" | ${jaq} -c --arg a "$app" \
        '[.[] | select(.app_id == $a)][0] // empty')
      if [ -z "$win" ]; then
        exec ${command}
      fi
      id=$(printf '%s' "$win" | ${jaq} -r .id)
      ws=$(niri msg -j workspaces)
      if [ "$(printf '%s' "$win" | ${jaq} -r .is_focused)" = true ]; then
        # Niri cannot hide a window, so park it on the last workspace of its
        # output: the one Niri always keeps empty below the others, which
        # leaves Super+1-9 pointing where they did.
        wsid=$(printf '%s' "$win" | ${jaq} -r .workspace_id)
        last=$(printf '%s' "$ws" | ${jaq} -r --argjson w "$wsid" \
          '(.[] | select(.id == $w) | .output) as $o
           | [.[] | select(.output == $o) | .idx] | max')
        niri msg action move-window-to-workspace --window-id "$id" --focus false "$last"
        return
      fi
      out=$(printf '%s' "$ws" | ${jaq} -r '.[] | select(.is_focused) | .output')
      idx=$(printf '%s' "$ws" | ${jaq} -r '.[] | select(.is_focused) | .idx')
      wout=$(printf '%s' "$ws" | ${jaq} -r --argjson w "$(printf '%s' "$win" | ${jaq} .workspace_id)" \
        '.[] | select(.id == $w) | .output')
      if [ "$wout" != "$out" ]; then
        niri msg action move-window-to-monitor --id "$id" "$out"
      fi
      niri msg action move-window-to-workspace --window-id "$id" --focus false "$idx"
      niri msg action focus-window --id "$id"
    }

    # KWin: on top, off the task bar and pager, borderless, the full width
    # and top part of the screen it is on, on the current desktop. Applied on
    # every show, so it follows a desktop or screen change.
    plasma_show() {
      ${kdotool} set_desktop_for_window "$1" "$(${kdotool} get_desktop)"
      ${kdotool} windowstate --add above --add skip_taskbar --add skip_pager \
        --add no_border "$1"
      plasma_place "$1"
      ${kdotool} windowactivate "$1"
    }

    plasma_place() {
      ${kdotool} windowsize "$1" 100% ${toString heightPercent}%
      ${kdotool} windowmove "$1" 0% 0%
    }

    plasma_geometry() {
      ${kdotool} getwindowgeometry "$1" 2>/dev/null | tr -d ' ' | tr '\n' ' '
    }

    # Under Wayland the window is listed before WezTerm has committed its
    # first frame, and that commit, at WezTerm's own 80x24, undoes a resize
    # sent earlier (X11 has no such race). So for a second after a launch,
    # put it back whenever its geometry moves off what was set.
    plasma_settle() {
      want=$(plasma_geometry "$1")
      n=0
      while [ "$n" -lt 10 ]; do
        sleep 0.1
        now=$(plasma_geometry "$1")
        if [ -n "$now" ] && [ "$now" != "$want" ]; then
          plasma_place "$1"
          want=$(plasma_geometry "$1")
        fi
        n=$((n + 1))
      done
    }

    plasma_find() {
      ${kdotool} search --class "^$app\$" 2>/dev/null | head -n 1
    }

    plasma_toggle() {
      id=$(plasma_find)
      if [ -z "$id" ]; then
        ${command} >/dev/null 2>&1 &
        # Style the window once KWin has mapped it (5 s at most).
        n=0
        while [ "$n" -lt 50 ]; do
          id=$(plasma_find)
          if [ -n "$id" ]; then
            plasma_show "$id"
            plasma_settle "$id"
            return
          fi
          sleep 0.1
          n=$((n + 1))
        done
        return
      fi
      if [ "$id" = "$(${kdotool} getactivewindow)" ]; then
        ${kdotool} windowminimize "$id"
      else
        plasma_show "$id"
      fi
    }

    # Exit 3 is "no such window"; any other failure (not COSMIC after all,
    # no Wayland display) starts nothing, since nothing could hide it.
    cosmic_toggle() {
      rc=0
      ${cosmicDropdown} "$app" || rc=$?
      [ "$rc" -eq 3 ] || return "$rc"
      ${command} >/dev/null 2>&1 &
      # Pin and float it once COSMIC has mapped it (5 s at most), so
      # auto-tiling does not take it into the layout.
      n=0
      while [ "$n" -lt 50 ]; do
        rc=0
        ${cosmicDropdown} --show "$app" || rc=$?
        [ "$rc" -eq 3 ] || return "$rc"
        sleep 0.1
        n=$((n + 1))
      done
    }

    # A Niri that answers, not a set variable: Niri exports NIRI_SOCKET into
    # the systemd user environment, where it outlives the Niri session, so a
    # later COSMIC or Plasma login inherits a path to a dead socket (one a
    # crashed Niri may even have left on disk).
    if [ -S "''${NIRI_SOCKET:-}" ] && niri msg version >/dev/null 2>&1; then
      niri_toggle
    else
      case ":''${XDG_CURRENT_DESKTOP:-}:" in
        *:KDE:*) plasma_toggle ;;
        *:COSMIC:*) cosmic_toggle ;;
        # Anywhere else: a drop-down-classed terminal, toggled by nothing.
        *) exec ${command} ;;
      esac
    fi
  '';
in
{
  config = lib.mkMerge [
    (lib.mkIf
      (
        config.steelbore.desktops.niri.enable
        || config.steelbore.desktops.plasma.enable
        || config.steelbore.desktops.cosmic.enable
      )
      {
        environment.systemPackages = [ toggle ];
      }
    )
    (lib.mkIf config.steelbore.desktops.gnome.enable {
      environment.systemPackages = [ pkgs.gnomeExtensions.quake-terminal ];
    })
  ];
}
