# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — greetd + Gantry Login Manager
{
  config,
  lib,
  pkgs,
  primaryUser,
  steelborePalette,
  steelboreIdentity,
  gitway,
  ...
}:

let
  # Wrap each shell-as-session in cosmic-comp's kiosk mode plus WezTerm (the
  # default terminal, as under every Bravais desktop; Rio hangs when its compositor
  # closes it, constraint #11). Without this wrapper greetd execs the bare
  # shell binary in a no-TTY no-compositor context: brush blocks on stdin, ion
  # fails fast, nushell silently swallows its own startup error. The
  # compositor gives the missing display; WezTerm gives the missing PTY; the
  # shell gets a real interactive terminal as it expects.
  #
  # `cosmic-comp <cmd> <args>` runs one program and exits with its status, as
  # cage did, but in Rust (Smithay) and reusing the COSMIC compositor already
  # installed. Every argument after the binary is the child's, so a
  # cosmic-comp flag must never be put first: it would be run as the program.
  # It reads the user's COSMIC config, so COSMIC's own shortcuts stay live.
  mkShellSession =
    {
      name,
      sessionName,
      exec,
      comment,
    }:
    (pkgs.runCommand name
      {
        passthru.providedSessions = [ sessionName ];
      }
      ''
        mkdir -p $out/share/wayland-sessions
        cat > $out/share/wayland-sessions/${sessionName}.desktop <<EOF
        [Desktop Entry]
        Name=${name}
        Comment=${comment}
        Exec=${pkgs.cosmic-comp}/bin/cosmic-comp ${pkgs.wezterm}/bin/wezterm start --always-new-process -- ${exec}
        Type=Application
        DesktopNames=${sessionName}
        EOF
      ''
    );

  # X11 session entry. Used for window managers that need Xorg started by the
  # session itself (greetd does not start Xorg). The Exec line should already
  # bring up an X server — typically via `startx <wm>` from xorg.xinit.
  mkXSession =
    {
      name,
      sessionName,
      exec,
      comment,
    }:
    (pkgs.runCommand "${name}-xsession"
      {
        passthru.providedSessions = [ sessionName ];
      }
      ''
        mkdir -p $out/share/xsessions
        cat > $out/share/xsessions/${sessionName}.desktop <<EOF
        [Desktop Entry]
        Name=${name}
        Comment=${comment}
        Exec=${exec}
        Type=XSession
        DesktopNames=${sessionName}
        EOF
      ''
    );

  ion-shell-session = mkShellSession {
    name = "Ion Shell";
    sessionName = "ion-shell";
    exec = "${pkgs.ion}/bin/ion";
    comment = "Drop to Ion shell";
  };

  nushell-session = mkShellSession {
    name = "Nu Shell";
    sessionName = "nushell";
    exec = "${pkgs.nushell}/bin/nu";
    comment = "Drop to Nu shell";
  };

  brush-session = mkShellSession {
    name = "Brush Shell";
    sessionName = "brush";
    exec = "${pkgs.brush}/bin/brush";
    comment = "Drop to Brush shell";
  };

  # Operator's mjsh — the primary user's login shell, out-of-band at the
  # path users/mj/default.nix sets as `shell`, so it is read back from there
  # rather than restated. If the binary is missing, the Nushell/Brush/Ion
  # sessions remain.
  mjsh-session = mkShellSession {
    name = "MJSH Shell";
    sessionName = "mjsh";
    exec = config.users.users.${primaryUser}.shell;
    comment = "Drop to mjsh (Operator)";
  };

  # Unified `start-<de>` launchers. Every desktop in Bravais exposes the same
  # naming pattern so users (and greetd's environment list) can launch any
  # session without remembering upstream session-binary names.
  #
  # `start-cosmic` is intentionally not defined here — `pkgs.cosmic-session`
  # already ships `bin/start-cosmic` (with login-shell env loading and
  # systemd-unit reset that we don't want to skip), and the cosmic NixOS
  # module pulls cosmic-session into systemPackages. Defining our own would
  # collide on /run/current-system/sw/bin/start-cosmic.
  # The greeter's session list, top to bottom. Gantry has no ordering setting
  # and sorts by file name within a directory, but reads its directories in
  # turn, so each session gets a directory of its own. File names are kept:
  # Gantry remembers the last session by them.
  sessionOrder = [
    "wayland-sessions/mjsh.desktop"
    "wayland-sessions/nushell.desktop"
    "wayland-sessions/brush.desktop"
    "wayland-sessions/ion-shell.desktop"
    "wayland-sessions/margo.desktop"
    "wayland-sessions/niri.desktop"
    "wayland-sessions/ratspace.desktop"
    "xsessions/leftwm.desktop"
    "wayland-sessions/cosmic.desktop"
    "wayland-sessions/gnome.desktop"
    "wayland-sessions/plasma.desktop"
  ];
  sessionDesktops = config.services.displayManager.sessionData.desktops;
  orderedSessions = pkgs.runCommand "gantry-ordered-sessions" { } (
    lib.concatImapStrings (i: entry: ''
      # A desktop that is switched off has no file.
      if [ -e ${sessionDesktops}/share/${entry} ]; then
        mkdir -p $out/${toString i}/${dirOf entry}
        ln -s ${sessionDesktops}/share/${entry} $out/${toString i}/${entry}
      fi
    '') sessionOrder
  );

  mkStartWrapper =
    name: command:
    pkgs.writeShellScriptBin "start-${name}" ''
      exec ${command} "$@"
    '';

  start-gnome = mkStartWrapper "gnome" "${pkgs.gnome-session}/bin/gnome-session";
  start-plasma = mkStartWrapper "plasma" "${pkgs.kdePackages.plasma-workspace}/bin/startplasma-wayland";
  start-niri = mkStartWrapper "niri" "${pkgs.niri}/bin/niri-session";

  # X11 launchers need to bring up Xorg themselves — greetd does NOT start
  # an X server (unlike SDDM/GDM/LightDM). startx is a shell script that
  # internally invokes `xinit`, `xauth`, `xrdb`, and `mcookie` by bare name,
  # so they must be on PATH. greetd's session env doesn't include the xinit
  # bin/, hence the explicit prefix below.
  #
  # On unstable these are top-level (pkgs.xinit etc.) and the legacy
  # pkgs.xorg.* paths warn. On stable 25.11 only the xorg.* paths exist.
  # The `or`-fallback evaluates clean on both channels — same
  # stable/unstable split as xfce4-terminal (CONSTRAINTS.md #5).
  xinitPkg = pkgs.xinit or pkgs.xorg.xinit;
  xauthPkg = pkgs.xauth or pkgs.xorg.xauth;
  xrdbPkg = pkgs.xrdb or pkgs.xorg.xrdb;
  startxPath = "${xinitPkg}/bin:${xauthPkg}/bin:${xrdbPkg}/bin:${pkgs.util-linux}/bin";

  # Plasma X11 is gone: Plasma 6.8 (NixOS 26.11) ships only the Wayland
  # session — plasma-workspace has no `startplasma-x11` and nixpkgs removed
  # kwin-x11 as EOL upstream. Its startx entry is retired with it; Plasma
  # (Wayland) is the KDE session.

  # LeftWM's screen lock (CONSTRAINTS.md #45): xsecurelock, with Gantry's
  # screensaver drawn inside it.
  #
  # nixpkgs builds xsecurelock against the `login` PAM service, the session
  # entry stack the fingerprint policy keeps password-only for other
  # reasons; it is rebuilt here against a service of its own, declared in
  # modules/desktops/leftwm.nix and denied fingerprint in
  # modules/hardware/fingerprint.nix.
  xsecurelock = pkgs.xsecurelock.overrideAttrs (old: {
    configureFlags = map (
      flag:
      if lib.hasPrefix "--with-pam-service-name=" flag then
        "--with-pam-service-name=xsecurelock"
      else
        flag
    ) old.configureFlags;
  });

  # The saver xsecurelock runs on each monitor. It may draw only into the
  # window xsecurelock hands it ($XSCREENSAVER_WINDOW): every other window
  # stays behind the lock. WezTerm cannot draw into another window, so this
  # one terminal is Alacritty (`--embed`). xsecurelock owns the keyboard and
  # pointer, so Gantry never sees a key, let alone the password; xsecurelock
  # stops the saver when it unlocks. Gantry paints its own colours (the
  # active theme, from SPACECRAFT_THEME); this config only sizes the cells
  # and paints the canvas behind them.
  # Every terminal's font (lib/terminal-theme.nix).
  terminalFont = (import ../../lib/terminal-theme.nix steelborePalette).theme.font;
  wallpaper = import ../../lib/wallpaper.nix;
  # Cyclorama (pkgs/cyclorama) shows the login wallpaper; it draws the X root window
  # itself (no feh) and paints the `background` fill if the image is missing.
  cyclorama =
    (import ../../pkgs {
      inherit pkgs;
      steelboreToml = steelborePalette.tomlFile;
    }).cyclorama;
  saverAlacritty = (pkgs.formats.toml { }).generate "steelbore-lock-saver.toml" {
    font = {
      normal.family = terminalFont;
      size = 12.0;
    };
    window = {
      padding = {
        x = 0;
        y = 0;
      };
      opacity = 1.0;
    };
    colors.primary.background = steelborePalette.background;
  };
  lockSaver = pkgs.writeShellScript "steelbore-lock-saver" ''
    exec ${pkgs.alacritty}/bin/alacritty --embed "$XSCREENSAVER_WINDOW" \
      --config-file ${saverAlacritty} \
      -e ${lib.getExe config.services.gantry.package} saver run
  '';

  # What xss-lock runs. The password prompt takes the palette's canvas and
  # text, with its error role for warnings; Gantry already shows the clock,
  # so xsecurelock's own date line is off. BLANK_TIMEOUT -1 leaves blanking
  # to steelbore-x-idle's DPMS timer (360 s), as before.
  lockCommand = pkgs.writeShellScript "steelbore-x-lock" ''
    export XSECURELOCK_SAVER=${lockSaver}
    export XSECURELOCK_BLANK_TIMEOUT=-1
    export XSECURELOCK_SHOW_DATETIME=0
    export XSECURELOCK_PASSWORD_PROMPT=asterisks
    export XSECURELOCK_FONT='${terminalFont}:size=14'
    export XSECURELOCK_AUTH_BACKGROUND_COLOR='${steelborePalette.background}'
    export XSECURELOCK_AUTH_FOREGROUND_COLOR='${steelborePalette.foreground}'
    export XSECURELOCK_AUTH_WARNING_COLOR='${steelborePalette.error}'
    exec ${xsecurelock}/bin/xsecurelock
  '';

  # LeftWM session — split into two scripts to avoid shell-quoting hell.
  #
  # The OUTER script (`leftwm-xinitrc`) is what startx execs. It sets up
  # X-only env vars (GDK_BACKEND, fixed SSH_AUTH_SOCK), joins the session
  # bus, and runs the INNER script.
  #
  # The INNER script (`leftwm-session-inner`) spawns the autostart services
  # in the background and execs leftwm.
  #
  # Which session bus: the systemd USER bus ($XDG_RUNTIME_DIR/bus), the one
  # every other session uses. eww (GTK) fails to initialise without a session
  # bus, but greetd does not export DBUS_SESSION_BUS_ADDRESS, so this script
  # sets it. It used to run `dbus-run-session` instead, and that PRIVATE bus
  # broke everything that talks to the Secret Service: the gnome-keyring that
  # pam_gnome_keyring unlocked at login lives on the user bus, so on the
  # private one `org.freedesktop.secrets` either did not exist or
  # D-Bus-activated a second, locked daemon. That is what made
  # steelbore-keyring-check report "no default collection" and gitway-add
  # (which reads its biometric-enrolled passphrase through oo7 on the session
  # bus) hang with no prompt. dbus-run-session stays only as the fallback for
  # a login with no user manager.
  #
  # Why GDK_BACKEND=x11: forces eww/dunst onto X11 without probing
  # Wayland (we're under leftwm, X11-only).
  #
  # leftwm's own `themes/current/up` handles picom, dunst, and eww
  # (modules/desktops/leftwm.nix); session bring-up here is minimal.
  leftwm-session-inner = pkgs.writeShellScript "leftwm-session-inner" ''
    ${pkgs.numlockx}/bin/numlockx on &
    ${
      gitway.packages.${pkgs.stdenv.hostPlatform.system}.default
    }/bin/gitway-add "$HOME/.ssh/id_ed25519" &
    # Polkit authentication agent. Niri spawns one via spawn-at-startup
    # (users/mj/niri.nix); LeftWM had NONE, so every polkit-mediated action
    # here failed with no dialog at all — including `fprintd-enroll`, which
    # needs net.reactivated.fprint.device.enroll, and udisks mounts and
    # Flatpak installs.
    #
    # Spawned here rather than from the theme's `up` script
    # (modules/desktops/leftwm.nix): `up` re-runs on EVERY LoadTheme, and this
    # very script issues one a second from now, so an agent placed there would
    # accumulate one process per theme load. polkit-gnome is GTK3, which is
    # correct for LeftWM's X11 session.
    ${pkgs.polkit_gnome}/libexec/polkit-gnome-authentication-agent-1 &
    # NetworkManager tray icon, here for the polkit agent's reason. Nothing
    # runs XDG autostart under LeftWM (Niri gets it that way), and
    # --indicator is required: eww's systray speaks StatusNotifierItem
    # only, and without it nm-applet on X11 docks as an XEmbed icon that
    # no tray here would show.
    ${pkgs.networkmanagerapplet}/bin/nm-applet --indicator &
    # Diagnose the keyring before any browser can mint a fresh Safe Storage
    # key off a broken one. Read-only; exits non-zero and notifies on trouble.
    # The delay lets pam_gnome_keyring's daemon settle first.
    ( sleep 5 ; steelbore-keyring-check ) &
    # Idle lock + blank, and lock before suspend (CONSTRAINTS.md #45).
    # gtklock is Wayland-only (ext-session-lock), so X sessions lock with
    # xsecurelock (steelbore-x-lock above), Gantry's screensaver inside it.
    # steelbore-x-idle (modules/desktops/shared.nix) arms the X server's
    # screensaver at 300 s and DPMS off at 360 s, or clears both while
    # Caffeine is on; xss-lock runs the lock when the screensaver fires, on
    # `loginctl lock-session` (Mod+L, Ctrl+Alt+L) and before sleep.
    # --transfer-sleep-lock: xsecurelock releases xss-lock's sleep delay
    # (XSS_SLEEP_LOCK_FD) once the lock is up, so suspend never outruns the
    # lock. Started here, not in the theme's `up` script, for the polkit
    # agent's reason above.
    steelbore-x-idle
    ${pkgs.xss-lock}/bin/xss-lock --transfer-sleep-lock -- ${lockCommand} &
    # After leftwm is up, force-apply the Steelbore theme and re-set the
    # root background. Both calls must happen AFTER leftwm starts:
    #
    # - leftwm 0.5.4 does not auto-load themes/current/theme.ron on
    #   session start; without LoadTheme the focused border falls back
    #   to leftwm's hardcoded red.
    # - leftwm clobbers the root window background on startup to its
    #   default grey (#333333); the wallpaper must be set AFTER leftwm or
    #   it gets overwritten and gaps between tiled windows show as grey.
    #
    # The wallpaper is the same loose file Niri shows (lib/wallpaper.nix),
    # not Nix-managed; Cyclorama draws it on the root window, or the solid
    # background-role fill if it is ever missing, exactly as Niri does.
    #
    # The one-second sleep gives leftwm's IPC socket and root grab
    # time to settle.
    (
      sleep 1
      ${pkgs.leftwm}/bin/leftwm-command "LoadTheme $HOME/.config/leftwm/themes/current/theme.ron"
      ${lib.getExe cyclorama} apply --fill '${steelborePalette.background}' "$HOME"/${lib.escapeShellArg wallpaper.file}
    ) &
    exec ${pkgs.leftwm}/bin/leftwm
  '';

  leftwm-xinitrc = pkgs.writeShellScript "leftwm-xinitrc" ''
    export GDK_BACKEND=x11
    # Chromium-family browsers (Chrome, Brave, Edge, Opera) and Electron apps read
    # XDG_SESSION_TYPE to choose the ozone backend. Without this they probe
    # WAYLAND_DISPLAY and crash because there is no Wayland compositor under
    # LeftWM. ELECTRON_OZONE_PLATFORM_HINT covers Electron 28+.
    export XDG_SESSION_TYPE=x11
    export ELECTRON_OZONE_PLATFORM_HINT=x11
    # Silence AT-SPI D-Bus errors in X11-only sessions (no a11y bridge running).
    export NO_AT_BRIDGE=1
    export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/gitway-agent.sock"
    # XDG_CURRENT_DESKTOP routes xdg-desktop-portal's per-DE config to
    # the GTK appearance backend (see xdg.portal.config.leftwm in
    # modules/theme/dark-mode.nix). Without it, the portal falls
    # through to `common`, which under multi-DE configPackages can
    # resolve appearance to a non-existent backend; libadwaita then
    # silently launches light.
    export XDG_CURRENT_DESKTOP=leftwm
    if [ -S "$XDG_RUNTIME_DIR/bus" ]; then
      export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"
      # D-Bus-activated services (gcr-prompter for keyring unlocks, portals,
      # polkit dialogs) start from the user manager's environment, so they
      # need this session's display to draw on. Only display-scoped names
      # are imported, and they are withdrawn again when leftwm exits, so a
      # later Wayland session on the same user manager does not inherit a
      # dead DISPLAY.
      #
      # systemd only, never `dbus-update-activation-environment`: that also
      # writes the bus's own activation environment, which D-Bus offers no
      # way to unset, so a dead DISPLAY would outlive the session. With
      # dbus-broker (NixOS's bus) every activation goes through a systemd
      # unit, so the systemd environment is the one that counts.
      # Only names that are set: startx may leave XAUTHORITY unset.
      imported=""
      for v in DISPLAY XAUTHORITY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE; do
        printenv "$v" >/dev/null && imported="$imported $v"
      done
      # shellcheck disable=SC2086
      ${pkgs.systemd}/bin/systemctl --user import-environment $imported
      ${leftwm-session-inner}
      status=$?
      # shellcheck disable=SC2086
      ${pkgs.systemd}/bin/systemctl --user unset-environment $imported
      exit "$status"
    fi
    exec ${pkgs.dbus}/bin/dbus-run-session -- ${leftwm-session-inner}
  '';

  start-leftwm = pkgs.writeShellScriptBin "start-leftwm" ''
    export PATH="${startxPath}:$PATH"
    touch "$HOME/.serverauth.$$"
    exec ${xinitPkg}/bin/startx ${leftwm-xinitrc} "$@"
  '';

  leftwm-xsession = mkXSession {
    name = "LeftWM";
    sessionName = "leftwm";
    exec = "${start-leftwm}/bin/start-leftwm";
    comment = "LeftWM tiling window manager (X11)";
  };

  # Hide the upstream gnome-wayland.desktop alias — it's a duplicate of
  # gnome.desktop with only a different localized Name. Listed first in
  # sessionPackages so symlinkJoin's first-wins merge keeps our shadow.
  # GNOME X11 is not added back: gnome-session 49 ships no xsessions/
  # directory; reintroducing it would require pinning an older release
  # which is out of scope for Bravais.
  gnome-wayland-hidden =
    pkgs.runCommand "gnome-wayland-hidden"
      {
        passthru.providedSessions = [ "gnome-wayland" ];
      }
      ''
        mkdir -p $out/share/wayland-sessions
        cat > $out/share/wayland-sessions/gnome-wayland.desktop <<EOF
        [Desktop Entry]
        Type=Application
        Name=GNOME on Wayland (hidden)
        NoDisplay=true
        Hidden=true
        Exec=true
        EOF
      '';

in
{
  # greetd display manager with Gantry (Spacecraft Software's greeter; it
  # replaced tuigreet). gantry.nixosModules.default (flake.nix) enables greetd,
  # runs Gantry on the bare VT and reprograms the console palette to the
  # active theme, which it reads from /etc/steelbore/theme.toml
  # (modules/theme/declaration.nix). Sessions come from the same
  # services.displayManager.sessionData.desktops that tuigreet was given; a
  # directory named `xsessions` is treated as X11.
  services.gantry = {
    enable = true;
    mode = "vt";

    # Fingerprint stays OFF at the greeter: modules/hardware/fingerprint.nix
    # denies fprintAuth on `greetd` because a fingerprint login leaves the
    # login keyring locked (the 2026-07-21 / 07-25 browser logouts). Stated
    # here too so Gantry never shows a scanner that PAM will not run.
    fingerprint.enable = false;

    # The ordered directories first, then everything, so a session missing
    # from the list still shows (Gantry drops repeated names).
    settings.session_dirs =
      lib.imap1 (i: entry: "${orderedSessions}/${toString i}/${dirOf entry}") sessionOrder
      ++ [
        "${sessionDesktops}/share/wayland-sessions"
        "${sessionDesktops}/share/xsessions"
      ];

    settings.general = {
      # The identity banner (lib/identity.nix), never a literal here.
      greeting = steelboreIdentity.banner;
      # No synthetic "Shell" entry: a bare shell under greetd has no TTY or
      # compositor (see mkShellSession above), so shells are offered only
      # through their cosmic-comp + WezTerm session files.
      default_session = [ ];
      # Every X session's Exec already runs startx (start-leftwm); a
      # wrapper would start a second X server. Same
      # reason tuigreet ran with --no-xsession-wrapper.
      xsession_wrapper = [ ];
      # Film-style digital rain behind the login box.
      effect = "matrix";
      # On the console, swap in a copy of the console font with half-width
      # katakana while Gantry runs; the original is restored on exit.
      console_font = true;
    };
  };

  # Pin the default session. Required because we enable several desktops at
  # once and more than one upstream module now claims this option at the same
  # priority: plasma6.nix sets `mkDefault "plasma"` and niri.nix (added on
  # nixos-unstable) sets `mkDefault "niri"`, which collide with
  # "conflicting definition values" and fail evaluation. A plain definition
  # (priority 100) outranks both mkDefaults — no mkForce needed. Niri is the
  # primary session here. Gantry reads the session directories, not this
  # option, and remembers the returning user's last session itself; this only
  # settles the module-system conflict and the sessionNames assertion.
  services.displayManager.defaultSession = "niri";

  # Ensure session packages are registered.
  # GNOME sessions are registered automatically via services.desktopManager.gnome.enable.
  # LeftWM is registered via our own leftwm-xsession (NOT
  # services.xserver.windowManager.leftwm.enable — that path generates an
  # xsession whose Exec runs leftwm directly without an X server, which
  # crash-loops under greetd).
  services.displayManager.sessionPackages = [
    # Listed first so symlinkJoin's first-wins merge keeps our overrides
    # over the upstream packages' duplicates/broken entries.
    gnome-wayland-hidden
  ]
  ++ (with pkgs; [
    niri
    cosmic-session
    ion-shell-session
    nushell-session
    brush-session
  ])
  ++ [
    mjsh-session
    leftwm-xsession
  ];

  # Available sessions for greetd environments
  # All desktops share a unified `start-<de>` naming scheme.
  # start-margo is margo's own crash-budget supervisor (pkgs/margo), so like
  # start-cosmic it is not wrapped here; it is listed only when Margo is on.
  environment.etc."greetd/environments".text = ''
    start-niri
    ${lib.optionalString config.steelbore.desktops.margo.enable "start-margo"}
    ${lib.optionalString config.steelbore.desktops.ratspace.enable "start-ratspace"}
    start-cosmic
    start-plasma
    start-gnome
    start-leftwm
    nu
    brush
    ion
    ${config.users.users.${primaryUser}.shell}
  '';

  environment.systemPackages = [
    start-gnome
    start-plasma
    start-niri
    start-leftwm
  ];

  # PAM configuration for greetd
  security.pam.services.greetd.enableGnomeKeyring = true;
}
