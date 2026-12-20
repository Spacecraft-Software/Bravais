# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: Per-app user configs (Zellij, IRC, Flatpak overrides, CRD session)
# Split from home.nix in Phase D (elegance plan 3.1); zero behavior change.
{
  lib,
  osConfig,
  pkgs,
  steelborePalette,
  ...
}:

let
  x256 = steelborePalette.convert.x256; # xterm-256 indices (tiny IRC)

  # ZELLIJ — Full Steelbore config, rendered to a store file so it can be
  # installed as a *writable* copy (see home.activation.zellijConfig below).
  # Zellij persists config.kdl at runtime (e.g. its in-app Configuration
  # screen), so a read-only Nix-store symlink yields
  # "Failed to write configuration file". Nix stays source of truth: the
  # writable copy is refreshed on every activation.
  zellijConfigFile = pkgs.writeText "zellij-config.kdl" ''
    // KEYBINDS — the "Unlock First (non-colliding)" preset (option 2 in zellij's
    // in-app Configuration screen): the session starts locked, `Ctrl g` unlocks,
    // and single keys then enter modes (`p` pane, `t` tab, `r` resize, `s`
    // scroll, `m` move, `o` session). `Ctrl g` or `esc` locks again.
    //
    // Zellij has no `keybinds preset "unlock-first"` directive — its Configuration
    // plugin expands the preset into this full `clear-defaults=true` dump, and
    // `zellij setup --dump-config` only emits the *Default* preset. So this block
    // is copied VERBATIM from what zellij 0.44.3 itself wrote. If it ever needs
    // updating, re-apply the preset in the Configuration screen and re-copy the
    // generated `~/.config/zellij/config.kdl` — do not hand-patch individual binds.
    //
    // Trade-off of `clear-defaults=true`: new default binds shipped by future
    // zellij releases will not appear until this block is re-dumped.
    keybinds clear-defaults=true {
        locked {
            bind "Ctrl g" { SwitchToMode "normal"; }
        }
        pane {
            bind "left" { MoveFocus "left"; }
            bind "down" { MoveFocus "down"; }
            bind "up" { MoveFocus "up"; }
            bind "right" { MoveFocus "right"; }
            bind "c" { SwitchToMode "renamepane"; PaneNameInput 0; }
            bind "d" { NewPane "down"; SwitchToMode "locked"; }
            bind "e" { TogglePaneEmbedOrFloating; SwitchToMode "locked"; }
            bind "f" { ToggleFocusFullscreen; SwitchToMode "locked"; }
            bind "h" { MoveFocus "left"; }
            bind "i" { TogglePanePinned; SwitchToMode "locked"; }
            bind "j" { MoveFocus "down"; }
            bind "k" { MoveFocus "up"; }
            bind "l" { MoveFocus "right"; }
            bind "n" { NewPane; SwitchToMode "locked"; }
            bind "p" { SwitchToMode "normal"; }
            bind "r" { NewPane "right"; SwitchToMode "locked"; }
            bind "s" { NewPane "stacked"; SwitchToMode "locked"; }
            bind "w" { ToggleFloatingPanes; SwitchToMode "locked"; }
            bind "x" { CloseFocus; SwitchToMode "locked"; }
            bind "z" { TogglePaneFrames; SwitchToMode "locked"; }
            bind "tab" { SwitchFocus; }
        }
        tab {
            bind "left" { GoToPreviousTab; }
            bind "down" { GoToNextTab; }
            bind "up" { GoToPreviousTab; }
            bind "right" { GoToNextTab; }
            bind "1" { GoToTab 1; SwitchToMode "locked"; }
            bind "2" { GoToTab 2; SwitchToMode "locked"; }
            bind "3" { GoToTab 3; SwitchToMode "locked"; }
            bind "4" { GoToTab 4; SwitchToMode "locked"; }
            bind "5" { GoToTab 5; SwitchToMode "locked"; }
            bind "6" { GoToTab 6; SwitchToMode "locked"; }
            bind "7" { GoToTab 7; SwitchToMode "locked"; }
            bind "8" { GoToTab 8; SwitchToMode "locked"; }
            bind "9" { GoToTab 9; SwitchToMode "locked"; }
            bind "[" { BreakPaneLeft; SwitchToMode "locked"; }
            bind "]" { BreakPaneRight; SwitchToMode "locked"; }
            bind "b" { BreakPane; SwitchToMode "locked"; }
            bind "h" { GoToPreviousTab; }
            bind "j" { GoToNextTab; }
            bind "k" { GoToPreviousTab; }
            bind "l" { GoToNextTab; }
            bind "n" { NewTab; SwitchToMode "locked"; }
            bind "r" { SwitchToMode "renametab"; TabNameInput 0; }
            bind "s" { ToggleActiveSyncTab; SwitchToMode "locked"; }
            bind "t" { SwitchToMode "normal"; }
            bind "x" { CloseTab; SwitchToMode "locked"; }
            bind "tab" { ToggleTab; }
        }
        resize {
            bind "left" { Resize "Increase left"; }
            bind "down" { Resize "Increase down"; }
            bind "up" { Resize "Increase up"; }
            bind "right" { Resize "Increase right"; }
            bind "+" { Resize "Increase"; }
            bind "-" { Resize "Decrease"; }
            bind "=" { Resize "Increase"; }
            bind "H" { Resize "Decrease left"; }
            bind "J" { Resize "Decrease down"; }
            bind "K" { Resize "Decrease up"; }
            bind "L" { Resize "Decrease right"; }
            bind "h" { Resize "Increase left"; }
            bind "j" { Resize "Increase down"; }
            bind "k" { Resize "Increase up"; }
            bind "l" { Resize "Increase right"; }
            bind "r" { SwitchToMode "normal"; }
        }
        move {
            bind "left" { MovePane "left"; }
            bind "down" { MovePane "down"; }
            bind "up" { MovePane "up"; }
            bind "right" { MovePane "right"; }
            bind "h" { MovePane "left"; }
            bind "j" { MovePane "down"; }
            bind "k" { MovePane "up"; }
            bind "l" { MovePane "right"; }
            bind "m" { SwitchToMode "normal"; }
            bind "n" { MovePane; }
            bind "p" { MovePaneBackwards; }
            bind "tab" { MovePane; }
        }
        scroll {
            bind "Alt left" { MoveFocusOrTab "left"; SwitchToMode "locked"; }
            bind "Alt down" { MoveFocus "down"; SwitchToMode "locked"; }
            bind "Alt up" { MoveFocus "up"; SwitchToMode "locked"; }
            bind "Alt right" { MoveFocusOrTab "right"; SwitchToMode "locked"; }
            bind "e" { EditScrollback; SwitchToMode "locked"; }
            bind "f" { SwitchToMode "entersearch"; SearchInput 0; }
            bind "Alt h" { MoveFocusOrTab "left"; SwitchToMode "locked"; }
            bind "Alt j" { MoveFocus "down"; SwitchToMode "locked"; }
            bind "Alt k" { MoveFocus "up"; SwitchToMode "locked"; }
            bind "Alt l" { MoveFocusOrTab "right"; SwitchToMode "locked"; }
            bind "s" { SwitchToMode "normal"; }
        }
        search {
            bind "c" { SearchToggleOption "CaseSensitivity"; }
            bind "n" { Search "down"; }
            bind "o" { SearchToggleOption "WholeWord"; }
            bind "p" { Search "up"; }
            bind "w" { SearchToggleOption "Wrap"; }
        }
        session {
            bind "a" {
                LaunchOrFocusPlugin "zellij:about" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
            bind "c" {
                LaunchOrFocusPlugin "configuration" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
            bind "d" { Detach; }
            bind "l" {
                LaunchOrFocusPlugin "zellij:layout-manager" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
            bind "o" { SwitchToMode "normal"; }
            bind "p" {
                LaunchOrFocusPlugin "plugin-manager" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
            bind "s" {
                LaunchOrFocusPlugin "zellij:share" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
            bind "w" {
                LaunchOrFocusPlugin "session-manager" {
                    floating true
                    move_to_focused_tab true
                }
                SwitchToMode "locked"
            }
        }
        shared_among "normal" "locked" {
            bind "Alt left" { MoveFocusOrTab "left"; }
            bind "Alt down" { MoveFocus "down"; }
            bind "Alt up" { MoveFocus "up"; }
            bind "Alt right" { MoveFocusOrTab "right"; }
            bind "Alt +" { Resize "Increase"; }
            bind "Alt -" { Resize "Decrease"; }
            bind "Alt =" { Resize "Increase"; }
            bind "Alt [" { PreviousSwapLayout; }
            bind "Alt ]" { NextSwapLayout; }
            bind "Alt f" { ToggleFloatingPanes; }
            bind "Alt h" { MoveFocusOrTab "left"; }
            bind "Alt i" { MoveTab "left"; }
            bind "Alt j" { MoveFocus "down"; }
            bind "Alt k" { MoveFocus "up"; }
            bind "Alt l" { MoveFocusOrTab "right"; }
            bind "Alt n" { NewPane; }
            bind "Alt o" { MoveTab "right"; }
            bind "Alt p" { TogglePaneInGroup; }
            bind "Alt Shift p" { ToggleGroupMarking; }
        }
        shared_except "locked" "renametab" "renamepane" {
            bind "Ctrl g" { SwitchToMode "locked"; }
            bind "Ctrl q" { Quit; }
        }
        shared_except "locked" "entersearch" {
            bind "enter" { SwitchToMode "locked"; }
        }
        shared_except "locked" "entersearch" "renametab" "renamepane" {
            bind "esc" { SwitchToMode "locked"; }
        }
        shared_except "locked" "entersearch" "renametab" "renamepane" "move" {
            bind "m" { SwitchToMode "move"; }
        }
        shared_except "locked" "entersearch" "search" "renametab" "renamepane" "session" {
            bind "o" { SwitchToMode "session"; }
        }
        shared_except "locked" "tab" "entersearch" "renametab" "renamepane" {
            bind "t" { SwitchToMode "tab"; }
        }
        shared_among "normal" "resize" "tab" "scroll" "prompt" "tmux" {
            bind "p" { SwitchToMode "pane"; }
        }
        shared_among "normal" "resize" "search" "move" "prompt" "tmux" {
            bind "s" { SwitchToMode "scroll"; }
        }
        shared_except "locked" "resize" "pane" "tab" "entersearch" "renametab" "renamepane" {
            bind "r" { SwitchToMode "resize"; }
        }
        shared_among "scroll" "search" {
            bind "PageDown" { PageScrollDown; }
            bind "PageUp" { PageScrollUp; }
            bind "left" { PageScrollUp; }
            bind "down" { ScrollDown; }
            bind "up" { ScrollUp; }
            bind "right" { PageScrollDown; }
            bind "Ctrl b" { PageScrollUp; }
            bind "Ctrl c" { ScrollToBottom; SwitchToMode "locked"; }
            bind "d" { HalfPageScrollDown; }
            bind "Ctrl f" { PageScrollDown; }
            bind "h" { PageScrollUp; }
            bind "j" { ScrollDown; }
            bind "k" { ScrollUp; }
            bind "l" { PageScrollDown; }
            bind "u" { HalfPageScrollUp; }
        }
        entersearch {
            bind "Ctrl c" { SwitchToMode "scroll"; }
            bind "esc" { SwitchToMode "scroll"; }
            bind "enter" { SwitchToMode "search"; }
        }
        renametab {
            bind "esc" { UndoRenameTab; SwitchToMode "tab"; }
        }
        shared_among "renametab" "renamepane" {
            bind "Ctrl c" { SwitchToMode "locked"; }
        }
        renamepane {
            bind "esc" { UndoRenamePane; SwitchToMode "pane"; }
        }
    }

    theme "steelbore"
    default_shell "${pkgs.nushell}/bin/nu"
    // Start locked so keystrokes reach the shell; `Ctrl g` unlocks (see keybinds).
    default_mode "locked"
    simplified_ui false
    pane_frames true
    mouse_mode true
    copy_on_select true
    // Bound per-pane scrollback so a flood of build output can't balloon the server's
    // memory (defense in depth alongside zram + earlyoom). Lower to 5000 if pressure persists.
    scroll_buffer_size 10000

    themes {
        steelbore {
            text_unselected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            text_selected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            // Ribbon key hints (the `n` in `<n> New Pane`) use emphasis_0. They
            // were `error`, which is 1.15:1 on the accent fill and 2.6:1 on the
            // foreground fill. They are now the ribbon's own `background` text
            // colour (6.66:1 / 15.1:1 on Modern), so the status bar's bold
            // weight and the < > brackets tell the key apart, not hue.
            // Never put a status colour on these fills.
            ribbon_selected {
                base "${steelborePalette.background}"
                background "${steelborePalette.foreground}"
                emphasis_0 "${steelborePalette.background}"
                emphasis_1 "${steelborePalette.foreground}"
                emphasis_2 "${steelborePalette.accent}"
                emphasis_3 "${steelborePalette.accent}"
            }
            ribbon_unselected {
                base "${steelborePalette.background}"
                background "${steelborePalette.accent}"
                emphasis_0 "${steelborePalette.background}"
                emphasis_1 "${steelborePalette.foreground}"
                emphasis_2 "${steelborePalette.accent}"
                emphasis_3 "${steelborePalette.accent}"
            }
            table_title {
                base "${steelborePalette.success}"
                background 0
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            table_cell_selected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            table_cell_unselected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            list_selected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            list_unselected {
                base "${steelborePalette.foreground}"
                background "${steelborePalette.background}"
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.success}"
                emphasis_3 "${steelborePalette.accent}"
            }
            frame_selected {
                base "${steelborePalette.foreground}"
                background 0
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 "${steelborePalette.info}"
                emphasis_2 "${steelborePalette.accent}"
                emphasis_3 0
            }
            frame_highlight {
                base "${steelborePalette.foreground}"
                background 0
                emphasis_0 "${steelborePalette.accent}"
                emphasis_1 0
                emphasis_2 "${steelborePalette.foreground}"
                emphasis_3 "${steelborePalette.foreground}"
            }
            exit_code_success {
                base "${steelborePalette.success}"
                background 0
                emphasis_0 "${steelborePalette.info}"
                emphasis_1 "${steelborePalette.background}"
                emphasis_2 "${steelborePalette.accent}"
                emphasis_3 "${steelborePalette.accent}"
            }
            exit_code_error {
                base "${steelborePalette.error}"
                background 0
                emphasis_0 "${steelborePalette.foreground}"
                emphasis_1 0
                emphasis_2 0
                emphasis_3 0
            }
            multiplayer_user_colors {
                player_1 "${steelborePalette.accent}"
                player_2 "${steelborePalette.accent}"
                player_3 0
                player_4 "${steelborePalette.foreground}"
                player_5 "${steelborePalette.info}"
                player_6 0
                player_7 "${steelborePalette.error}"
                player_8 0
                player_9 0
                player_10 0
            }
        }
    }
  '';

  # FLATPAK — the VS Code-family override; see xdg.dataFile below for why each
  # line is there and why `force` is set.
  ideFlatpakOverride = {
    force = true;
    text = ''
      [Context]
      sockets=session-bus;system-bus;gpg-agent;inherit-wayland-socket;
      devices=dri;kvm;shm;
      features=multiarch;per-app-dev-shm;
      filesystems=home;/home/mj/steelbore;host-etc;/run/current-system/sw/bin;/steelbore;host-os;

      [Environment]
      PATH=/app/bin:/usr/bin:/run/wrappers/bin:/home/mj/.local/share/flatpak/exports/bin:/var/lib/flatpak/exports/bin:/home/mj/.nix-profile/bin:/nix/profile/bin:/home/mj/.local/state/nix/profile/bin:/etc/profiles/per-user/mj/bin:/nix/var/nix/profiles/default/bin:/run/current-system/sw/bin
    '';
  };

  # ORCA CLI PAYLOAD — where `orca-ide` really lives under appimage-run.
  # Orca registers its CLI by running `~/Applications/orca.appimage
  # --appimage-extract` and pointing ~/.cache/orca/appimage/launcher/installed
  # at the extracted resources/bin/orca-ide. On Bravais the AppImage binfmt
  # handler (programs.appimage, appimage-run) runs the file instead, so the
  # flag reaches Orca's own Electron app, nothing is extracted, and Orca
  # reports "Could not extract the Orca AppImage" (constraint #58).
  # appimage-run has already unpacked the same payload under
  # ~/.cache/appimage-run/<hash>/, so this resolves the newest such tree.
  orcaPayload = pkgs.writeShellScript "orca-payload" ''
    cache="''${XDG_CACHE_HOME:-$HOME/.cache}/appimage-run"
    for d in $(${pkgs.coreutils}/bin/ls -dt "$cache"/*/ 2>/dev/null); do
      if [ -x "$d/resources/bin/orca-ide" ]; then
        printf '%s\n' "''${d%/}/resources/bin/orca-ide"
        exit 0
      fi
    done
    exit 1
  '';

  # Orca's settings call the CLI registered only when `installed` points at
  # <cache>/<namespace>/<generation>/resources/bin/orca-ide, the folder its
  # own extraction would have used (Zme in Orca 1.4.304's backend; read
  # 2026-12-11). Both names are the first 24 hex digits of a SHA-256:
  #   namespace  "generation-lease-v1\0<AppImage path>"
  #   generation "<dev>\0<ino>\0<size>\0<mtimeMs>" of that file's stat
  # mtimeMs is a JavaScript number, so Node computes it the way Orca does.
  # <cache> is $XDG_CACHE_HOME/orca/appimage, as in Orca.
  orcaGeneration = pkgs.writeText "orca-generation.js" ''
    const fs = require("fs"), crypto = require("crypto");
    const p = process.argv[2];
    const h = (s) => crypto.createHash("sha256").update(s).digest("hex").slice(0, 24);
    const st = fs.statSync(p);
    console.log(h(`generation-lease-v1\0''${p}`) + "/" + h(`''${st.dev}\0''${st.ino}\0''${st.size}\0''${st.mtimeMs}`));
  '';

  # Make that folder a link to appimage-run's extraction and point
  # `installed` through it. A real folder there is Orca's own extraction and
  # is left alone; so is an `installed` that works and points anywhere but
  # appimage-run's cache or one of these links.
  orcaCliLink = pkgs.writeShellScript "orca-cli-link" ''
    set -eu
    ln=${pkgs.coreutils}/bin/ln
    readlink=${pkgs.coreutils}/bin/readlink
    appimage=$(${pkgs.coreutils}/bin/realpath "$HOME/Applications/orca.appimage" 2>/dev/null) || exit 0
    cache="''${XDG_CACHE_HOME:-$HOME/.cache}/orca/appimage"
    [ -d "$cache/launcher" ] || exit 0
    payload=$(${orcaPayload}) || exit 0
    rel=$(${pkgs.nodejs}/bin/node ${orcaGeneration} "$appimage")
    root="$cache/$rel"
    if [ -d "$root" ] && [ ! -L "$root" ]; then
      exit 0
    fi
    ${pkgs.coreutils}/bin/mkdir -p "''${root%/*}"
    $ln -sfn "''${payload%/resources/bin/orca-ide}" "$root"
    # Links left by earlier generations of the same file.
    for old in "''${root%/*}"/*; do
      if [ -L "$old" ] && [ "$old" != "$root" ]; then
        ${pkgs.coreutils}/bin/rm "$old"
      fi
    done
    installed="$cache/launcher/installed"
    current=$($readlink "$installed" || true)
    case "$current" in
      "" | "''${XDG_CACHE_HOME:-$HOME/.cache}/appimage-run"/* | "$cache"/*) ;;
      *) [ -x "$installed" ] && exit 0 ;;
    esac
    case "$current" in
      "$cache"/*/*/resources/bin/orca-ide)
        r=''${current%/resources/bin/orca-ide}
        if [ -d "$r" ] && [ ! -L "$r" ] && [ -x "$installed" ]; then exit 0; fi ;;
    esac
    $ln -sfn "$root/resources/bin/orca-ide" "$installed"
  '';

  # `orca-ide` for terminals, ahead of the stub in ~/.local/bin on PATH.
  orcaIde = pkgs.writeShellScriptBin "orca-ide" ''
    if target=$(${orcaPayload}); then
      exec "$target" "$@"
    fi
    echo "orca-ide: no extracted Orca payload under ~/.cache/appimage-run; start Orca once." >&2
    exit 1
  '';
in
{

  # ORCA — keep the CLI launcher Orca could not register itself
  # Orca's stub ~/.cache/orca/appimage/launcher/orca-ide execs `installed` in
  # that directory and fails with "Orca CLI is not ready" without it. Re-point
  # it at the current appimage-run payload on every activation, but only once
  # Orca has created the launcher directory, so an Orca that registers itself
  # properly is never fought. See constraint #58.
  home.packages = [ orcaIde ];

  # Run at every activation, and again whenever Orca updates itself: a new
  # AppImage file changes the generation name, and appimage-run unpacks the
  # new payload on the next launch. The path unit sees both: the file being
  # replaced, and appimage-run's final `chmod` of a finished unpack.
  home.activation.orcaLauncherInstalled = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    run ${orcaCliLink}
  '';

  systemd.user.services.orca-cli-link = {
    Unit.Description = "Point Orca's CLI registration at the appimage-run payload";
    Service = {
      Type = "oneshot";
      ExecStart = "${orcaCliLink}";
    };
  };
  systemd.user.paths.orca-cli-link = {
    Unit.Description = "Watch the Orca AppImage and appimage-run's cache";
    Path.PathChanged = [
      "%h/Applications/orca.appimage"
      "%h/.cache/appimage-run"
    ];
    Install.WantedBy = [ "paths.target" ];
  };

  # ═══════════════════════════════════════════════════════════════════════════
  # ORCA — re-install the three Orca skills after Orca prunes them
  # ═══════════════════════════════════════════════════════════════════════════
  # The three Orca skills kept vanishing from ~/.agents/skills. Measured
  # 2026-08-26: boot 22:59:58, home-manager activation at 23:00:06, then
  #
  #   23:01:34  Started Orca.
  #   23:01:38  [skills] scan roots=93 present=12 walked=93 skills=139
  #             ids=home-codex,home-agents,home-claude,...
  #
  # This was first read as Orca pruning at startup, with the activation
  # "having touched nothing". Wrong: ~/.agents/skills.pre-pointer.20260826T200006Z
  # is that activation's 23:00:06, and it holds the three directories. The
  # remover was Construct's pointer guard, which moved the whole hub aside on
  # every activation under perSkillLinks (CONSTRAINTS.md #41; fixed in
  # Construct at 9a7c7bb); 23:01:38 is Orca reinstalling them. The
  # timer stays as a self-heal for anything else that prunes the hub.
  #
  # This cannot be ordered After= the Orca unit: Orca runs as a TRANSIENT unit
  # named app-orca@<random>.service, launched from
  # ~/.local/share/applications/orca.desktop, so there is no stable unit name to
  # depend on. A timer sidesteps the ordering problem entirely and self-heals
  # whenever the prune happens, including when Orca is started by hand hours
  # into a session.
  #
  # The guard is what keeps this cheap: when the three directories are present
  # the service exits without touching the network. `orca-ide skills install`
  # resolves to `npx --yes skills add ...`, so nodejs must be on PATH -- a user
  # unit does not inherit the login shell's PATH. `orca-ide` rather than `orca`
  # is deliberate: `orca` on PATH is GNOME's screen reader, an unrelated program
  # that would sit there as a daemon.
  systemd.user.services.orca-skills-ensure = {
    Unit.Description = "Re-install Orca skills if Orca pruned them";
    Service = {
      Type = "oneshot";
      Environment = [
        # Every entry here was established by running this exact PATH by hand
        # rather than guessed; the `|| true` below would have swallowed each
        # failure silently, so none of them would have surfaced on their own.
        #   bash     — ~/.local/bin/orca-ide is a `#!/usr/bin/env bash` shim;
        #              without it: `env: 'bash': No such file or directory`
        #   nodejs   — `orca-ide skills install` resolves to `npx skills add`
        #   git      — that CLI *clones* the skills repo; without it the install
        #              reaches the network stage and dies with
        #              `Failed to clone …: Error: spawn git ENOENT`
        # A user unit inherits none of the login shell's PATH, which is why this
        # has to be spelled out at all.
        "PATH=${
          lib.makeBinPath [
            orcaIde # ahead of the ~/.local/bin stub, which fails until Orca's `installed` link exists (#58)
            pkgs.bash
            pkgs.nodejs
            pkgs.git
            pkgs.coreutils
          ]
        }:%h/.local/bin"
      ];
      ExecStart = toString (
        pkgs.writeShellScript "orca-skills-ensure" ''
          set -u
          skills_dir="$HOME/.agents/skills"
          missing=0
          for s in computer-use orca-cli orchestration; do
            [ -f "$skills_dir/$s/SKILL.md" ] || missing=1
          done
          [ "$missing" -eq 0 ] && exit 0

          # Orca itself is out of band; if it is not installed there is nothing
          # to re-install and this must not look like a failure.
          command -v orca-ide >/dev/null 2>&1 || exit 0

          echo "orca-skills-ensure: one or more skills missing — reinstalling" >&2
          orca-ide skills install \
            --skill computer-use --skill orca-cli --skill orchestration \
            --agent universal || true
        ''
      );
    };
  };

  systemd.user.timers.orca-skills-ensure = {
    Unit.Description = "Periodically restore Orca skills pruned at Orca startup";
    Timer = {
      # Orca launched ~96s after boot in the measured case and pruned 4s later,
      # so the first check deliberately sits well behind that; re-checking every
      # 15 minutes bounds how long a prune can go uncorrected without making the
      # guard hot.
      OnBootSec = "5min";
      OnUnitActiveSec = "15min";
      Unit = "orca-skills-ensure.service";
    };
    Install.WantedBy = [ "timers.target" ];
  };

  # Flatpak web-app icons — by icon name, never by a sandbox-private path
  # Flatpak Chrome now writes a web app's launcher with an absolute icon path
  # under its own sandbox data directory, e.g.
  #   Icon=~/.var/app/com.google.Chrome/data/icons/hicolor/256x256/apps/chrome-<id>-Default.png
  # but that directory does not exist on the host: the PNGs land in
  # ~/.local/share/icons/hicolor under the same relative path. Every launcher
  # (anyrun, GNOME, Plasma) then draws a missing-image placeholder — YouTube
  # and YouTube Music on 2026-10-20 — while older web apps, written as a
  # plain `Icon=chrome-<id>-Default`, still resolve.
  #
  # The rewrite is to that plain name, and only when the sandbox path is
  # missing AND the host icon tree holds that name at some size, so an entry
  # whose icon really is absent stays as Chrome wrote it. The path unit re-runs it
  # whenever a launcher is added or rewritten — Chrome rewrites them on each
  # web-app update — and the service also runs once at login. Any Flatpak
  # browser that writes the same shape (Opera) is covered. Since 2026-12-14
  # Chrome, Brave and Edge are native and write host paths, which this
  # leaves alone.
  systemd.user.services.steelbore-webapp-icons = {
    Unit.Description = "Point Flatpak web-app launchers at their installed icons";
    Service = {
      Type = "oneshot";
      ExecStart = toString (
        pkgs.writeShellScript "steelbore-webapp-icons" ''
          set -u
          PATH=${
            lib.makeBinPath [
              pkgs.coreutils
              pkgs.gnugrep
              pkgs.gnused
            ]
          }
          data="''${XDG_DATA_HOME:-$HOME/.local/share}"
          for f in "$data"/applications/*.desktop; do
            # Symlinks are Nix- or Flatpak-managed exports; only the browser's
            # own regular files are ours to touch.
            [ -f "$f" ] && [ ! -L "$f" ] || continue
            icon=$(grep -m1 -E '^Icon=/.*/\.var/app/[^/]+/data/icons/' "$f") || continue
            path=''${icon#Icon=}
            [ -e "$path" ] && continue
            name=$(basename "$path")
            name=''${name%.*}
            # Any size will do: the icon theme picks the closest one.
            set -- "$data"/icons/hicolor/*/apps/"$name".*
            [ -e "$1" ] || continue
            echo "steelbore-webapp-icons: $(basename "$f"): Icon=$name" >&2
            sed -i "s|^Icon=/.*/\.var/app/[^/]*/data/icons/.*|Icon=$name|" "$f"
          done
        ''
      );
    };
    Install.WantedBy = [ "default.target" ];
  };

  systemd.user.paths.steelbore-webapp-icons = {
    Unit.Description = "Watch for new or rewritten web-app launchers";
    Path = {
      PathChanged = "%h/.local/share/applications";
      Unit = "steelbore-webapp-icons.service";
    };
    Install.WantedBy = [ "paths.target" ];
  };

  # Refresh the tealdeer (tldr) cache on every home-manager activation.
  # `tldr --update` pulls the latest pages bundle. Failure is non-fatal so
  # an offline rebuild still succeeds.
  home.activation.tldrUpdate = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD ${pkgs.tealdeer}/bin/tldr --update >/dev/null 2>&1 || true
  '';

  # Gear Lever's launcher for the old, pre-neo BrowserOS AppImage shares the
  # id `browseros.desktop` with the Nix package's entry
  # (modules/packages/browsers.nix), and the user directory wins: the menu
  # and the default-apps binding kept opening the stale copy. Remove it, but
  # only while it is that Gear Lever entry — any other file by the name is
  # left alone. The AppImage itself stays for Gear Lever to delete.
  home.activation.browserosStaleLauncher = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    stale="''${XDG_DATA_HOME:-$HOME/.local/share}/applications/browseros.desktop"
    if [ -f "$stale" ] && [ ! -L "$stale" ] \
      && grep -q '^Exec=.*/Applications/browseros\.appimage' "$stale"; then
      $DRY_RUN_CMD rm -f "$stale"
    fi
    unset stale
  '';

  # Install zellij's config.kdl as a writable file (see zellijConfigFile in the
  # let-block). Must be writable so zellij can persist runtime config changes
  # without erroring; refreshed each activation so Nix remains source of truth.
  home.activation.zellijConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD install -Dm644 ${zellijConfigFile} "$HOME/.config/zellij/config.kdl"
  '';

  # The file-manager and text-editor MIME bindings, and the FileManager1 D-Bus
  # shadow that used to live in this file, moved to ./default-apps.nix:
  #
  #   app set editor <slug>        app candidates editor
  #   app set fileManager <slug>
  #
  # `editor` (what a double-click opens) stays deliberately separate from
  # `termEditor` (what $EDITOR runs) — they are different questions.

  xdg.configFile = {
    "containers/containers.conf".text = ''
      [engine]
      runtime = "runc"
    '';

    # Vacuum (Rust) — default scan/clean roots. Naming `roots` REPLACES the
    # zero-config default ($HOME), so home is listed explicitly alongside the
    # umbrella workspace; dropping `~` here would silently stop scanning it.
    # These roots also bound deletion (`clean` refuses anything resolving
    # outside them), and /nix is in Vacuum's own deny list — the store is
    # reclaimed via nix-collect-garbage in `rebuild`, never by Vacuum.
    # Overridden per-run by positional paths, `--root`, or $VACUUM_ROOTS.
    #
    # `exclude` lists paths Vacuum never offers or removes, whatever cleaner
    # finds them (Vacuum#20; an older Vacuum ignores the key). Construct's
    # android-skills/ is Google's catalogue vendored verbatim, and one skill
    # keeps upstream pages under references/android/build/, which Vacuum's
    # build-artifacts cleaner took for build output (Vacuum#19 also requires a
    # build file beside build/ now). Losing them breaks the skill's links.
    "vacuum/config.toml".text = ''
      roots = ["~", "/spacecraft-software"]
      exclude = ["/spacecraft-software/construct/android-skills"]
    '';

    # tealdeer (tldr) — auto-update once a week on first invocation.
    # The home-manager activation script also forces a refresh on every
    # nixos-rebuild (see home.activation.tldrUpdate).
    "tealdeer/config.toml".text = ''
      [updates]
      auto_update = true
      auto_update_interval_hours = 168

      [display]
      use_pager = false
      compact = false
    '';
  };

  xdg.dataFile = {
    # ═══════════════════════════════════════════════════════════════════════════
    # FLATPAK — VS Code-family per-app overrides
    # User-level override (wins over system/NixOS overrides). PATH MUST keep
    # /app/bin:/usr/bin first, otherwise the Flatpak's entrypoint isn't found
    # and launch dies with `bwrap: execvp code: No such file or directory`. The
    # host bin dirs follow so the integrated terminal still sees host tools
    # (/run/current-system/sw/bin is also filesystem-exposed below).
    #
    # One text for VS Code and VSCodium, so the two sandboxes cannot drift.
    # Both entrypoints live in /app/bin (`code`, `com.vscodium.codium`).
    #
    # `force = true`: flatpak rewrites this file as a plain (read-only) file
    # out-of-band, so HM finds a foreign file at the path on the next switch
    # and — with a stale `.backup` already present — refuses to back it up
    # ("would be clobbered"). force makes HM overwrite unconditionally with
    # no backup attempt, so activation can't deadlock on this file again.
    # ═══════════════════════════════════════════════════════════════════════════
    "flatpak/overrides/com.visualstudio.code" = ideFlatpakOverride;
    "flatpak/overrides/com.vscodium.codium" = ideFlatpakOverride;

    # ═══════════════════════════════════════════════════════════════════════════
    # HALLOY — Rust + iced multi-server IRCv3 client (GUI)
    # ═══════════════════════════════════════════════════════════════════════════
    # Theme schema mirrors halloy's bundled `ferra.toml`. Servers are left
    # as a commented-out Libera Chat example — drop in your nick / channels
    # to start using.
    "halloy/config.toml".text = ''
      # Steelbore Halloy configuration
      theme = "spacecraft-software"

      [font]
      family = "JetBrainsMono Nerd Font"
      size = 13

      [buffer.timestamp]
      format = "%Y-%m-%d %H:%M:%S"

      # Example server (uncomment + fill in):
      # [servers.libera]
      # nickname = "your-nick"
      # server = "irc.libera.chat"
      # port = 6697
      # use_tls = true
      # channels = ["#nixos", "#rust"]
    '';

    "halloy/themes/spacecraft-software.toml".text = ''
      # Steelbore Halloy Theme — Void Navy / Molten Amber palette
      # Schema mirrors halloy/assets/themes/ferra.toml.

      [general]
      background          = "${steelborePalette.background}"
      horizontal_rule     = "${steelborePalette.accent}"
      scrollbar           = "${steelborePalette.accent}"
      unread_indicator    = "${steelborePalette.foreground}"
      highlight_indicator = "${steelborePalette.success}"
      border              = "${steelborePalette.accent}"

      [text]
      primary   = "${steelborePalette.foreground}"
      secondary = "${steelborePalette.accent}"
      tertiary  = "${steelborePalette.info}"
      success   = "${steelborePalette.success}"
      error     = "${steelborePalette.error}"
      warning   = "${steelborePalette.foreground}"
      info      = "${steelborePalette.info}"
      debug     = "${steelborePalette.accent}"
      trace     = "${steelborePalette.info}"

      [buffer]
      background            = "${steelborePalette.background}"
      background_text_input = "${steelborePalette.background}"
      background_title_bar  = "${steelborePalette.background}"
      timestamp             = "${steelborePalette.accent}"
      action                = "${steelborePalette.success}"
      topic                 = "${steelborePalette.foreground}"
      highlight             = "${steelborePalette.accent}"
      code                  = "${steelborePalette.info}"
      nickname              = "${steelborePalette.foreground}"
      nickname_offline      = "${steelborePalette.accent}"
      url                   = "${steelborePalette.info}"
      selection             = "${steelborePalette.accent}"
      border_selected       = "${steelborePalette.foreground}"

      [buffer.server_messages]
      default = "${steelborePalette.accent}"

      [buttons.primary]
      background                = "${steelborePalette.background}"
      background_hover          = "${steelborePalette.accent}"
      background_selected       = "${steelborePalette.foreground}"
      background_selected_hover = "${steelborePalette.success}"

      [buttons.secondary]
      background                = "${steelborePalette.background}"
      background_hover          = "${steelborePalette.accent}"
      background_selected       = "${steelborePalette.foreground}"
      background_selected_hover = "${steelborePalette.success}"

      # IRC mIRC-style formatting palette. Mappings mirror foot/wezterm
      # — entries the Steelbore palette doesn't model directly
      # (brown, magenta, pink, lightgrey) reuse the closest neighbor.
      [formatting]
      white      = "${steelborePalette.foreground}"
      black      = "${steelborePalette.background}"
      blue       = "${steelborePalette.accent}"
      green      = "${steelborePalette.success}"
      red        = "${steelborePalette.error}"
      brown      = "${steelborePalette.foreground}"
      magenta    = "${steelborePalette.accent}"
      orange     = "${steelborePalette.foreground}"
      yellow     = "${steelborePalette.foreground}"
      lightgreen = "${steelborePalette.success}"
      cyan       = "${steelborePalette.info}"
      lightcyan  = "${steelborePalette.info}"
      lightblue  = "${steelborePalette.info}"
      pink       = "${steelborePalette.error}"
      grey       = "${steelborePalette.accent}"
      lightgrey  = "${steelborePalette.foreground}"
    '';

    # ═══════════════════════════════════════════════════════════════════════════
    # TINY — Rust + crossterm multi-server IRC client (TUI)
    # ═══════════════════════════════════════════════════════════════════════════
    # Tiny is 256-color only (no truecolor), so role tokens come through
    # `convert.x256`, which derives each index from the active palette's hex
    # (6×6×6 cube + gray ramp). Classic's six hand-curated hue-preserving
    # picks are kept as a by-hex override in lib/palette.nix, so switching
    # back to Classic reproduces its original indices exactly.
    # `bg: default` inherits the host terminal's background — which is
    # whatever the active palette's canvas is.
    "tiny/config.yml".text = ''
      # Steelbore Tiny configuration

      # Servers — fill in or use /connect at runtime.
      servers: []

      defaults:
          nicks: [unbreakablemj]
          realname: Mohamed Hammad
          join: []
          tls: true

      log_dir: "~/.local/share/tiny/logs"

      scrollback: 4096

      layout: aligned
      max_nick_length: 16

      # 256-color theme. See note above for the palette → index mapping.
      colors:
          # Per-nick color cycle through the palette.
          nick: [${toString x256.foreground}, ${toString x256.accent}, ${toString x256.success}, ${toString x256.info}, ${toString x256.error}, ${toString x256.success}, ${toString x256.accent}, ${toString x256.foreground}, ${toString x256.info}, ${toString x256.accent}]

          clear:
              fg: default
              bg: default

          user_msg:
              fg: ${toString x256.foreground}            # Molten Amber
              bg: default

          err_msg:
              fg: ${toString x256.error}            # Red Oxide
              bg: default
              attrs: [bold]

          topic:
              fg: ${toString x256.accent}             # Steel Blue
              bg: default
              attrs: [bold]

          cursor:
              fg: ${toString x256.background}             # Void Navy on Molten Amber
              bg: ${toString x256.foreground}

          join:
              fg: ${toString x256.success}             # Radium Green
              bg: default
              attrs: [bold]

          part:
              fg: ${toString x256.error}            # Red Oxide
              bg: default
              attrs: [bold]

          nick_change:
              fg: ${toString x256.success}             # Radium Green
              bg: default
              attrs: [bold]

          faded:
              fg: ${toString x256.accent}             # Steel Blue
              bg: default

          exit_dialogue:
              fg: ${toString x256.foreground}
              bg: ${toString x256.background}

          highlight:
              fg: ${toString x256.success}             # Radium Green for mentions
              bg: default
              attrs: [bold]

          completion:
              fg: ${toString x256.info}            # Liquid Coolant
              bg: default

          timestamp:
              fg: ${toString x256.accent}             # Steel Blue
              bg: default

          tab_active:
              fg: ${toString x256.foreground}            # Molten Amber
              bg: default
              attrs: [bold]

          tab_normal:
              fg: ${toString x256.accent}             # Steel Blue
              bg: default

          tab_new_msg:
              fg: ${toString x256.success}             # Radium Green
              bg: default

          tab_highlight:
              fg: ${toString x256.error}            # Red Oxide
              bg: default
              attrs: [bold]

          tab_joinpart:
              fg: ${toString x256.accent}             # Steel Blue
              bg: default
    '';
  };

  # Chrome Remote Desktop virtual-session launcher (see
  # modules/services/chrome-remote-desktop.nix). CRD starts a headless *X11*
  # virtual server and execs this file, so use LeftWM (Niri/GNOME here are
  # Wayland — CRD can't drive them). Launch leftwm directly under a fresh D-Bus,
  # NOT via the startx-based start-leftwm, which would spawn a second physical
  # Xorg that collides with CRD's virtual X.
  home.file.".chrome-remote-desktop-session" =
    lib.mkIf osConfig.steelbore.services.chromeRemoteDesktop.enable
      {
        executable = true;
        text = ''
          #!${pkgs.runtimeShell}
          export GDK_BACKEND=x11
          export XDG_CURRENT_DESKTOP=leftwm
          exec ${pkgs.dbus}/bin/dbus-run-session -- ${pkgs.leftwm}/bin/leftwm
        '';
      };
}
