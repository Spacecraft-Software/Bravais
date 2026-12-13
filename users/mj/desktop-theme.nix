# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: GTK/Qt theming, cursor, dconf, MIME defaults, DE glue
# Split from home.nix in Phase D (elegance plan 3.1); zero behavior change.
{
  config,
  lib,
  pkgs,
  steelborePalette,
  themeAssets,
  ...
}:

let
  dropdownAppId = (import ../../lib/dropdown-terminal.nix).appId;
  tiling = import ../../lib/tiling.nix;
  # Karousel's built-in window rules (0.17), plus the drop-down terminal.
  # See the KWIN section below.
  karouselWindowRules = builtins.toJSON [
    {
      class = "(org[.]kde[.])?plasmashell";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?polkit-kde-authentication-agent-1";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?kded6";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?kcalc";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?kfind";
      tile = true;
    }
    {
      class = "(org[.]kde[.])?kruler";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?krunner";
      tile = false;
    }
    {
      class = "(org[.]kde[.])?yakuake";
      tile = false;
    }
    {
      class = "wl-copy|wl-paste";
      caption = "wl-clipboard";
      tile = false;
    }
    {
      class = "steam";
      caption = "Steam Big Picture Mode";
      tile = false;
    }
    {
      class = "zoom";
      caption = "Zoom Cloud Meetings|zoom|zoom <2>";
      tile = false;
    }
    {
      class = "jetbrains-.*";
      caption = "splash";
      tile = false;
    }
    {
      class = "jetbrains-.*";
      caption = "Unstash Changes|Paths Affected by stash@.*";
      tile = true;
    }
    {
      class = dropdownAppId;
      tile = false;
    }
  ];
  # ── §11.6.5: the platform preference must agree with the palette ──────────
  # Standard §11.6.5 requires an OS to keep the platform's color-scheme
  # preference in agreement with the declared palette's polarity. These keys
  # used to be hard-coded to dark, which was correct for every palette except
  # one: `steelbore-navywhite` is light-canvas (§11.3.4), and a NavyWhite
  # system telling toolkits `prefer-dark` is exactly the inconsistency that
  # clause forbids — third-party applications read only the platform
  # preference, so they would render dark chrome around a light interface.
  #
  # `org.gnome.desktop.interface.color-scheme` is the key that matters: both
  # xdg-desktop-portal-gnome and -gtk serve it as
  # org.freedesktop.appearance.color-scheme to libadwaita apps, which is how a
  # bare Niri/LeftWM session has an appearance preference at all (see
  # modules/theme/dark-mode.nix).
  isLight = steelborePalette.meta.polarity == "light";
  colorScheme = if isLight then "prefer-light" else "prefer-dark";
  gtkThemeName = if isLight then "adw-gtk3" else "adw-gtk3-dark";
  iconThemeName = if isLight then "Papirus-Light" else "Papirus-Dark";
  qtStyleName = if isLight then "adwaita" else "adwaita-dark";
in
{
  # The browser and image-viewer MIME bindings that used to live here moved to
  # ./default-apps.nix, where every handler role is decided in one place:
  #
  #   app set browser <slug>       app candidates browser
  #   app set imageViewer <slug>
  #
  # $BROWSER (shell.nix) reads the same registry entry, so the two can no
  # longer disagree. Handler choices are made in the repo-root
  # default-apps.nix; the MIME lists live in lib/default-apps.nix.

  xdg.configFile = {
    # COSMIC's cosmic-settings-daemon overwrites HM's gtk-4.0/gtk.css and
    # gtk-3.0/gtk.css (the latter since 2026-10-06) with its own
    # `cosmic/dark.css` symlink whenever the theme syncs.
    # On the next nixos-rebuild HM sees a foreign file at the path it
    # expects to own and refuses to activate ("would be clobbered").
    # `force = true` tells HM to overwrite unconditionally; cosmic
    # re-asserts its symlink moments later, producing at most a brief
    # theme flicker right after activation.
    "gtk-3.0/gtk.css".force = true;
    "gtk-4.0/gtk.css".force = true;

    # Suppress gnome-keyring's SSH component so it doesn't override
    # SSH_AUTH_SOCK (which gitway-agent points at /run/user/$UID/gitway-agent.sock
    # via /etc/environment.d/10-gitway-agent.conf). PAM still launches
    # gnome-keyring-daemon for secrets/keyring; this file shadows the system
    # autostart and the daemon honors Hidden=true to skip its SSH agent.
    "autostart/gnome-keyring-ssh.desktop".text = ''
      [Desktop Entry]
      Type=Application
      Name=SSH Key Agent
      Hidden=true
    '';

    # Suppress IBus autostarts that surface as Wayland-session popups.
    # i18n.inputMethod = ibus (modules/core/locale.nix) is required to
    # silence COSMIC's "no input method configured" notification — that
    # check keys off QT_IM_MODULE / GTK_IM_MODULE / XMODIFIERS, which the
    # option sets globally. The option also installs two autostart files
    # that misbehave under non-GNOME Wayland sessions:
    #   • Panel (Wayland Gtk3) — a tray widget we don't need
    #   • ibus-daemon          — under Niri, the daemon prints its long
    #                            "IBus should be called from the desktop
    #                            session in Wayland..." help text, which
    #                            dunst surfaces as a notification.
    # We shadow both with Hidden=true. ibus-daemon dbus-activates on
    # demand if any client really needs it.
    "autostart/org.freedesktop.IBus.Panel.Wayland.Gtk3.desktop".text = ''
      [Desktop Entry]
      Type=Application
      Name=IBus Panel (Wayland)
      Hidden=true
    '';

    "autostart/ibus-daemon.desktop".text = ''
      [Desktop Entry]
      Type=Application
      Name=IBus Daemon
      Hidden=true
    '';

    # COSMIC custom keybinds. cosmic-settings stores user-edited shortcuts
    # in this RON file at ~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom.
    # The COSMIC 1.0-alpha schema supports multiple bindings mapped to the
    # same action, so we ship pairs (Ctrl+Space + Super+Space → input-source
    # switch) here. Super+Return spawns WezTerm, the terminal it opens in
    # every other session; System(Terminal) would open COSMIC's own default,
    # cosmic-term, which Super+T keeps. Super+Shift+C runs
    # steelbore-caffeine, matching Niri, LeftWM and Plasma: on COSMIC it holds
    # an org.freedesktop.ScreenSaver inhibit, the one cosmic-idle honours
    # (modules/desktops/shared.nix). It cannot flip the Caffeine panel applet,
    # which keeps its inhibit in its own process; either one keeps the
    # machine awake. COSMIC binds nothing to Super+Shift+C by default.
    # Super alone opens the App Library, and Super+Shift+D does too: the
    # app-menu key in every session (Kickoff on Plasma, the app grid on
    # GNOME, rofi drun on LeftWM). COSMIC binds nothing to Super+Shift+D.
    # Super+L locks, as in every session; COSMIC's own lock key is
    # Super+Escape (kept) and Super+L is its vim focus-right.
    # XF86Tools is the ThinkPad's F9 gear key (thinkpad_acpi KEY_CONFIG). It
    # opens COSMIC Settings, as it opens System Settings on Plasma and GNOME
    # Settings on GNOME by their own defaults; COSMIC binds nothing to it.
    # Super+Shift+E opens the log-out dialog (System(LogOut), COSMIC's
    # Super+Shift+Escape kept), Super+Shift+U runs the keyring rescue and
    # Super+Shift+/ opens Settings on the Keyboard page, as the exit,
    # keyring and cheat-sheet keys do under Niri, LeftWM and Margo. COSMIC
    # binds none of the three by default.
    # Super+Ctrl+A opens wiremix and Super+Ctrl+B bluetui, both in WezTerm,
    # as in every session; Super+Shift+A opens Settings on the Sound page,
    # COSMIC's own mixer, where the WMs open pavucontrol, and Super+Shift+B
    # its Bluetooth page, where they open overskride. COSMIC binds none of
    # the four. Its stock Super+A (App Library) and Super+B (web browser)
    # stay as shipped.
    # Super+` toggles the drop-down terminal through steelbore-dropdown
    # (modules/desktops/dropdown-terminal.nix), as in every session; COSMIC
    # binds nothing to it.
    # Note: home-manager makes the file read-only, so future tweaks via the
    # Settings UI silently fail until the binding is also added/removed here.
    # force = true: before the first activation COSMIC may have written a real
    # file here, and HM would back it up to `custom.backup`; a `.backup` left
    # by an earlier run then aborts the whole activation ("would be clobbered
    # by backing up"), which strands every user-level change, GNOME and Plasma
    # keys included (constraint #30).
    "cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom".force = true;
    "cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom".text = ''
      {
          (
              modifiers: [
                  Ctrl,
              ],
              key: "space",
          ): System(InputSourceSwitch),
          (
              modifiers: [
                  Super,
              ],
              key: "space",
          ): System(InputSourceSwitch),
          (
              modifiers: [
                  Super,
              ],
          ): System(AppLibrary),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "d",
          ): System(AppLibrary),
          (
              modifiers: [
                  Super,
                  Ctrl,
              ],
              key: "a",
          ): Spawn("wezterm start -- wiremix"),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "a",
          ): Spawn("cosmic-settings sound"),
          (
              modifiers: [
                  Super,
                  Ctrl,
              ],
              key: "b",
          ): Spawn("wezterm start -- bluetui"),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "b",
          ): Spawn("cosmic-settings bluetooth"),
          (
              modifiers: [
                  Super,
              ],
              key: "d",
          ): System(Launcher),
          (
              modifiers: [
                  Super,
              ],
              key: "slash",
          ): Disable,
          (
              modifiers: [
                  Super,
              ],
              key: "Return",
          ): Spawn("wezterm start"),
          (
              modifiers: [
                  Super,
              ],
              key: "grave",
          ): Spawn("steelbore-dropdown"),
          (
              modifiers: [
                  Super,
              ],
              key: "t",
          ): System(Terminal),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "c",
          ): Spawn("steelbore-caffeine"),
          (
              modifiers: [
                  Super,
              ],
              key: "l",
          ): System(LockScreen),
          (
              modifiers: [
                  Super,
              ],
              key: "f",
          ): Fullscreen,
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "f",
          ): Maximize,
          (
              modifiers: [],
              key: "XF86Tools",
          ): Spawn("cosmic-settings"),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "e",
          ): System(LogOut),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "u",
          ): Spawn("steelbore-keyring-unlock"),
          (
              modifiers: [
                  Super,
                  Shift,
              ],
              key: "slash",
          ): Spawn("cosmic-settings keyboard"),
      }
    '';

    # ═══════════════════════════════════════════════════════════════════════════
    # KWIN — Karousel, scrolling tiling
    # ═══════════════════════════════════════════════════════════════════════════
    # Karousel tiles Plasma the way Niri, GNOME's PaperWM and Margo's
    # scroller do: windows are columns on a strip that scrolls sideways, and
    # Super+R cycles Niri's preset widths (1/3, 1/2, 2/3). Its keys are
    # pinned to the shared scheme in plasma.nix. Krohnkite, the master-stack
    # tiler used until 2026-12-13, stays installed but disabled.
    #
    # Gaps are the shared gap (lib/tiling.nix) at the screen edge and between
    # columns, as in every Bravais session (Karousel's defaults are 16
    # outside, 8 inside).
    #
    # Karousel's windowRules replace its built-in list wholesale, so the list
    # below is that list plus the drop-down terminal (lib/dropdown-terminal.nix),
    # which steelbore-dropdown places at the top of the screen and must never
    # be pulled into the strip. The upstream regexes are respelled with [.]
    # for \. so no backslash has to survive both KConfig and JSON escaping.
    # Karousel has no default column width: a new column takes the size the
    # window appears with, so a browser that opens maximized became a
    # screen-wide column. steelbore-plasma-unmax (plasma.nix) gives every new
    # tiled window the shared column width instead, as Niri does.
    #
    # Karousel, like Krohnkite, learns that a window stopped being maximized
    # only from maximizedAboutToChange, which is why steelbore-plasma-unmax
    # restores with a maximize-then-restore bounce (plasma.nix).
    #
    # Focus follows the pointer, as on GNOME (`sloppy`), COSMIC, Margo and
    # LeftWM: a window takes focus when the pointer enters it and keeps it
    # over the desktop (FocusFollowsMouse; FocusUnderMouse would drop it),
    # without being raised; a click still raises. DelayFocusInterval 0 moves
    # focus at once instead of after KWin's 300 ms, as GNOME's
    # focus-change-on-pointer-rest = false does.
    "kwinrc".text = ''
      [Windows]
      FocusPolicy=FocusFollowsMouse
      AutoRaise=false
      DelayFocusInterval=0

      [Plugins]
      karouselEnabled=true
      krohnkiteEnabled=false
      steelbore-gesturesEnabled=true
      steelbore-plasma-unmaxEnabled=true

      [Script-karousel]
      gapsOuterTop=${toString tiling.gap}
      gapsOuterBottom=${toString tiling.gap}
      gapsOuterLeft=${toString tiling.gap}
      gapsOuterRight=${toString tiling.gap}
      gapsInnerHorizontal=${toString tiling.gap}
      gapsInnerVertical=${toString tiling.gap}
      presetWidths=33.333%, 50%, 66.667%
      windowRules=${karouselWindowRules}

      [Script-krohnkite]
      ignoreClass=${dropdownAppId}
    '';

    # ═══════════════════════════════════════════════════════════════════════════
    # KWALLET — Pre-enable GPG backend
    # The wallet itself must be created manually via KWallet Manager:
    #   File → New Wallet → choose GPG encryption → select your GPG key.
    #
    # KWallet stays for KDE's own clients, but never serves the Secret
    # Service (constraint #61): with apiEnabled on, ksecretd claims
    # org.freedesktop.secrets ahead of gnome-keyring at every Plasma login,
    # and every browser and Electron app then reads its Safe Storage key from
    # KWallet instead of the login keyring every other session uses: signed
    # out on Plasma, and signed out again elsewhere after a Plasma login.
    # ═══════════════════════════════════════════════════════════════════════════
    "kwalletrc".text = ''
      [Wallet]
      Default Wallet=kdewallet
      Enabled=true
      First Use=false

      [gpg]
      use=true

      [org.freedesktop.secrets]
      apiEnabled=false
    '';
  };

  dconf.settings = {
    # GNOME keybindings live in ./gnome.nix.

    # ── Dark Mode (Niri + LeftWM appearance source) ─────────────────────────
    "org/gnome/desktop/interface" = {
      color-scheme = colorScheme;
      gtk-theme = gtkThemeName;
      icon-theme = iconThemeName;
      cursor-theme = "Bibata-Modern-Classic";
      cursor-size = 24;
      font-name = "Hack Nerd Font 11";
      document-font-name = "Hack Nerd Font 11";
      monospace-font-name = "JetBrainsMono Nerd Font 11";
    };
  };

  # ─── System-wide Dark Mode (Niri + LeftWM) ───────────────────────────────
  # Per-user side of modules/theme/dark-mode.nix. HM's gtk module writes
  # ~/.config/gtk-{3,4}.0/settings.ini with the theme names and
  # gtk-application-prefer-dark-theme=true; it also writes the matching
  # gsettings keys via dconf. The qt module exports QT_QPA_PLATFORMTHEME +
  # QT_STYLE_OVERRIDE through the systemd user env so Qt apps inherit
  # them at process start. Under GNOME/COSMIC/Plasma sessions these are
  # mostly inert — those DEs' own appearance daemons take precedence in
  # their own sessions; this layer "wins" only under Niri / LeftWM.
  gtk = {
    enable = true;
    theme = {
      name = gtkThemeName;
      package = pkgs.adw-gtk3;
    };
    # HM 25.11 deprecates the legacy gtk4.theme default at
    # home.stateVersion >= "26.05" (it becomes null and HM stops writing
    # gtk-theme-name into ~/.config/gtk-4.0/settings.ini). Bind it
    # explicitly to keep the legacy behavior across the upgrade and
    # silence the activation warning.
    gtk4.theme = {
      name = gtkThemeName;
      package = pkgs.adw-gtk3;
    };
    # The palette's libadwaita / GTK named colours, from the Theme repository's
    # generated `Desktops/GNOME/themes/<slug>/gtk.css` (GTK 4) and
    # `Desktops/XFCE/themes/<slug>/gtk.css` (GTK 3). adw-gtk3 supplies the
    # widget styling; these @define-color overrides recolour it to the active
    # palette — accent, destructive, success, warning, window/view/headerbar/
    # card/popover fills. Null for a local theme, which keeps adw-gtk3's own
    # colours. (Both `gtk.css` files are force-owned above because COSMIC
    # rewrites them; this is the content HM writes there.)
    gtk4.extraCss = lib.optionalString (themeAssets.gtk4Css != null) (
      builtins.readFile themeAssets.gtk4Css
    );
    # The bar reset appended after it: this file is a USER-priority provider,
    # which GTK ranks above the APPLICATION-priority stylesheet eww loads, so
    # the Theme file's `button { background-color: … }` beats eww.scss's own
    # transparent reset whatever its specificity, and drew a filled pill
    # behind every clickable bar indicator and tag. Scoped to the
    # `steelbore-bar` class the LeftWM bar's root widget carries
    # (modules/desktops/leftwm.nix); structural only, no colour values.
    gtk3.extraCss =
      lib.optionalString (themeAssets.gtk3Css != null) (builtins.readFile themeAssets.gtk3Css)
      + ''

        .steelbore-bar button,
        .steelbore-bar button:hover,
        .steelbore-bar button:active,
        .steelbore-bar button:checked {
            background-color: transparent;
            background-image: none;
        }
      '';
    iconTheme = {
      name = iconThemeName;
      package = pkgs.papirus-icon-theme;
    };
    cursorTheme = {
      name = "Bibata-Modern-Classic";
      package = pkgs.bibata-cursors;
      size = 24;
    };
    font = {
      name = "Hack Nerd Font";
      size = 11;
    };
  };

  # Force HM to own ~/.gtkrc-2.0 (the gtk2 module writes it at this exact
  # key). DEs in the session blank/rewrite it out-of-band, so HM finds a
  # foreign file on the next switch and — with a stale .backup present —
  # aborts activation ("would be clobbered by backing up"). force overwrites
  # unconditionally with no backup attempt. Same fix as the VSCode flatpak
  # override above. Key must match gtk2's `configLocation` exactly. The gtk2
  # module sets force = false explicitly, so mkForce is needed to override it.
  home.file."${config.home.homeDirectory}/.gtkrc-2.0".force = lib.mkForce true;

  qt = {
    enable = true;
    # `adwaita` brings in adwaita-qt(6) + qadwaitadecorations. HM marks
    # `gnome` (qgnomeplatform) as deprecated in 25.11. `qtct` would need
    # a runtime GUI to configure — not declarative.
    platformTheme.name = "adwaita";
    # `style.name` selects the widget style explicitly rather than relying on
    # color-scheme inference, so it has to follow the palette's polarity too
    # (§11.6.5) — otherwise a light palette gets dark Qt chrome.
    style.name = qtStyleName;
  };

  # Single cursor across X11 + Wayland + GTK + .icons. Bibata ships
  # cursor files for all backends in one package, so enabling every
  # propagation path costs nothing.
  home.pointerCursor = {
    # Explicit since Home Manager deprecated inferring generation from the mere
    # presence of `home.pointerCursor.*`; unstable warns, stable already accepts it.
    enable = true;
    name = "Bibata-Modern-Classic";
    package = pkgs.bibata-cursors;
    size = 24;
    gtk.enable = true; # writes ~/.config/gtk-{3,4}.0/settings.ini cursor keys
    x11.enable = true; # writes ~/.Xresources + Xcursor.theme / .size
    dotIcons.enable = true; # writes ~/.icons/default/index.theme (XDG)
  };
}
