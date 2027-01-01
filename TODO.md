# Bravais Implementation TODO

This document tracks the implementation status of the Bravais NixOS distribution based on the [Product Requirements Document (PRD.md)](./PRD.md) v3.0.

---

## Phase 1: Foundation & Structure

- [✓] Establish git repository structure
- [✓] Create `flake.nix` entry point with all inputs
- [✓] Configure stable nixpkgs (`nixos-26.11`; was `nixos-26.05` until 2026-12-06)
- [✓] Configure unstable nixpkgs channel (`nixos-unstable`)
- [✓] Configure home-manager input (stable `release-26.11`, follows nixpkgs)
- [ ] Migrate stable to NixOS 26.11: pins flipped, gates green (2026-12-06); switch and live-check every session pending
- [✓] Configure home-manager-unstable input (follows nixpkgs-unstable)
- [✓] Configure nix-flatpak input
- [✓] Configure gitway input (`github:Spacecraft-Software/Gitway`, tracks `main`; threaded via `specialArgs` / `extraSpecialArgs`)
- [✓] Define `mkBravais` function with `host` and `channel` parameters (march pinned per-machine)
- [✓] Generate per-machine `nixosConfigurations` (`steelbore-thinkpad`, `steelbore-thinkpad-unstable`, `bravais` alias)
- [✓] Factor shared host config into `hosts/common.nix`; one `hosts/<machine>/` dir per machine
- [✓] Set up `steelborePalette` in specialArgs
- [✓] ~~Pass `stablePkgs` to modules via specialArgs~~ (removed — claude-code now uses channel-appropriate `pkgs`)
- [✓] Build folder hierarchy (`hosts/`, `modules/`, `lib/`, `users/`, `pkgs/`)

---

## Phase 2: Core Modules (`modules/core/`)

- [✓] **`default.nix`**: Core module entry point with imports
- [✓] **`boot.nix`**: systemd-boot configuration, EFI variables writable
- [✓] **`boot.nix`**: `configurationLimit = 3` so the 196 MiB ESP never fills (constraint #42)
- [✓] **`boot.nix`**: XanMod kernel (`linuxPackages_xanmod_latest`)
- [✓] **`boot.nix`**: bootloader + kernel choice only — module lists moved to their owners (initrd modules: generated `hardware.nix`; `kvm-intel`: `hardware/intel.nix`) in Phase B of the elegance plan
- [✓] **`nix.nix`**: Enable flakes and nix-command
- [✓] **`nix.nix`**: Configure garbage collection (weekly, 30d retention)
- [✓] **`nix.nix`**: Allow unfree packages
- [✓] **`nix.nix`**: Define overlays inline (sequoia-wot fix, claude-code pin to latest npm release)
- [✓] **`locale.nix`**: Set timezone to `Asia/Bahrain`
- [✓] **`locale.nix`**: Configure `en_US.UTF-8` locale (all `LC_*` variables)
- [✓] **`locale.nix`**: Console keymap (`us`)
- [✓] **`audio.nix`**: Disable PulseAudio
- [✓] **`audio.nix`**: Enable PipeWire with ALSA/Pulse compatibility
- [✓] **`audio.nix`**: Enable rtkit for realtime audio
- [✓] **`security.nix`**: Disable standard sudo
- [✓] **`security.nix`**: Enable sudo-rs (Rust), `execWheelOnly = true`
- [✓] **`security.nix`**: Enable polkit
- [✓] **`security.nix`**: Enable SSH agent, disable GNOME keyring SSH agent
- [✓] **`security.nix`**: Configure tmpfiles rules (`/tmp`, `/var/tmp`)
- [✓] **`keyring.nix`**: Pin `services.gnome.gnome-keyring.enable` (Niri/LeftWM pull in no DE that would)
- [✓] **`keyring.nix`**: Install `libsecret` (`secret-tool`) + `seahorse`
- [✓] **`keyring.nix`**: Expose `steelbore.keyring.chromiumFlag` (`--password-store=gnome-libsecret`)
- [✓] **`editors.nix`**: Wrap Cursor / Kiro / Antigravity Desktop + IDE with the Chromium keyring flag
- [✓] **`ai.nix`**: Pass the Chromium keyring flag to Claude / OpenCode / Goose / Codex / Grok Bot desktop (`extraFlags` override)
- [✓] **`flatpak.nix`**: Sandbox-scoped `XDG_CURRENT_DESKTOP=GNOME` override for Chromium-family Flatpaks (Opera, Discord, Wavebox, Slack, VS Code, GitHub Desktop)
- [✓] **`dns.nix`**: Enable `systemd-resolved` with DNS-over-TLS and DNSSEC enforced
- [✓] **`dns.nix`**: Cloudflare malware-block primary (`1.1.1.2` / `1.0.0.2` + v6, SNI `security.cloudflare-dns.com`)
- [✓] **`dns.nix`**: Plain Cloudflare fallback (`1.1.1.1` / `1.0.0.1` + v6, SNI `cloudflare-dns.com`)
- [✓] **`dns.nix`**: Global `~.` Domains entry to override DHCP-pushed link DNS
- [✓] **`dns.nix`**: Route NetworkManager DNS through `systemd-resolved`
- [✓] **`dns.nix`**: Stable/unstable schema portability via `options.services.resolved ? settings` check (silences four rename warnings × five unstable variants)

---

## Phase 3: Theme Engine (`modules/theme/`)

- [✓] **`default.nix`**: Define `SPACECRAFT_*` environment variables (6 colors)
- [✓] **`default.nix`**: Configure TTY console colors (16-color palette)
- [✓] **`fonts.nix`**: Install Hack Nerd Font (main / UI font — sans-serif)
- [✓] **`fonts.nix`**: Install DejaVuSansM Nerd Font (terminal / code font — monospace) and DejaVu Serif
- [✓] **`fonts.nix`**: Install CaskaydiaMono Nerd Font (icon fallback) + Symbols-only Nerd Font (Rio glyph fallback)
- [✓] **`fonts.nix`**: Configure fontconfig defaults (monospace → DejaVuSansM, sans-serif → Hack, serif → DejaVu Serif)
- [✓] **`fonts.nix`**: Install the Atkinson Hyperlegible family (original, Next, Mono)
- ~~Plasma X11 lone Super menu tap via Escape Pod's X11 backend, with F19 reserved for Kickoff and a private-Xvfb check for taps/chords/timeouts~~ (dropped: KWin handles the tap natively, and the F19 tap closed the menu again; constraint #55)
- [✓] Adopt Fairing's refreshed vector emblem and full wordmark from the Branding SVGs; retain compact layouts and palette-role colouring
- [✓] **`boot-splash.nix`**: Plymouth boot animation from `assets/boot/splash.mp4` and shutdown/reboot animation from `assets/boot/shutdown.mp4` (`pkgs/steelbore-plymouth`, ESP budget: constraint #43)
- [✓] **`boot-splash.nix`**: Fairing (`fairing` flake input) as the default provider, Plymouth selectable by `steelbore.boot.splash.provider`; systemd initrd on for Fairing
- [✓] Fairing draws in the active theme (`steelbore.fairing.palette` from `steelbore.theme.active`, when Fairing registers the slug)
- [✓] **`pkgs/steelbore-ksplash`**: the same animation as the KDE Plasma splash screen (selected in `users/mj/plasma.nix`)
- [✓] **`pkgs/steelbore-quantize`**: pure-Rust PNG quantizer (`imagequant` + `png`) replacing pngquant in the splash build
- [✓] **`users/mj/startup-sound.nix`**: once-per-boot startup sound at the first graphical login
- Note: to change fonts later, follow the "Changing fonts" section in `AGENTS.md` (procedure: the `changing-fonts` skill in `.claude/skills/`)

---

## Phase 4: Login Management (`modules/login/`)

- [✓] **`default.nix`**: greetd + tuigreet with Steelbore branding
- [✓] **`default.nix`**: Gantry replaces tuigreet (`gantry` flake input, tracks main)
- [✓] **`default.nix`**: Session memory and ISO 8601 time display
- [✓] **`default.nix`**: Shell sessions (Ion, Nushell, Brush, mjsh) via `mkShellSession`
- [✓] **`default.nix`**: Register session packages (niri, cosmic, ion, nushell, brush, mjsh)
- [✓] **`default.nix`**: PAM gnome-keyring integration

---

## Phase 5: Desktop Environments (`modules/desktops/`)

### GNOME (`gnome.nix`)

- [✓] Define `steelbore.desktops.gnome` option
- [✓] Enable GNOME on Wayland, disable GDM (use greetd)
- [✓] Install GNOME Tweaks, dconf-editor
- [✓] Install extension manager and browser connector
- [✓] Register GNOME Browser Connector hosts (`org.gnome.browser_connector` and `org.gnome.chrome_gnome_shell`) for native Chrome, Brave, Edge and BrowserOS (profile manifests) and the Opera Flatpak (relay + `org.gnome.BrowserConnector.FlatpakIntegrator` D-Bus host service + `talk` permission) (`users/mj/browser-integration.nix`)
- [✓] Install curated extensions (Caffeine, Just Perfection, etc.) — only ones declaring stable's GNOME 50; six GNOME-49-only ones, Forge included, dropped 2026-12-03; checked against GNOME 51 on 2026-12-06 — PaperWM and Resource Monitor are built from their GitHub releases (`pkgs/paperwm`, `pkgs/gnome-resource-monitor`) because their extensions.gnome.org builds stop at 50
- [✓] O-Tiling replaces Forge (`unstablePkgs.gnomeExtensions.o-tiling`) — since switched off for PaperWM
- [✓] PaperWM tiling (Niri's scrolling model): geometry, selection colour and keys matched to Niri and `docs/keybindings.md`; O-Tiling disabled on activation
- [✓] PaperWM on GNOME 51 (NixOS 26.11): built from its GitHub release (the `paperwm` flake input), with O-Tiling chosen only when the channel's GNOME is missing from that release's `shell-version` list
- [✓] Parity extensions enabled on activation: AppIndicator (tray), Clipboard Indicator (Super+Ctrl+V), Space Bar (workspace buttons)
- [✓] Install GSConnect, use `programs.kdeconnect` for the protocol's TCP/UDP ports and exclude Plasma's native daemon from GNOME autostart
- [ ] Enable GSConnect in Extension Manager and pair a phone in GNOME
- [✓] Configure XDG portals (gnome, gtk)
- [✓] Shared keys from `docs/keybindings.md` beside GNOME's own (terminal, close, fullscreen, workspaces 1–9, lock, Caffeine, window capture)
- [✓] Super alone opens the app grid (start-overlay-in-application-view, enabled by appending to `enabled-extensions`); `Super+D` opens search (`users/mj/gnome.nix`)
- [✓] Top-left hot corner and Super+W open the window overview, not the app grid (`pkgs/steelbore-gnome-overview`); Super+W also on Niri and Margo (groups to Super+Ctrl+W)
- [ ] Verify on GNOME: the corner and Super+W show the windows, Super and Activities still open the app grid
- [✓] Identity banner in the top bar: in-tree extension `pkgs/steelbore-gnome-banner` (logo + `STEELBORE OS :: BRAVAIS` right of Activities), enabled the same way
- [✓] Every bar's `STEELBORE OS` banner in Black Ops One (`lib/banner-font.nix`, `pkgs/black-ops-one`); Plasma's banner is a widget after the Kickoff emblem (`pkgs/steelbore-plasma-banner`)
- [✓] Exclude bloatware (Tour, Music, Epiphany, Geary, Totem)
- [✓] Gantry screensaver at 4 min idle — `steelbore-idle-saver` reads Mutter's `org.gnome.Mutter.IdleMonitor` (Mutter has no ext-idle-notify); GNOME still locks at 5 min

### COSMIC (`cosmic.nix`)

- [✓] Define `steelbore.desktops.cosmic` option
- [✓] Enable COSMIC DE, disable cosmic-greeter (use greetd)
- [✓] F9 (gear, `XF86Tools`) opens COSMIC Settings — Plasma and GNOME already bind it to their settings apps by default
- [✓] Caffeine on `Super+Shift+C` — `steelbore-caffeine` holds a ScreenSaver inhibit via `kde-inhibit`; independent of the applet below
- [✓] Caffeine applet (`cosmic-ext-applet-caffeine`, nixpkgs) — `steelbore-caffeine` cannot reach cosmic-idle, which honours only `org.freedesktop.ScreenSaver` inhibits; the applet takes exactly that. Added to the panel by hand (Settings → Desktop → Panel)
- [✓] Identity banner applet (`pkgs/steelbore-cosmic-banner`, Rust/libcosmic) — logo + `STEELBORE OS :: BRAVAIS`, put first in the top panel's left wing on activation
- [✓] Clipboard history applet beside the tray on the top panel (moved, or added, on activation), where GNOME's Clipboard Indicator and Plasma's Klipper sit
- [✓] Focus follows the pointer (`focus_follows_cursor`, written on activation), as on GNOME, Plasma, Margo and LeftWM
- [✓] Theme from the palette (`pkgs/steelbore-cosmic-theme`, Rust/libcosmic) — builds `CosmicTheme.Dark`/`.Light` from the Builder on every activation, so `theme set` recolours COSMIC
- [✓] Gantry screensaver at 4 min idle — `steelbore-idle-saver` through cosmic-comp's `ext-idle-notify-v1`

### KDE Plasma 6 (`plasma.nix`)

- [✓] Define `steelbore.desktops.plasma` option
- [✓] Enable Plasma 6 on Wayland, disable SDDM (use greetd)
- [✓] Enable X server for XWayland support
- [✓] Configure SSH askpass override (`ksshaskpass`)
- [✓] Shared keys from `docs/keybindings.md` beside Plasma's own (Meta+Return terminal, Meta+Q, Meta+F, Meta+L, desktops 1–9)
- [✓] Meta+Shift+E logout screen, Meta+Shift+U keyring, Meta+Shift+/ Shortcuts page; Krohnkite on Meta+V, Meta+Alt+H/J/K/L, Meta+Shift+arrows, Meta+Ctrl+Space; Meta+Shift+F maximize back from Krohnkite's Float All
- [✓] KRunner on `Meta+D` beside its stock keys (matches `Mod+D` under Niri, COSMIC and GNOME); KWin's Peek at Desktop gives up its default `Meta+D`
- [✓] Caffeine on `Meta+Shift+C` — default shortcut via a hidden `applications/` desktop file with `X-KDE-Shortcuts`; `steelbore-caffeine` holds the PowerManagement + ScreenSaver inhibits via `kde-inhibit` (no global action exists for the battery applet's manual-block checkbox)
- [✓] Install KDE packages (8: browser-integration, kdeconnect, systemmonitor, etc.)
- [✓] Register Plasma Browser Integration hosts for native Chrome, Brave, Edge and BrowserOS (profile manifests) and the Opera Flatpak (relay + `talk` permission) (`users/mj/browser-integration.nix`); Tor Browser deliberately excluded
- [✓] Move Chrome, Brave and Edge from Flathub to nixpkgs (`plasmaSupport`, keyring flag, `inBrowserSlice` memory cap); Opera stays on Flathub
- [ ] Verify the Plasma, GNOME and Bitwarden hosts connect in native Chrome, Brave and Edge after the profiles move
- [ ] Verify the extension connects in Brave, Edge, Opera and BrowserOS
- [✓] Enable KWallet and Krohnkite tiling
- [✓] Focus follows the pointer (`FocusFollowsMouse`, no auto-raise, no delay, in `kwinrc`), as on GNOME, COSMIC, Margo and LeftWM
- [✓] Enable GPG agent with pinentry-qt
- [✓] Exclude bloatware (oxygen, elisa, khelpcenter)
- [✓] Gantry screensaver at 4 min idle (Wayland) — `steelbore-idle-saver` through KWin's `ext-idle-notify-v1`; Plasma X11 has no idle source for it

### Mouse side-button nav (`mouse-workspace-nav.nix`)

- [✓] Define `steelbore.desktops.mouseWorkspaceNav` option
- [✓] Remap `BTN_SIDE`/`BTN_EXTRA` to Super+Ctrl+Right/Left via Escape Pod (Rust), replacing xremap
- [✓] Scope the unit to the GNOME/COSMIC/Plasma session targets, never `graphical-session`
- [✓] Add the combo to GNOME's dconf (Plasma + COSMIC already default to it)
- [✓] Bind it in LeftWM (`FocusPreviousTag`/`FocusNextTag`) + start/stop from the theme hooks
- [✓] Leave Niri on its native `MouseBack`/`MouseForward` binds
- [✓] Enable `hardware.uinput` + add `uinput` to the primary user's groups
- [✓] Use exact pointer names in `deviceNames` with `grab = "listed"`; leave keyboards and the TrackPoint ungrabbed (CONSTRAINTS.md #29)
- [✓] Prevent restart on emergency exit 6; keep LeftWM's daemon PID across theme reloads
- [✓] Activate the declarative Escape Pod unit and retire the local trial override after a successful system build (override moved aside 2026-11-12 to `~/.config/systemd/user/escapepod-migration.bak-2026-11-12/`)
- [✓] Plasma X11: retry the daemon when X skipped its virtual keyboard at login (`ExecStartPost` readiness check; constraint #56)
- [✓] Touchpad off / on key: `steelbore-touchpad-toggle` (kernel `inhibited` flag, udev rule for the `input` group), Super+Ctrl+T in GNOME, Plasma, COSMIC, Niri, LeftWM and Margo (constraint #63)
- [ ] Verify on hardware: Super+Ctrl+T switches the ThinkPad touchpad off and on in each of the six sessions and the TrackPoint keeps working
- [✓] Browser key: `steelbore-browser`, F12 (star key) opens the saved browser and Shift+F12 picks it live in rofi, in GNOME, Plasma, COSMIC, Niri, LeftWM and Margo
- [✓] One menu entry per application: `steelbore-menu` (`duplicate list` / `apply`, `entry keep` / `restore`), login service and launcher watch (constraint #68)
- [ ] Verify on hardware: `steelbore-menu duplicate apply` hides an entry in GNOME, Plasma, COSMIC, Niri, LeftWM and Margo
- [✓] Keyboard settings key: F11 (`XF86KbdLightOnOff`) opens the keyboard settings in GNOME, Plasma and COSMIC; unbound in the WMs
- [ ] Verify on hardware: F11, F12 and Shift+F12 in each of the six sessions
- [✓] Touchpad swipes through the same unit (`touchpadNames`), one configuration per session: all swipes on LeftWM, 3-finger left/right on COSMIC, none on GNOME or Plasma Wayland (constraint #57); LeftWM Mod+W opens skippy-xd paging
- [✓] Thumb buttons move one column (Super+Right/Left) on GNOME and Plasma and in Margo (`focusdir`), as on Niri; COSMIC and LeftWM keep workspaces; the flake check guards the split (2026-12-14)
- [ ] Verify on hardware: back/forward thumb buttons switch workspaces on GNOME, Plasma, COSMIC, Margo and LeftWM, and move one column on Niri (dwindle switch, 2026-12-18)

### Niri (`niri.nix`) -- The Spacecraft Software Standard

- [✓] Define `steelbore.desktops.niri` option
- [✓] Enable Niri compositor
- [✓] Install companion packages (xwayland-satellite, eww, anyrun, dunst, gtklock, swayidle, wl-clipboard, grim, slurp, swayosd, etc. — list in `modules/desktops/niri.nix`)
- [✓] Clipboard history: Ringboard on Niri, Margo and LeftWM (server as a user unit, watcher started by each session, Super+Ctrl+V opens the floating history; `modules/desktops/clipboard-history.nix`)
- [✓] Write Niri config with Steelbore palette (single source: `~/.config/niri/config.kdl` via `users/mj/home.nix`; niri prefers the user config over `/etc/niri`)
- [✓] eww bar (`users/mj/eww.nix`, shared with LeftWM) — replaced Ironbar; dunst replaced wired
- [✓] Configure keybindings (Vim-style + CUA arrows); `Mod+Return` → WezTerm (default terminal)
- [✓] Configure workspaces 1-5
- [✓] Global `window-rule { open-maximized false; open-maximized-to-edges false; }` — Chrome/Cursor/Electron clients persist their own "was maximized" state and re-request it every launch, overriding `default-column-width`. Since niri 25.11 that request maps to "maximized to edges", refused only by `open-maximized-to-edges false` (`open-maximized false` alone is a no-op for it). `open-fullscreen` left unset so media players can still launch fullscreen.
- [✓] `steelbore-niri-unmax` daemon (`pkgs/steelbore-niri-unmax/`, `modules/desktops/niri-unmax.nix`) — the `open-*` rules above are **map-time only**: Chrome maps at tile size, then requests maximize ~0.5–1 s later (measured 2026-07-25: 756x816 → 1536x832), which niri honours; `max-width` doesn't cap it either (tested live). The Rust daemon watches the niri event stream and toggles maximized-to-edges back off for windows inside a 3 s post-open grace window (settle 200 ms + re-confirm, since the action is a toggle). Manual maximizes are never touched (verified live). Geometric detection needs `gaps > 0`; fullscreen stays exempt.
- [✓] Configure startup applications (wallpaper daemon, eww bar, dunst, swayosd-server, swayidle, gitway-add, polkit agent, keyring check — `spawn-at-startup` in `users/mj/niri.nix`)
- [✓] Output scale pinned to 1.0 on `eDP-1` (auto chose 1.25) + live stepper `Mod+Shift+Minus/Equal` (`steelbore-output-scale`, Nushell, temporary until the next config reload)
- [✓] Idle management: swayidle (auto gtklock + screen-off via `niri msg action power-off-monitors`, lock before-sleep) + Caffeine toggle `Mod+Shift+C` (`steelbore-caffeine` SIGSTOP/SIGCONTs swayidle)
- [✓] Configure input (keyboard `us,ar` with `grp:ctrl_space_toggle`, touchpad)
- [✓] Map dedicated/multimedia keys (XF86): display + keyboard brightness, volume/mute/mic-mute, media (playerctl), Bluetooth + airplane-mode (rfkill wrappers w/ dunst feedback)
- [✓] swayosd OSD bars for brightness/volume (swayosd-server startup; Steelbore-themed `~/.config/swayosd/style.css`); brightnessctl udev rules for rootless backlight

### Margo (`margo.nix`)

- [✓] Package margo in-tree (`pkgs/margo/`): compositor, `mctl` and `start-margo` only, no mshell
- [✓] Define `steelbore.desktops.margo` option; register the session with greetd/tuigreet
- [✓] Write `~/.config/margo/config.conf` from the palette with mango's default animations (`users/mj/margo.nix`)
- [✓] Top-left hot corner opens the overview (`hot_corner_top_left = toggle_overview`)
- [ ] Verify on hardware: session start, animations, eww bar, lock, idle, hardware keys, screen sharing

### LeftWM (`leftwm.nix`)

- [✓] Define `steelbore.desktops.leftwm` option
- [✓] Enable X11 and LeftWM, configure XKB layout (`us,ar`)
- [✓] Install companion packages (rlaunch, rofi, dmenu, picom, eww, etc. — polybar removed in Phase E: configured but never launched; eww is the bar)
- [✓] Write `/etc/leftwm/config.ron` with keybindings; `Mod+Return` → WezTerm (default terminal)
- [✓] Write theme files (`theme.ron`, `up`, `down`, `picom.conf` — polybar.ini/template.liquid removed with polybar in Phase E)
- [✓] Write `/etc/xdg/dunst/dunstrc` with Steelbore theme (moved to `modules/desktops/shared.nix` in Phase B — shared with Niri)
- [✓] Idle and sleep lock: xss-lock + xsecurelock with Gantry's screensaver inside it (i3lock until 2026-12-08; gtklock is Wayland-only, CONSTRAINTS.md #45); `steelbore-x-idle` arms the X timers (lock 300 s, panel off 360 s); Caffeine `Mod+Shift+C` clears them
- [✓] Top-left hot corner: skippy-xd daemon + `xdotool behave_screen_edge` from the theme's `up`, stopped by `down`
- [✓] Optional ricom compositor (`compositor = "ricom"`, `pkgs/ricom/`, bumped by hand), selected in `hosts/common.nix`; picom stays the module default
- [✓] Verify ricom on hardware: wallpaper, video playback, suspend/resume (2026-12-29)
- [✓] Build ricom from our fork, `Spacecraft-Software/Ricom` (transparent windows, X server exit, second copy)
- [✓] Verify on hardware: the fork's build (a transparent full-screen window such as a screenshot selector; logout leaves no ricom) (2026-12-30)
- [✓] New `ricomctl` commands, with JSON in a pipe
- [✓] Verify on hardware: the new `ricomctl` in a LeftWM session (`ricomctl compositor get`, `ricomctl window list`) (2026-12-30)
- [ ] Verify on hardware: ricom with a second monitor
- [ ] Verify on hardware: idle lock at 300 s, Ctrl+Alt+L, lock before suspend, Caffeine on/off
- [ ] Verify on hardware: the top-left corner opens skippy-xd paging, other tags show thumbnails, clicking a tag switches to it

---

### Ratspace (`ratspace.nix`)

- [✓] Define `steelbore.desktops.ratspace` option; in-tree package (`pkgs/ratspace`)
- [✓] Greeter session, assertion, palette, font, shared keys, portals, xwayland-satellite
- [ ] Verify on hardware: log in, keys, X11 app, screen sharing, detach and log in again, us/ara switch
- [✓] Screen lock and idle lock (built into 0.6.0), media keys, screenshot keys
- [ ] Lock on lid close and on other suspends (not in upstream)

---

## Phase 6: Package Modules (`modules/packages/`)

### Infrastructure

- [✓] **`default.nix`**: Package module entry with imports (all 14 submodules)

### browsers.nix

- [✓] Define `steelbore.packages.browsers` option
- [✓] Enable Firefox via `programs.firefox`
- [✓] Install browsers (Chrome, Brave, Edge, Librewolf)
- [✓] Package BrowserOS AppImage as Nix derivation (`appimageTools.wrapType2`, pinned fetchurl)
- [✓] Install Tor Browser from `unstablePkgs` (prebuilt bundle; security-relevant point releases)

### orca.nix

- [✓] Define `steelbore.packages.orca` option (AT-SPI stack for Orca computer-use)
- [✓] Install pygobject3, pyatspi, at-spi2-core, gobject-introspection
- [✓] Ship `orca-python` wrapper — bare `python3Packages.*` entries are not importable

### games.nix

- [✓] Define `steelbore.packages.games` option
- [✓] Install Doom engine (gzdoom + freedoom free IWADs)
- [✓] Install Quake 1 ports (ironwail, vkquake)
- [✓] Install Build-engine ports (raze, eduke32)
- [✓] Install ECWolf for Wolfenstein 3D / Spear of Destiny (data in `~/Games/wolf3d`)
- [✓] Install dosbox-staging
- [✓] Ship `play-`-prefixed wrappers pointed at `~/Games` — the prefix is required, not cosmetic: freedoom's own `bin/freedoom1` searches `PATH` for a port named `doom`, and `config.system.path` sets `ignoreCollisions = true` so a clash would silently pick a winner instead of failing the build
- [✓] Per-engine data mechanisms: `$DOOMWADDIR` (gzdoom), repeatable `-basedir` (ironwail/vkquake), `EDUKE32_DATA_DIR` (eduke32), working directory (raze — it has no env var, and `-j` is Build-launcher mod loading, not a GRP search path)
- [✓] `dosGames` submodule + `play-<slug>` / desktop-entry generator; `dataDir` option single-sources every path
- [✓] `systemd.user.tmpfiles.rules` with `%h` for the `~/Games` layout — no literal user name, no `primaryUser` threading, and applied at switch time via `system.userActivationScripts.tmpfiles`
- [✓] Symlink freedoom's three WADs into `~/Games/doom` and alias `~/.local/share/games/doom` — without this a fresh install dies on "Cannot find a game IWAD" despite the WADs being installed, because gzdoom's progdir is its own store path, not freedoom's
- [✓] Package SkyRoads (`pkgs/skyroads/`) — freeware per the publisher's own readme; all 29 files installed unmodified, seeded into `~/Games/dos/skyroads` on first run so the game can write high scores
- [✓] Supply game data for the DOS entries — Prince of Persia 1/2, Duke Nukem 1/2 from local archives; Hocus Pocus and Rescue Rover 1/2 symlinked from the Steam library. `exe` corrected per release: Duke Nukem II is `NUKEM2.EXE` not `DN2.EXE`, and Duke Nukem 1 ships lower-case `dn1.exe`
- [✓] WarCraft II via wargus — `pkgs.wargus` is broken *and* tier-3-violating (it fetches a commercial rip from archive.org, now 403); overridden to drop the fetch and build the engine only. Data is imported at run time to `$HOME/.stratagus/data.Wargus`
- [✓] Gate `play-warcraft2` on the extracted-data marker — bare `wargus` with no data prints nothing and **blocks** on its GUI wizard, because the `--help` branch in `stratagus-game-launcher.h` falls through to launching instead of returning; the wrapper exits 1 with the import command instead. wargus's own desktop entry is repointed at the wrapper so a menu launch cannot hang either
- [✓] `wine.enable` sub-toggle (wineWow64Packages.staging + winetricks + lutris) for the Blizzard titles with no source port — off by default at 665 MiB down / 2.8 GiB unpacked
- [ ] Commander Keen 1 still has no data (`~/Games/dos/keen1`)
- [ ] WarCraft II data not yet imported — run `play-warcraft2 --extract` against a DOS/BNE/GOG copy
- [ ] Optional: `noDisplay` overrides for the engines' own broken `.desktop` entries (their `Exec=` carries no data path); must be HM-level, since a systemPackages entry cannot win against `ignoreCollisions`

### codex-desktop

- [✓] Package OpenAI Codex Desktop from the official amd64 `.deb`
- [✓] Strip upstream's http/https + office `MimeType` claims (constraint #22)
- [✓] Remove musl prebuilds; ignore optional Qt shim deps
- [✓] Add `up-codex` to `update-vendored.nu` — ETag-based, no release API exists

### terminals.nix

- [✓] Define `steelbore.packages.terminals` option
- [✓] Install Rust terminals (Alacritty, WezTerm, Rio, Warp)
- [✓] Warp: drop nixpkgs `warp-terminal` in favour of the self-updating AppImage in `~/Applications/` (one menu entry)
- [✓] Install Ghostty (Zig)
- [✓] Install GTK/VTE terminals (Ptyxis, GNOME Console)
- [✓] Install AI-native terminals (WaveTerm) — now an AppImage in `~/Applications/`; nixpkgs removed it (EOL Electron)
- [✓] Install KDE terminals (Konsole, Yakuake)
- [✓] Install other terminals (Foot, XTerm, XFCE4 Terminal, Termius, COSMIC Term)
- [✓] Drop-down WezTerm on Super+` in GNOME, Plasma, Niri, LeftWM and Margo (`lib/dropdown-terminal.nix`, `modules/desktops/dropdown-terminal.nix`)
- [✓] One bar layout in every session: emblem, banner and workspaces left, ISO clock centred, cpu/ram → tray → layout → indicators → battery right (`docs/keybindings.md`, Bars)
- [✓] Super+` drop-down toggle on COSMIC: `steelbore-cosmic-dropdown` minimizes, pins and focuses it over `zcosmic_toplevel_manager_v1` (`pkgs/steelbore-cosmic-unmax`); COSMIC still chooses where it shows
- [✓] Theme every installed terminal from `lib/terminal-theme.nix` (system-level `/etc/` configs where the format allows; Rio at user level, GNOME Console/Ptyxis via dconf)

### editors.nix

- [✓] Define `steelbore.packages.editors` option
- [✓] Install linting (markdownlint-cli2)
- [✓] Install Rust TUI editors (Helix, Amp, msedit)
- [✓] Install standard TUI editors (Neovim, Vim, mg, mc)
- [✓] Install Rust GUI editors (zed-editor-fhs, Lapce, Neovide, cosmic-edit)
- [✓] Install standard GUI editors (Emacs-pgtk, VSCode-FHS, gedit)
- [✓] Install VSCodium (`unstablePkgs.vscodium-fhs`, keyring-wrapped) alongside the `com.vscodium.codium` Flatpak — a user-requested exception to the "never both" delivery policy; theme extension linked into both extensions roots

### development.nix

- [✓] Define `steelbore.packages.development` option
- [✓] Install Git and Rust VCS tools (gitui, delta, jujutsu)
- [✓] Install gh and github-desktop
- [✓] Install Forgejo stack (forgejo, forgejo-cli, forgejo-runner)
- [✓] Install Rust toolchain (rustup, cargo, cargo-update)
- [✓] Install build tools (just, sad, pueue, tokei)
- [✓] Install environment tools (lorri, dotter)
- [✓] Install Cloud CLIs (google-cloud-sdk, azure-cli, awscli2)
- [✓] Install languages (JDK, PHP, Guile + guile-json)
- [✓] Install Ada toolchain (gnat16 — GNAT/GCC 16 Ada compiler)
- [✓] Install C/C++ toolchain & libraries (gcc, webkitgtk_4_1 + webkitgtk_6_0, both ABIs in parallel)
- [✓] Install Nix ecosystem (nixfmt, cachix, nix, guix)
- [✓] Configure system Git defaults (`init.defaultBranch`, `core.editor`)

### security.nix

- [✓] Define `steelbore.packages.security` option
- [✓] Install Rust encryption (age, rage)
- [✓] Install sops for secrets
- [✓] Install Sequoia PGP stack (sq, chameleon, wot, sqv, sqop)
- [✓] Install password managers (rbw, bitwarden-cli/desktop, authenticator)
- [✓] Install SSH tools (openssh_hpn — general-purpose fallback)
  - [✓] Add gitway as primary git-SSH stack (flake input — `gitway-agent` owns `$SSH_AUTH_SOCK`, `gitway-keygen` signs commits, `gitway-add` in shell init)
- [✓] Install pika-backup (Rust, Borg frontend)
- [✓] Install sydbox (process sandboxing)
- [✓] Install sbctl (Secure Boot)
- [ ] Enroll Secure Boot keys with `sbctl` (create + enroll, sign the systemd-boot/kernel images) — installed but never enrolled

### networking.nix

- [✓] Define `steelbore.packages.networking` option
- [✓] Install network management (impala, iwd)
- [✓] Install HTTP clients (xh, monolith, curlFull, wget2)
- [✓] Install Rust diagnostics (gping, trippy, lychee, rustscan, sniffglue, bandwhich, rustnet)
- [✓] rustnet's capabilities through a wheel-only `security.wrappers` entry; the eww bars' network rate opens it
- [✓] Install GUI tools (sniffnet, mullvad-vpn, rqbit)
- [✓] rqbit desktop app, built from source from the `rqbit` flake input (`pkgs/rqbit-desktop`)
- [✓] Install download managers (aria2, uget)
- [✓] Install clipboard tools (wl-clipboard, wl-clipboard-rs, clipse)
- [✓] Install DNS & services (dnsmasq, atftp, adguardhome)
- [✓] Install AdGuard CLI (the ad blocker as a local filtering proxy — a third AdGuard product) and AdGuard UI, its GTK 4 front end. Neither is in nixpkgs; both come from flake inputs, so no hash is kept in Nix. AdGuard CLI is closed source and its input is the static release tarball (`pkgs/adguard-cli/`, version read from the input URL in `flake.lock`); AdGuard UI is built from source from a release tag (`pkgs/adguard-ui/`), its wrapper pointing `ADGUARD_CLI` at the packaged CLI.
- [✓] Install AdGuard VPN CLI — a different product from `adguardhome` (DNS blocker) and absent from nixpkgs on both channels, so the official release tarball is vendored (`pkgs/adguardvpn-cli/`). Upstream ships a **fully static** ELF, so unlike the other vendored binaries it needs no `autoPatchelfHook` and no `buildInputs` — just `install -Dm755` plus the bash completion. Unfree (AdGuard EULA). TUN mode wants `/dev/net/tun` + `/etc/resolv.conf`, which collides with the systemd-resolved DoT/DNSSEC setup in `modules/core/dns.nix`; SOCKS mode is unprivileged and leaves resolved alone. Bump via `nu pkgs/update-vendored.nu adguardvpn-cli` (upstream tags are `vX.Y.Z-release`, so the updater strips the suffix).

### multimedia.nix

- [✓] Define `steelbore.packages.multimedia` option
- [✓] Install video players (mpv, vlc, cosmic-player)
- [✓] Install Rust audio (amberol, termusic, ncspot, psst, shortwave)
- [✓] Install sonora (upstream flake), rmpc with rmpd, and ytermusic
- [✓] Install Rendezvous (its pinned release tag, one mpv window for every file)
- [✓] Replace mpv's Python `umpv` with the Rendezvous shim
- [✓] Install youtui (`pkgs/youtui/`, bumped by hand)
- [ ] After the rebuild: play a local file in rmpc, sign in to ytermusic and sonora
- [✓] Install Rust image viewers (loupe, viu, emulsion)
- [✓] Install LightningView, Lap and PIC (`pkgs/{lightningview,lap,pic}/`)
- [ ] After the rebuild: open LightningView, Lap and PIC
- [✓] Install mousai (audio recognition)
- [✓] Install audio mixers / output switchers (wiremix TUI, pavucontrol GUI) — PipeWire sink/stream routing for Niri
- [✓] Build wiremix from our fork, `Spacecraft-Software/wiremix` (`pkgs/wiremix/`, bumped by hand)
- [ ] Verify on hardware: wiremix after a rebuild (Super+Ctrl+A, `audio-mixer` in a shell, change the volume)
- [✓] Install processing tools (rav1e, gifski, oxipng, video-trimmer, ffmpeg, imagemagick, exiftool)
- [✓] Install yt-dlp

### productivity.nix

- [✓] Define `steelbore.packages.productivity` option
- [✓] Install Rust knowledge tools (AppFlowy, Affine)
- [✓] Install CLI note-taking (nb)
- [✓] Install office suites (LibreOffice, OnlyOffice)
- [✓] Install utilities (qalculate-gtk)
- [✓] Install communication (Fractal, NewsFlash, Tutanota, Onedriver)

### system.nix

- [✓] Define `steelbore.packages.system` option
- [✓] Install modern Unix (fd, ripgrep, bat, eza, sd, zoxide, procs, dust, dua)
- [✓] Install uutils (coreutils, diffutils, findutils)
- [✓] Install file managers (yazi, broot, superfile, spacedrive, fclones, kondo, pipe-rename, ouch)
- [✓] Install disk tools (gptman, parted, tparted, gparted)
- [✓] Filesystem checkers for removable media via `boot.supportedFilesystems`: exFAT (`fsck.exfat`) and NTFS (`ntfsfix` from ntfs3g on stable, `fsck.ntfs` from ntfsprogs-plus on unstable)
- [✓] Install monitoring (bottom, kmon, macchina, bandwhich, mission-center, htop, btop, gotop, fastfetch, i7z, hw-probe)
- [✓] Install text processing (jaq, teip, htmlq, skim, tealdeer, mdcat, difftastic, texinfo, pandoc, reuse, hunspell)
- [✓] Install Rust shells (nushell, brush, ion, starship, atuin, carapace, pipr, moor, powershell)
- [✓] Install multiplexers (zellij, screen)
- [✓] Install t-rec (terminal recorder)
- [✓] Install containers (steam-run, distrobox, boxbuddy, host-spawn, podman, runc, youki, oxker, qemu, flatpak, bubblewrap)
- [✓] Install system management (topgrade, paru, doas, os-prober, kbd, numlockx, input-leap); Escape Pod comes from the mouse-navigation module
- [✓] Install archiving (p7zip, zip, unzip)
- [✓] Install ZFS tools
- [✓] Install benchmarking (phoronix-test-suite, perf)
- [✓] Enable Flatpak and AppImage (binfmt) services
- [✓] Enable Podman with `dockerCompat`, runc + youki runtimes
- [✓] Enable Chrome Remote Desktop (`modules/services/chrome-remote-desktop.nix`, `steelbore.services.chromeRemoteDesktop`) — repackage official `.deb` (`pkgs/chrome-remote-desktop/`, autoPatchelfHook + path patches); headless X11 host via a LeftWM `~/.chrome-remote-desktop-session`; one-time Google web-auth + PIN is manual
- [✓] Enable Ollama (`modules/services/ollama.nix`, `steelbore.services.ollama`) — repackage the official prebuilt (`pkgs/ollama/`, version pinned there; zstd+tar+autoPatchelfHook, CUDA/Vulkan runners stripped → CPU-only ~66 MB) via `services.ollama`; nixpkgs' 0.24.0 is too old for current models

### ai.nix

- [✓] Define `steelbore.packages.ai` option
- [✓] Install Rust AI tools (aichat, gemini-cli)
- [✓] Install opencode (Go)
- [✓] Install AI tools (codex, copilot-cli, gpt-cli, mcp-nixos)
- [✓] Install task-master (npx wrapper; nixpkgs `task-master-ai` unfixable — see CONSTRAINTS.md #3)
- [✓] Install claude-code from channel-appropriate `pkgs` (stable on stable, unstable on unstable)
- [✓] Install Claude Desktop (official Linux beta) — repackage the official `.deb` (`pkgs/claude-desktop/`, dpkg -x + `autoPatchelfHook` + Wayland/MCP wrapper); no nixpkgs package
- [✓] Install OpenCode Desktop (official OpenCode app) — repackage the official `.deb` (`pkgs/opencode-desktop/`, dpkg -x + `autoPatchelfHook` + wayland wrapper; deletes unused musl binaries; `LD_LIBRARY_PATH` carries libglvnd/libgbm/vulkan-loader for ANGLE's native-EGL `dlopen`)
- [✓] Install Goose Desktop (official Block AI agent app) — no Flathub listing (upstream repo has since moved to `aaif-goose/goose`; the `block/goose` release URLs still redirect), so repackage the official `.deb` (`pkgs/goose-desktop/`, dpkg -x + `autoPatchelfHook` + wayland wrapper; fixes `Exec=`/`Icon=` paths in the `.desktop` file)
- [✓] Goose Desktop `LD_LIBRARY_PATH` prefix (libglvnd/libgbm/vulkan-loader) — bundled ANGLE `libEGL.so` dlopens `libEGL.so.1`, and `DT_RUNPATH` isn't transitive, so `runtimeDependencies` alone left the GPU process dying with "Could not dlopen native EGL". Same fix opencode-desktop already carried
- [✓] Goose Desktop stays on the `.deb`, not upstream's Flatpak (tested 2026-12-09): Flatpak resets `XDG_CONFIG_HOME`/`XDG_DATA_HOME` after `--env` overrides, so the app could not share the goose CLI's config and sessions, and the sandbox PATH (`/app/bin:/usr/bin`) hides nix, cargo and node from its agent
- [✓] Cursor → Grok Build (2026-12-09): the editor's rename broke nixpkgs' `code-cursor` recipe (binary is now `grokbuild`), so `pkgs/grok-build/` repackages the official `.deb` in a `buildFHSEnv`, keeps `cursor` as a second command, and `update-vendored.nu grok-build` bumps it from Cursor's download API
- [✓] Install Obscura (headless browser for AI agents) — built from source in `pkgs/obscura/` with the `render` + `stealth` features. Not from nixpkgs: its 0.1.10 predates the `obscura-render` crate outright, so `render` cannot be switched on there. Needs its own `librusty_v8.nix` (v8 137.3.0; `deno.librusty_v8` is 147.4.0), `-p obscura-cli --bins` (virtual workspace rejects `--features` at the root), and `git` at build time for btls-sys's BoringSSL patching. System-wide so `mcp.toml` can resolve it by bare name. See CONSTRAINTS.md #24

- [✓] Claude Code delegates to OpenCode Go — `lib/opencode-go.nix` registry, one `~/.claude/agents/oc-*.md` subagent per model plus the read-only GLM-5.3 reviewers (`oc-glm-review`, security-only `oc-glm-security`) (`users/mj/ai-delegation.nix`); `docs/ai-delegation.md`
- [✓] Install the CodeRabbit CLI — pinned release archive in `pkgs/coderabbit-cli/`, `coderabbit-cli` target in `update-vendored.nu`; `.coderabbit.yaml` for the GitHub app
- [✓] Install herdr (nixpkgs) and freemux (`pkgs/freemux/`)
- [✓] Install herdr-app and herdr-core (`pkgs/herdr-app/`, `pkgs/herdr-core/`)
- [ ] Confirm on the ThinkPad: the CodeRabbit archive hash, `coderabbit --version`, and one `oc-*` subagent run end to end

### flatpak.nix

- [✓] Define `steelbore.packages.flatpak` option
- [✓] Configure Flathub remote
- [✓] Declare Flatpak packages (44+ apps across browsers, communication, networking, security, development, gaming, retro, productivity, terminals, incl. de.haeckerfelix.Fragments torrent client and org.gnome.baobab disk usage analyzer)
- [✓] Drop the app.devsuite.Ptyxis Flatpak; the nixpkgs host install stays (the two showed twice in every menu)
- [ ] On the machine: `flatpak uninstall app.devsuite.Ptyxis` (`uninstallUnmanaged` is off)
- [✓] Fix VSCode flatpak launch — declarative user override (`xdg.dataFile`) prepends `/app/bin:/usr/bin` to PATH so the `code` entrypoint resolves (was `bwrap: execvp code: No such file or directory`)
- [✓] Add com.vscodium.codium (Development) — shares the VS Code override text (`ideFlatpakOverride` in `users/mj/apps.nix`) and the `XDG_CURRENT_DESKTOP=GNOME` keyring override; also installed from nixpkgs (editors.nix)
- [✓] Add io.github.jotd666.gods-deluxe (Gaming) — un-parked from the Retro / Classic block and moved to the active Gaming section, since it is in neither channel and so is a delivery-policy fallback rather than a nixpkgs duplicate
- [✓] Add io.github.nwxnw.cosmic-ext-connected (Connected) and io.github.hepp3n.kdeconnect (KDE Connect for COSMIC), both from the `cosmic` remote — Connected has no network permission and front-ends a host daemon; the KDE Connect entry carries `shared=network` and so overlaps nixpkgs `kdePackages.kdeconnect-kde` (modules/desktops/plasma.nix)
- [✓] Add grok-bot (Grok Bot desktop agent) — `pkgs/grok-bot/`, installed via `modules/packages/ai.nix`; not in nixpkgs so repackaged from the official `.deb`. Its two self-registered URL schemes (`grokbot`, `sand`) are declared in `users/mj/default-apps.nix` per constraint #30
- [✓] Add the Artcraft suite (13 storytold apps, `ai.storyteller.*`) as Flatpak bundles — not on Flathub and no signed remote, so each GitHub-release `.flatpak` is fetched at a pin in `pkgs/artcraft/sources.nix` and installed with nix-flatpak's `bundle`; bumped by `nu pkgs/update-vendored.nu artcraft`. The Artcraft Launcher is left out (it installs apps itself)
- [✓] Add Inkscape (`org.inkscape.Inkscape`) from Flathub
- [✓] Port the vendored bumper from Nushell to Rust (`pkgs/update-vendored`, 2026-12-11): same thirteen updaters, `--json` and `schema`, run from the checkout with `nix run .#update-vendored`; Preflight drives it with the `gh` token
- [✓] Port the Copilot skills sync from Nushell to Rust (`pkgs/sync-skills`, 2026-12-22): run with `nix run .#sync-skills`, by `preflight` and by the Skills Drift workflow
- [ ] Wire grok-bot into `pkgs/update-vendored` once upstream publishes a discoverable release feed — today the URL carries an opaque build hash and must be refreshed by hand
- [✓] Open KDE Connect ports 1714-1764/tcp+udp through the GNOME module's `programs.kdeconnect` configuration
- [ ] Decide which KDE Connect daemon to keep — the nixpkgs one or the COSMIC Flatpak. Two daemons cannot both hold 1714-1764, and a sandboxed one writes its cache under `~/.var/app/` where Connected cannot read it

### homebrew.nix

- [✓] Define `steelbore.packages.homebrew` option
- [✓] Run Homebrew inside a `brew` distrobox container (ubuntu-toolbox image) — full FHS, no sandbox sharp edges
- [✓] `brew-box-init` command: create container, apt-install brew Linux deps, run Homebrew installer (one-time)
- [✓] `brew` command: proxy `brew <args>` into the box, auto-source `brew shellenv`
- [✓] `brew-box` command: interactive shell inside the container
- [✓] Depends on rootless podman from the `system` bundle (documented in module + PRD §11.11)

---

## Phase 7: Hardware Modules (`modules/hardware/`)

- [✓] **`default.nix`**: Hardware module entry point (imports audio-led, bluetooth, fingerprint, intel)
- [✓] **`audio-led.nix`**: Define option; mute/mic-mute keyboard LED sync — ship `steelbore-audio-led` (Rust + libpulse-binding, `pkgs/steelbore-audio-led/`) as a systemd user service, plus a udev rule clearing the `platform::{mute,micmute}` LED triggers so the daemon owns them (CapsLock + FnLock already work)
- [✓] **Bar hardware indicators**: audio level/mute, mic level/mute, backlight level, and Caps/Num Lock in both Eww bars, fed by `pkgs/steelbore-beacon` (Rust; PulseAudio + `EV_LED` + backlight `POLLPRI`, event-driven, no polling). FnLock omitted — the T490s EC exposes no `fn_lock` sysfs attribute and emits no `KEY_FN_ESC`, so it can only be guessed at (PRD 6.5)
- [✓] **`bluetooth.nix`**: Define option, enable BlueZ (`hardware.bluetooth`, powerOnBoot, Experimental), install bluetui + overskride
- [✓] Build bluetui from our fork, `Spacecraft-Software/bluetui` 0.9.1 (`pkgs/bluetui/`, bumped by hand)
- [ ] Verify on hardware: bluetui 0.9.1 after a rebuild (Super+Ctrl+B, `bluetooth` in a shell, connect a device)
- [✓] **`fingerprint.nix`**: Define option, enable fprintd
- [✓] **`intel.nix`**: Define option with `marchLevel` suboption (enum: v1/v2/v3/v4, default: v2 — safe portable level; hosts pin their true level)
- [✓] **`intel.nix`**: Enable `kvm-intel` module, Intel microcode updates
- [✓] **`intel.nix`**: Set per-level optimization flags (CFLAGS, CXXFLAGS, RUSTFLAGS, GOAMD64, LDFLAGS, LTOFLAGS)
- [✓] **`intel.nix`**: v1/v3/v4 CachyOS-sourced flags, v2 ALHP-sourced flags
- [✓] **Tier 2 (S8) split**: `marchLevel` + all compiler/linker flags moved to
  `modules/platform/x86-64.nix` under `steelbore.platform.x86_64`; `intel.nix` is now
  vendor-only (`kvm-intel`, microcode). New sibling modules `modules/services/` (podman,
  S13) and `modules/compat/` (appimage, S13); palette single-sourced in `lib/palette.nix`
  (S9); desktop guard assertions in `modules/desktops/assertions.nix` (S11).
- [✓] **Phase F (robustness)**: session-prerequisite assertions (niri/cosmic → greetd;
  gnome → greetd|gdm; plasma → greetd|sddm; audioLed → PipeWire), Plasma portal
  routing, `pkgs/update-vendored.nu` (vendored-binary bump automation, run monthly —
  `rebuild` nags after 30 days), and `rebuild` now updates `nixpkgs-unstable` +
  `home-manager-unstable` so `unstablePkgs` never lags stable.
- [✓] `update-vendored.nu` covers all seven vendored binaries — `goose-desktop`,
  `opencode-desktop` and `github-copilot-app` were shipped unregistered, so `--check`
  silently never reported their releases (copilot had drifted 1.0.9 → 1.0.25). The four
  GitHub-release packages now share one `up-github` helper taking a repo + asset-URL
  closure; `claude-desktop`/`chrome-remote-desktop` (apt indexes) and `browseros`
  (different version attr, not a flake package) keep their bespoke functions.

---

## Phase 8: Host & User Configuration

### Host (`hosts/common.nix` + `hosts/thinkpad/`)

- [✓] **`thinkpad/default.nix`**: Set hostname to `steelbore-thinkpad`; pin `steelbore.platform.x86_64.marchLevel = "v3"`; enable `hardware.audioLed` + `hardware.bluetooth`
- [✓] **`default.nix`**: Enable NetworkManager
- [✓] **`default.nix`**: Configure X11 keyboard layout (`us,ara`, `grp:ctrl_space_toggle`)
- [✓] **`default.nix`**: Console keymap `us`
- [✓] **`common.nix`**: Mouse on the TTYs via `steelbore-reticle` (Rust, in-tree; replaced gpm): select, paste, extend, xterm mouse reporting; reads evdev directly, Escape Pod's virtual pointer included
- [✓] **`default.nix`**: Enable printing
- [✓] **`default.nix`**: Create user `mj` with groups (networkmanager, wheel, input, video, audio)
- [✓] **`default.nix`**: Set user shell to Nushell (Rust), root shell to Brush (Rust)
- [✓] **`users/mj/default.nix`**: User login shell → `mjsh` (Operator), registered in `environment.shells`
- [✓] **`default.nix`**: Register Nushell, Brush, Ion as valid login shells; bash excluded from `environment.shells` (`programs.bash.enable` kept — NixOS PAM/activation scripts require it; overlay replacement impossible due to nixpkgs bootstrapping cycle)
- [✓] **`default.nix`**: Enable all spacecraft desktop modules (gnome, cosmic, plasma, niri, leftwm)
- [✓] **`default.nix`**: Enable all spacecraft hardware modules (audio-led, bluetooth, fingerprint, intel)
- [✓] **`default.nix`**: Enable all spacecraft package modules (13 modules including flatpak, homebrew)
- [✓] **`default.nix`**: Set `stateVersion = "26.05"`
- [✓] **`hardware.nix`**: Import from `modulesPath`, configure root (ext4) and boot (vfat) filesystems

### User (`users/mj/`)

- [✓] **`default.nix`**: Define user account
- [✓] **`home.nix`**: Set username, home directory, stateVersion 26.05
- [✓] **`home.nix`**: Create `~/steelbore` symlink to `/spacecraft-software`
- [✓] **`home.nix`**: Configure keyboard layout (`us,ara`, `grp:ctrl_space_toggle`)
- [✓] **`home.nix`**: Set session variables (`EDITOR`, `VISUAL` to msedit, `SPACECRAFT_THEME`)
- [✓] **`home.nix`**: Configure Git with SSH signing (Sequoia), LFS enabled
- [✓] **`home.nix`**: Configure Starship prompt (Tokyo Night preset)
- [✓] **`home.nix`**: Configure Nushell with aliases (telemetry, steelbore banner)
- [✓] **`home.nix`**: Configure Ion shell init (`~/.config/ion/initrc`) with aliases
- [✓] **`home.nix`**: Configure Alacritty with Steelbore colors (via `programs.alacritty`)
- [✓] **`home.nix`**: Write user-level XDG configs (niri, eww, wezterm, rio, ghostty, foot, xfce4-terminal, konsole, yakuake, xresources)
- [✓] **`home.nix`**: Configure dconf settings (Ptyxis profile, GNOME Console)
- [✓] **`home.nix`**: Configure containers (`~/.config/containers/containers.conf`, runc default)

### Default applications (`default-apps.nix` + `lib/default-apps.nix` + `apps/`)

- [✓] **`lib/default-apps.nix`**: Five handler roles (`editor`, `browser`, `fileManager`, `imageViewer`, `termEditor`), each owning its MIME list; builtins-only so the registry never evaluates a system config
- [✓] **`lib/default-apps.nix`**: Bind `application/x-zerosize` — an empty file's type, not a subclass of `text/plain`, which is why "New file" → double-click opened gedit
- [✓] **`lib/default-apps.nix`**: 21-entry app catalog; eval-time errors for unknown slug, role mismatch, missing selection, malformed drop-in, and a MIME type claimed by two roles
- [✓] **`default-apps.nix`**: Active handler per role, one word each (repo root, beside `theme.nix`)
- [✓] **`apps/`**: Drop-in directory (filename = slug, shadows a built-in) + `apps/README.md` documenting every field
- [✓] **`flake.nix`**: `steelboreApps` threaded via `specialArgs` + `extraSpecialArgs`; `app-registry` JSON output (pkgs-free)
- [✓] **`users/mj/default-apps.nix`**: The only `xdg.mimeApps` block — absorbed the two that were split across `desktop-theme.nix` and `apps.nix`; carries `associations.added` and the `org.freedesktop.FileManager1` D-Bus shadow
- [✓] **`shell.nix` / `development.nix`**: `$EDITOR`, `$VISUAL`, `$BROWSER`, both `edit` aliases and `git core.editor` read the registry — six hardcoded sites collapsed to one
- [✓] **`shell.nix`**: `app list` / `show` / `candidates` / `set` Nushell command, mirroring `theme`
- [✓] **`shell.nix`**: `app now <role> <slug>` / `app now off [role]` — a live switch, like `theme now`: writes `~/.config/<desktop>-mimeapps.list` for every session desktop (the XDG spec reads it before the read-only `mimeapps.list`); the next activation deletes every file carrying its marker line
- [✓] **`lib/default-apps.nix`**: Roles `pdfViewer`, `mailClient`, `archiveManager`, `videoPlayer`, `audioPlayer`, so none of these types is left to a by-name pick (constraint #69)
- [✓] **`pkgs/steelbore-defaults`**: Rust tool to audit and set the default per type or role, live and lasting; `app now` uses it with `--temporary`
- [ ] Verify on hardware: a PDF opens in COSMIC Reader from COSMIC Files, `steelbore-defaults set .pdf okular` takes effect in all six sessions, and the choice survives a rebuild

---

## Phase 9: Overlays (inline in `modules/core/nix.nix`)

- [✓] **sequoia-wot**: Disable failing tests (`doCheck = false`)
- [✓] **claude-code overlay**: RETIRED — the npm-pinning overlay was dropped; claude-code is installed out-of-band via the official installer (`CONSTRAINTS.md` #4), `unstablePkgs.claude-code` is the re-enable path
- [✓] **overlay location**: Defined inline in `modules/core/nix.nix` (sole location; the dead `overlays/` reference copy and the `modules/core/brush-wrapper.nix` tombstone were deleted in Phase A of the engineering-elegance plan)
- [✓] **bash→brush overlay**: Investigated and found infeasible — nixpkgs bootstrapping cycle prevents overriding `pkgs.bash` via any overlay

---

## Phase 10: Testing & Verification

- [✓] Run `nix flake check` without errors
- [✓] Run `nix flake show` and verify per-machine configurations listed (`steelbore-thinkpad`, `-unstable`, `bravais` alias)
- [✓] Run `nixos-rebuild dry-build --flake .#steelbore-thinkpad` successfully
- [✓] Run `nixos-rebuild build --flake .#steelbore-thinkpad` successfully
- [✓] Run `nixos-rebuild switch --flake .#steelbore-thinkpad` successfully
- [✓] Verify unstable channel build (`nixos-rebuild build --flake .#steelbore-thinkpad-unstable`)
- [~] Verify Niri session boots with the eww bar and dunst
- [✓] Verify COSMIC session boots with panel
- [✓] Verify GNOME session boots on Wayland
- [✓] Verify KDE Plasma 6 session boots on Wayland
- [ ] Verify LeftWM session boots with the eww bar and dunst
- [✓] Verify greetd/tuigreet login with session selection
- [✓] Verify Steelbore palette on TTY
- [~] Verify Steelbore palette on all themed terminals
- [ ] Verify Steelbore palette on both eww bars (Niri and LeftWM) and dunst
- [ ] Verify sudo-rs works for privilege escalation
- [✓] Verify fingerprint authentication (fprintd)
- [ ] Verify Podman with `docker` compat alias
- [✓] Verify Flatpak apps install from Flathub
- [ ] Verify AppImage binfmt execution
- [ ] Verify the Fairing splash on a real boot: progress, Esc journal overlay, no black console before Gantry, shutdown splash (Fairing T-047, T-094); the initrd stays within the ESP budget (#43)
- [ ] Verify the Plymouth boot animation renders on a real boot, and the startup sound plays once per boot
- [ ] Verify the shutdown animation plays at poweroff and reboot, and the Plasma splash plays at a Plasma login

---

## Phase 11: Documentation

- [✓] **README.md**: Project overview and quick start
- [✓] **ARCHITECTURE.md**: System diagrams and data flow
- [✓] **TODO.md**: Implementation checklist (this file)
- [✓] **PRD.md**: Product requirements (v3.2, 2026-09-28 — refreshed against the tree)
- [✓] **AGENTS.md split** (2026-09-24): 88.4k → 31.7 KB, under Claude
      Code's 40k warning and Codex's 32 KiB read limit. The forty constraints
      moved verbatim to **CONSTRAINTS.md** (same numbers; AGENTS.md keeps one
      rule line each); rebuild, skill-pointer and vendored-binary detail
      moved to `docs/`.

---

## Deferred — Engram / MCP follow-ups

- [ ] **Home Manager module in the Engram flake.** It would own `ENGRAM_DB` and
      render `~/.claude/commands/engram-*.md` declaratively. Those files come
      from `engram install` today, which is imperative; doing the rendering in
      Bravais instead was rejected because the `{{DB}}`/`{{HARNESS}}`
      substitution lives in engram's `install.rs` and a Nix reimplementation
      would be a second copy that drifts. Note `is_nix_managed()` makes engram
      *refuse* to write a store-symlinked path (including with `--force`), so
      this is a one-way door — worth doing deliberately, upstream.
- [ ] **Engram `guix.scm`** still carries a placeholder zero source hash and
      does not build. Needs `guix import crate -r engram`.
- [ ] **Tag an Engram release** so `packaging/default.nix`'s `fetchFromGitHub`
      branch can drop `lib.fakeHash`. The flake never takes that branch
      (`srcOverride = self`), so this is only for non-flake consumers.
- [ ] **`engram install --hooks` stays OFF.** It merges a `SessionEnd` entry
      into `~/.claude/settings.json`, which Home Manager does not own — turning
      it on would make two uncoordinated writers to that file.
- [✓] **Register Obscura's MCP server in `mcp-servers/mcp.toml`.** Done as
      server #14 (`command = "obscura"`, `args = ["mcp"]`) in mcp-servers
      `c52abb2`, rendered to all 14 host templates and deployed to 15 live
      configs. No credential, so no `[[secrets]]`, no VSCode override and no
      `ACCEPTED` row in `check.rs`. No `RUST_LOG` block either — measured, not
      assumed: `obscura mcp` emits only JSON-RPC on stdout and nothing on
      stderr, even under `RUST_LOG=debug`.
- [ ] **Deploy Obscura's MCP entry to Claude Code.** The only host `mcpctl
      deploy` could not write: Claude Code owns `~/.claude.json` and rewrites
      it, so a deploy under a running instance is silently reverted, and
      `mcpctl` refuses rather than losing the change. Exit Claude Code, then
      re-run `mcpctl deploy --yes` from `/spacecraft-software/mcp-servers`.
      The other 15 live configs already have it.
- [ ] **`obscura` reaches PATH only at the next `rebuild`.** The Bravais commit
      is pushed and the toplevel builds, but the system has not been switched,
      so every host now points at a command that does not resolve yet. One
      `rebuild` closes this; nothing else is needed.

## Fingerprint & keyring hardening (2026-08-18)

- [✓] Split `steelbore-keyring-unlock` into `steelbore-keyring-check`
      (read-only) + a D-Bus unlock path; drop `--unlock --replace`
- [✓] `steelbore-keyring-check` spawned at session start under Niri and LeftWM
- [✓] Pin the gcr 3 prompter with a version assertion (`modules/core/keyring.nix`)
- [✓] Explicit `fprintAllow`/`fprintDeny` policy (28 → 8 PAM services)
- [✓] Refuse fingerprint for `login` and `cosmic-greeter` (same inversion as greetd)
- [✓] Polkit authentication agent for LeftWM
- [✓] Docs: USER_MANUAL §7.4–7.6, PRD §5.5/§5.6/§6.1, CONSTRAINTS.md #25
- [ ] Enroll `gitway biometric` — **after** a healthy login keyring exists
      (`gitway biometric enroll ~/.ssh/id_ed25519`; do NOT add `--biometric`
      to the `gitway-add` spawn lines, it forces a prompt every login)
- [✓] Keep fingerprint on the COSMIC lock screen (`cosmic-greeter` is the
      lock screen here, not the greeter — classification follows the
      display-manager option)
- [✓] Stop the fingerprint reader USB-autosuspending (udev rule for 06cb:00bd)
- [✓] Keep the reader alive across S3 (`ATTR{power/persist}="1"` for
      06cb:00bd, 2026-09-18) — it is the ONLY USB device here with
      `power/persist = 0`, so it alone is torn down and re-created on resume
      while `1-6`/`1-8`/`1-10` reset in place; fprintd 1.90.9 has no hotplug
      path, so a re-created device kills every running daemon's handle
- [✓] Remove the 2026-09-12 `powerDownCommands`/`resumeCommands` fprintd stop
      — it lost a race against the lock screen in both directions and the
      resume half had become the cause of the failure (CONSTRAINTS.md #39)
- [✓] Confirm persist across repeated suspend/resume cycles (2026-09-18) —
      two back-to-back `rtcwake -m mem -s 20` runs with `power/persist = 1`
      both logged `usb 1-9: reset full-speed USB device number 15 using
      xhci_hcd`, devnum unchanged at 15, no `USB disconnect` at all; the
      reader now resumes identically to `1-6`, `1-8` and `1-10`
- [ ] Confirm the COSMIC lock screen itself takes the print after a resume —
      needs the rebuild first, because the running generation still carries
      the `resumeCommands` stop that kills the greeter's in-flight daemon
- [✓] Ship the `com.bitwarden.Bitwarden.unlock` polkit action
      (`modules/packages/security.nix`) — Bitwarden's biometric unlock is a
      polkit `auth_self` check, and the Flatpak client cannot install the
      action from inside its sandbox
- [✓] Move Bitwarden from the Flatpak to `pkgs.bitwarden-desktop` (2026-09-15)
      — unsandboxed, so it uses the Secret Service directly instead of the
      Secret portal's encrypted-file backend, whose master key a login-keyring
      re-key destroys. The package ships the polkit action itself, so the
      `writeTextDir` above was removed to avoid a `buildEnv` collision
- [ ] Decide the browser-extension path now that the client is unsandboxed: a
      nixpkgs `desktop_proxy` cannot exec inside Flatpak Chrome (its
      `/nix/store` ELF interpreter is not mounted there). Host browser, or
      `--filesystem=/nix/store:ro` override, or desktop-only biometrics
- [ ] `flatpak uninstall com.bitwarden.desktop` by hand — `uninstallUnmanaged`
      is not set, so commenting the entry out does not remove the app
- [ ] Confirm the autosuspend fix across repeated lock/unlock cycles — the
      disconnect was a single correlated occurrence, not yet a proven repeat
- [ ] Test `pam_fprintd` conversation handling in `gtklock`, `swaylock` and
      `polkit-1` — "Place your finger" arrives as `PAM_TEXT_INFO` and blocks;
      if a dialog hangs rather than falling through to password, move that
      service to `fprintDeny`
- [ ] Measure LeftWM's `dbus-run-session` private bus vs the PAM-seeded keyring
      daemon on `/run/user/1000/bus` — Secret Service activation may fail there
- [ ] Single-source the browser probe list shared with
      `modules/packages/flatpak.nix` (deferred; couples a diagnostic to Flatpak)
- [ ] Port `steelbore-keyring-unlock-helper` from `writePython3` to `adit`
      (Rust) once that flake input ships

## Android support (2026-09-09)

- [✓] `steelbore.hardware.android` module — `pkgs.android-tools` + SDK licence
- [✓] `devShells.<system>.android` in flake.nix (`nix develop .#android -c nu`)
- [✓] Enabled on `steelbore-thinkpad`; docs in PRD §6.0, USER_MANUAL §7.4
- [✓] CONSTRAINTS.md #33 — `programs.adb.enable` is removed, not deprecated
- [ ] Confirm `adb devices` sees a real handset without any group membership
      (systemd 260 uaccess); if it reports `no permissions`, the uaccess
      assumption is wrong and udev rules come back
- [ ] Pick real platform/build-tools versions when an actual project exists —
      the current `35`/`36` + `37.0.0` are sensible defaults, not requirements
## GNU Guix (2026-12-08)

- [✓] `steelbore.services.guix` module (`services.guix`, weekly `guix gc`); enabled on `steelbore-thinkpad`
- [✓] Socket activation only — the service's own `wantedBy` made a switch start the daemon before its socket, which then refused to listen (exit 4)
- [ ] Build-test a project's `packaging/guix.scm` (Rendezvous first)

## Waydroid (2026-09-09)

- [✓] `steelbore.services.waydroid` module; enabled on `steelbore-thinkpad`
- [✓] Confirmed XanMod already has binder built in — no extra modules needed
- [ ] Run `sudo waydroid init` once (multi-hundred-MB image download)
- [ ] Verify it starts under Niri; it CANNOT work under LeftWM (X11)
- [ ] Test `waydroid app install` with a locally built APK

## COSMIC un-maximize (2026-09-09)

- [✓] `pkgs/steelbore-cosmic-unmax/` — Rust Wayland client, vendored protocol XML
- [✓] `steelbore.desktops.cosmicUnmax` module on `cosmic-session.target`
- [✓] Plasma: `steelbore-plasma-unmax` KWin script (`users/mj/plasma.nix`) reverts open-time maximizing within 3 s; GNOME: mutter `auto-maximize` off (2026-12-11)
- [✓] Plasma: the revert is deferred (`Qt.callLater`, declarative script) so Krohnkite never files the window as NativeMaximized and misses the restore (2026-12-12)
- [✓] Plasma: the revert bounces (maximize, then restore) so KWin always emits `maximizedAboutToChange`; a Chromium popup that maps with the restore already requested now tiles (2026-12-13)
- [✓] Verified live on Plasma: a BrowserOS `window.open` popup opened maximized beside a tile joins the layout (2026-12-13)
- [✓] Plasma: a lone window fills the work area again (Krohnkite `soleWindowWidth/Height` back at 100%) (2026-12-13)
- [✓] Plasma: the KWin script is renamed `steelbore-plasma-unmax`, beside `steelbore-niri-unmax` and `steelbore-cosmic-unmax` (2026-12-13)
- [ ] Verify live on Plasma: a self-maximizing browser opened beside two tiles joins the layout
- [✓] Scrolling tiling everywhere it exists: Karousel replaces Krohnkite on Plasma (Niri's keys pinned, Krohnkite disabled with its keys cleared); Margo defaults to `scroller` at 0.5 with ⅓/½/⅔ presets (2026-12-13)
- [✓] Gaps 8 px in every session: Margo 10 → 8, Karousel 8/8, COSMIC `(8, 8)`; Niri, PaperWM and LeftWM already 8 (2026-12-13)
- ~~Verify live on Plasma after a login: Karousel tiles, its keys reach their actions (no stale Krohnkite grab), the drop-down terminal stays out of the strip, a self-maximizing browser joins it~~ (dropped: Krohnkite replaced Karousel, 2026-12-18)
- ~~Verify live on Margo and COSMIC: scroller by default, 8 px gaps~~ (dropped: Margo tiles by dwindle since 2026-12-18)
- [✓] Verified live on Plasma: Karousel and the keys load, gaps 8; a window that opens maximized joins the strip (2026-12-13)
- [✓] Plasma: `steelbore-plasma-unmax` gives every new Karousel column half the screen (Karousel has no default width); verified live with popups and a terminal (2026-12-13)
- [✓] Plasma: a window that restores its saved size just after opening (Electron window-state, OpenCode Rune) is put back to a half-screen column within the 3 s grace; verified live with a self-resizing GTK window (2026-12-14)
- [ ] Verify live on Plasma after a rebuild: OpenCode Rune opens as a half-screen column beside Orca
- [✓] `lib/tiling.nix`: one gap and new-column width read by Niri, Margo, LeftWM, PaperWM, Karousel and COSMIC; LeftWM's margins halved, since it applies them per window (16 → 8 px) (2026-12-13)
- [✓] Verified live on COSMIC: globals bind, handles upgrade, state decodes,
      6 pre-existing windows correctly left alone
- [ ] Verify the ACTING path end-to-end — open a self-maximizing client
      (Chrome) with the daemon running and confirm it is unmaximized once
- [ ] Verify the not-COSMIC fallback exits 0 under Niri/GNOME/Plasma (could
      not be tested from a COSMIC session)

## `su` reminder (2026-09-09)

- [✓] `steelbore-su-guard` POSIX helper; `shellcheck -s sh` zero findings
- [✓] Bound in bash (covers Brush), Nushell (`def --wrapped`) and Ion (`alias`)
- [✓] Verified in all four shells with a pty: reminder fires, `n` aborts,
      `y` execs the real su, no-TTY and `STEELBORE_SU_OK=1` skip it
- [✓] Confirmed after activation: `which su` at a config-loaded Nushell
      resolves to a **custom** command from `~/.config/nushell/config.nu`,
      not the external `/run/wrappers/bin/su`

## 3-finger swipe on COSMIC (2026-09-09)

- [✓] Overlay patching cosmic-comp so 3 fingers switch workspaces (4 still works)
- [✓] `doCheck = false` — checkPhase, not the compile, is what exhausts memory
- [✓] Patched cosmic-comp BUILDS: 22 min, exit 0, `--replace-fail` matched
- ~~Rebuild + log out and back in; confirm 3-finger left/right; re-check the
  substitution after any cosmic-comp bump~~ (dropped 2026-11-16: the patch is
  retired; Escape Pod supplies the three-finger swipe, constraint #57)
- [✓] Escape Pod touchpad swipes replace the patch: three-finger left/right on
      COSMIC through `mouseWorkspaceNav.touchpadNames` (2026-11-16)

## AdGuard VPN: SCRIPT routing + teardown helper (2026-09-09)

- [✓] Root-caused the `disconnect` hang: the client SIGTERMs its sudo shim,
      and sudo-rs blocks SIGTERM there (`SigBlk` bit 15, `ShdPnd` bit 15)
- [✓] `steelbore-vpn` crate: `tunnel list` / `status` / `stop`, `schema`,
      `describe`; CLI Standard envelope, exit codes and severity ladder
- [✓] Thread-aware signal deliverability — the tunnel's leader thread blocks
      SIGTERM while a sibling does not, so the leader's mask is the wrong answer
- [✓] PID-reuse guard: `starttime` recorded at discovery, re-checked before
      every signal
- [✓] `cargo fmt`, `cargo clippy -- -D warnings` (pedantic) clean; `nix build
      .#steelbore-vpn` exit 0
- [✓] Live: `tunnel list`/`status` correctly identify the orphaned root tunnel,
      `tun0`, and an unusable route script; `stop --yes` as a non-root user
      exits 4 with the human-escalation hint
- [ ] Live: `sudo steelbore-vpn tunnel stop --yes` against a real tunnel —
      needs root, so it could not be exercised from the agent shell
- [ ] Live: connect with `set-tun-routing-mode script` and confirm the split
      default appears (`ip route | grep -E '0.0.0.0/1|128.0.0.0/1'`) while
      `resolvectl status` still shows DoT + DNSSEC
- [✓] Confirmed after the rebuild: the oneshot unit is active and installed
      the script `-rwx------ root root`, and `steelbore-vpn tunnel status`
      reports `route hook ok (root, 0700)`
- [✓] Routing mode set to `script` (one-time, imperative); `config show`
      confirms it alongside `Change system DNS: off`

## Chrome Remote Desktop: dummy/void drivers (2026-09-10)

- [✓] Root-caused the restart loop: `ModulePath` lacked `xf86-video-dummy`
      and `xf86-input-void`, so the headless server found no screens
- [✓] `buildEnv` union of the three module trees, `pathsToLink` scoped to
      `/lib/xorg/modules`
- [✓] Verified by running: both modules load, DUMMY(0) initialises a screen,
      `xdpyinfo` against the test display reports 1 screen at 1024x768, and
      zero fatal errors
- [✓] Confirmed after the rebuild: `chrome-remote-desktop@mj.service` is
      `active (running)`; the Google host authorization survived
- [✓] Renamed to the top-level `xf86-video-dummy` / `xf86-input-void` attrs --
      the `xorg.*` set is deprecated and warned on every evaluation

## Steelbore OS identity (2026-10-09)

Plan: `PLAN.md` (M0–M3). Long form: PRD §4.6.

- [✓] `lib/identity.nix` — the single source (names, ids, URLs, attribution,
      logo icon names, Arabic-origin star codenames: 26.05 Altair,
      26.11 Aldebaran, 27.05 Betelgeuse)
- [✓] `steelboreIdentity` threaded through `specialArgs` and
      `extraSpecialArgs` in `flake.nix`
- [✓] `modules/core/identity.nix` — os-release (`ID=steelbore`,
      `ID_LIKE=nixos`, `VARIANT=Bravais`, vendor, CPE, URLs, `ANSI_COLOR` from
      the palette's `accent`, `LOGO=steelbore-os`, codename in `VERSION` /
      `VERSION_CODENAME` / `PRETTY_NAME`) and lsb-release; evaluated on both
      channels
- [✓] Boot-menu titles, getty greeting and initrd os-release follow
      (installer script and initrd os-release built)
- [✓] Boot-menu version column left untagged (no `system.nixos.tags`)
- [✓] tuigreet greeting, both eww bar titles (Niri, LeftWM) and the
      `steelbore` Nushell banner (with the §15.2 attribution) read the identity
- [✓] Plymouth theme `Description=` reads the identity
- [✓] `pkgs/steelbore-branding` — emblem + wordmark icons recoloured from
      the palette's `foreground`, PNGs via `resvg`, plus the symbolic emblem
      (`logoSymbolic`) Plasma's launcher buttons draw in the scheme's colour
- [✓] `modules/theme/branding.nix` — icons system-wide, KDE
      `/etc/xdg/kcm-about-distrorc`
- [✓] `preflight` and `bravais-mcp` print the OS name and URL from the
      identity (build-time env vars)
- [✓] CONSTRAINTS.md #46 — every NixOS release needs a codename
- [✓] Docs: AGENTS.md, README.md, PRD.md §4.6, CHANGELOG.md
- [✓] Gates: stable toplevel build, unstable `drvPath` eval, REUSE lint
- [✓] Confirm `/etc/NIXOS` on the live host right before the first switch
- [✓] First switch, then check `hostnamectl`, `bootctl list`, a TTY greeting
      and `cat /etc/os-release` (2026-10-11; boot titles read from the
      entry builder, since `/boot` is root-only)
- [✓] `steelbore-version` (Rust, `pkgs/steelbore-version/`): version line,
      `--pretty`, `--codename`, `--revision`, `--json`/`--fields`, `schema`,
      `describe`; reads `/run/current-system/sw/share/steelbore/version.json`
- [✓] `nixos-version` as its alias, byte-compatible with upstream except
      the codename; upstream's script disabled (CONSTRAINTS.md #47)
- [ ] Switch, then check `steelbore-version`, `nixos-version`,
      `nixos-version --json` and `steelbore-version` inside a sandboxed shell
- [ ] `steelbore-help` and the Steelbore OS manual (PLAN.md M5)
- [ ] Rollback drill: boot the previous generation and switch forward again
- [ ] Visual check: GNOME About (emblem), COSMIC About (name only), KDE Info Center (wordmark), both
      bars, the greeter, one TTY
- [ ] `/etc/machine-info` (pretty hostname, chassis, icon) (optional)
- [ ] fastfetch logo for `ID=steelbore` (optional)
- [ ] Construct's `spacecraft-missing-pkg` skill detects NixOS by `ID=nixos`
      only; it should also accept `ID_LIKE=nixos` (fix upstream)
- [ ] Decide whether KInfoCenter shows the codename
      (`UseOSReleaseVersion=true` in `kcm-about-distrorc`)

## Rebuild progress display (2026-10-19)

- [✓] Authenticate at startup before SSH/sync/updates, consistently select sudo/doas/run0 in all three rebuild implementations, and retain system credential-expiry policy without a keep-alive
- [✓] `preflight` follows the detached Flatpak update with a live bar parsed
      from its log (`pkgs/preflight/src/progress.rs`); `--detach-flatpak`
      returns at once; `preflight flatpak status|watch`
- [✓] Spinner beside the silent steps (disk accounting and the
      mcpctl probe); nothing drawn for agents, CI or pipes; ASCII on the
      Linux console
- [✓] Same watcher in `users/mj/rebuild-classic.nu` (`flatpak-watch`) and
      `scripts/rebuild-classic.sh`
- [✓] Persistent bottom status bar across the run (`pkgs/preflight/src/ui.rs`),
      full-screen `ratatui` TUI (`--tui` / `-E` / `--format explore`), Standard
      §18 linear accessible mode (`--accessible` / `SPACECRAFT_A11Y`), per-package
      `[idx/total]` and `[OK] built .#<attr> -> <ver> (<took>)` lines in
      `pkgs/update-vendored.nu`, and authorization notifications (`pkgs/preflight/src/notify.rs`:
      D-Bus `org.freedesktop.Notifications` with auto-dismiss, terminal bell and
      OSC 9/777/2, Zellij pane and tab badges; `--no-notify`)
- [ ] First live run on the ThinkPad against a real Flatpak update
- [✓] TUI is the default for a rebuild at an interactive terminal; `--cli`
      (`--format human`) for line output; per-step summary and failing log
      tail left in the scrollback when the TUI closes; full output in
      `~/.local/state/preflight-last-run.log`
- [ ] `--agent` mode beyond `--json`: non-interactive auth that fails fast,
      per-step JSON events, a bounded failure log (separate PR)

## Rebuild builds origin's latest code (2026-10-19)

- [✓] `preflight` fetches and fast-forwards the checkout before building
      (`pkgs/preflight/src/git_sync.rs`); a branch deleted upstream falls
      back to `main`; uncommitted changes are carried with a warning;
      refuses clashing changes, local-only branches and diverged history
      with exit 5 and a runnable hint
- [✓] `--branch <name>` / `-b` to test a PR branch; `--no-sync` to build
      the tree as it is; `--dry` only reports
- [✓] Same step in `users/mj/rebuild-classic.nu` and `scripts/rebuild-classic.sh`
- [✓] Scenario tests against throwaway git repos (all three implementations)
- [✓] First live run on the ThinkPad (2026-10-19): the sync worked, then
      refused the next run over preflight's own uncommitted vendored-pin
      bumps; dirty trees are now carried, not refused
- [ ] Second live run with uncommitted pins carried

## Deps commit (2026-10-24)

- [✓] After a successful switch on `main`, `preflight` commits the paths it
      bumped (`flake.lock`, vendored pins, `.github/skills/` when `construct`
      moved) on a new local `chore/deps-bump-<date>` branch with a plain,
      signed `git commit`, switches back and never pushes; `--no-commit`
      opts out (`pkgs/preflight/src/deps_commit.rs`, constraint #53)
- [ ] First live run: confirm the SSH-signed commit and the switch back

## AppImage updates (2026-10-21)

- [✓] Every `preflight` run asks Gear Lever which AppImages have updates;
      `--update-appimages` applies them, `--full-update` implies it, `--no-appimages`
      skips the check, `preflight appimage status` reports alone
- [ ] First live run: confirm Gear Lever's `--list-updates --json` on the machine
- [ ] Decide for Orca, Warp and WaveTerm in `~/Applications`: integrate them in
      Gear Lever (and set an update source where none is embedded) or leave them
      self-updating

## Out-of-band AI tool updates (2026-10-13)

- [✓] `preflight --update-ai-tools` runs each out-of-band AI tool's own
      updater (`pkgs/preflight/src/ai_tools.rs`); `--full-update` implies it
- [✓] First live run (2026-10-13): kilo, mimo, kimi and qwen moved to npm
      globals (their own updaters failed); the cap went from 10 to 30 minutes
- [ ] Restore the other npm globals: `gemini`, `openclaude`, `pi`,
      `task-master`, `deepcode`, `bailian` and `ark-helper` are dangling links
      (their `~/.npm-packages/lib/node_modules` entries are gone)
- [✓] `cursor-agent update` failed `[unauthenticated]`; fixed by `cursor-agent login`
- [✓] OpenCode CLI moved to 2.x (`opencode upgrade --major`, 2026-10-13; npm
      `@opencode/cli`, not `opencode-ai`); `opencode upgrade` tracks 2.x from here
- [✓] OpenCode Desktop 2.x is packaged; preserve its Bun CLI with `dontStrip`
      and verify its version and `serve --help` after fixup (constraint #54).
      A previously cached stripped CLI needs replacement even after a same-version rebuild
- [✓] Removed the broken `kimi-cli` uv tool (superseded by Kimi Code from npm)

## Preflight TUI help (2026-12-15)

A help panel in the full-screen TUI (`pkgs/preflight/src/help.rs`); `--help`
already lists every flag (#368).

- [✓] One shared table of TUI keys (`help::KEYS`) for the Keys section; the hint
      line keeps its own short forms per width
- [✓] Group headings on every flag (Rebuild, Updates, Maintenance, Output);
      `--help` shows grouped Options
- [✓] Help open/closed state; `?` and `F1` open it
- [✓] While help is open, `Esc`, `q` and `?` close it and never stop the run;
      Ctrl+C still stops it
- [✓] Centred panel, full-screen below 60x16, colours from palette roles
- [✓] Keys section from the shared table
- [✓] This-run section: flags given and active environment overrides
- [✓] All-flags section built from the flag definitions, under their headings
- [✓] Tasks legend section
- [✓] Scrolling and `1`-`4` section jumps inside help
- [✓] `Help: ?` in every width of the hint line
- [✓] Tests: `Esc` closes help without stopping the run; every flag appears in
      All flags; the panel draws at 80x24 and 40x12
- [✓] Docs: `docs/rebuild.md` (the panel, the stray `f` key, `q`/`Esc` stop
      without confirmation), AGENTS.md, CHANGELOG
- [✓] Gates: `cargo test`, clippy, `nix build .#preflight`, toplevel build, REUSE

## Desktop round, 2026-12-18

- [✓] Merge #372: Minimon shows CPU, RAM, then network; the Launcher, App
      Library and Workspaces buttons leave the COSMIC panel
- [✓] COSMIC: put the Workspaces button back right after the banner, until
      the hot corner works
- [✓] COSMIC hot corner: a small Rust layer-shell program with a 1-pixel
      top-left target that opens the workspace overview; then take the
      Workspaces button out again (`pkgs/steelbore-cosmic-hotcorner`)
- [✓] Verified live on COSMIC: the top-left hot corner opens the
      workspace overview (2026-12-18)
- [ ] Fingerprint at the COSMIC lock screen: cosmic-greeter arms
      pam_fprintd before suspend, the reader resets on resume ("device was
      disconnected"), and the one attempt falls to the password. Try a
      second pam_fprintd attempt in the cosmic-greeter stack; test across
      `rtcwake -m mem` (constraint #39: never stop fprintd from a sleep
      hook). Retry on `PAM_AUTHINFO_UNAVAIL` only is in; tick after a real
      suspend unlocks by fingerprint
- [✓] COSMIC Bluetooth applet shows "off": the Intel adapter comes back
      from resume as hci1 while the applet still follows hci0. Restart the
      applet when bluez adds an adapter
- [✓] Steelbore system-monitor applet for COSMIC in place of Minimon: CPU
      and RAM with the eww glyphs and 75%/90% warning and error colours,
      then download and upload rates (`pkgs/steelbore-cosmic-monitor`)
- [✓] Verified live on COSMIC: the system-monitor applet shows CPU, RAM
      and network on the panel (2026-12-18)
- [✓] Dwindle tiling on Margo (`default_layout = dwindle`, thumb buttons
      switch tags) and LeftWM (`layouts` back, Dwindle first); popups keep
      focus there already (Margo moves focus on pointer motion only,
      LeftWM warps the pointer to a new window)
- [✓] Dwindle tiling on Plasma: Krohnkite (Spiral first, new windows
      last) instead of Karousel, keys pinned to the shared scheme and every
      karousel-* key cleared, `steelbore-plasma-unmax` back to the
      maximize bounce alone, thumb buttons to workspaces
- [✓] Verified live on Plasma after a login: Krohnkite tiles by Spiral, its
      keys reach their actions (no stale Karousel grab), the drop-down
      terminal stays untiled, a popup keeps focus under KWin's
      focus-follows-mouse (2026-12-18)
- [✓] Dwindle tiling on GNOME: Pop Shell (COSMIC's ancestor) instead of
      PaperWM, keys on the shared scheme, GNOME's own 3-finger workspace
      swipe back once PaperWM's is gone, thumb buttons to workspaces
- [✓] Verified live on GNOME and Margo: new windows tile by dwindle; on
      GNOME the drop-down terminal floats, and the 3-finger swipe and the
      thumb buttons switch workspaces (2026-12-18)
- [✓] Verified live on GNOME: Pop Shell's focus, move, rotate, adjust,
      float and maximize keys reach their actions, Super+Up no longer
      maximizes, a Bitwarden passkey popup tiles and keeps focus, the
      drop-down terminal floats (2026-12-18)
- [✓] Record the scrolling setup before the switch
      (`docs/tiling-scrolling.md`, tag `tiling/scrolling-2026-12-18`)
- [✓] GSConnect in Chrome, Brave and Edge: as a system extension GSConnect
      never writes its `org.gnome.shell.extensions.gsconnect.json`
      native-messaging manifest; ship it from
      `users/mj/browser-integration.nix`
- [✓] GSConnect in Chrome and Brave, again: GSConnect, as a system
      extension, deletes its manifest from the Chrome and Brave profile
      folders at every start (Edge's survived); those two now read it from
      `/etc/opt/chrome` and `/etc/chromium` (`lib/gsconnect-host.nix`)
- [ ] Verify live on GNOME after a rebuild: the GSConnect extension in
      Chrome and Brave shows the phone, with no red badge
- [✓] Disk space: Pathfinder `target/` and `fuzz/target/`, the
      pre-Flatpak browser profiles, stale appimage-run extractions and
      unreferenced store paths removed (6.6 → 23 GB free); system
      generations older than 3 days handed to the maintainer

## Full-disk encryption (2026-10-21)

Planned in PRD §16.8; analysis in `docs/luks.md`. Not started; the conversion
path (disko reinstall or in-place) is still undecided.

- [ ] L-001 Choose the conversion path: disko reinstall (recommended) or
      in-place reencrypt
- [ ] L-002 Back up `/home` (155G) and `/var/lib` state before any disk change
- [ ] L-003 Add a default-off `steelbore.boot.luks` option:
      `boot.initrd.luks.devices.cryptroot` with `allowDiscards` and
      `bypassWorkqueues`, and `fileSystems."/"` pointed at `/dev/mapper/cryptroot`
- [ ] L-004 Re-measure the initrd with the option on against constraint #43
      (2026-11-17: 39.1 MiB, about 10 MiB of headroom; the TPM2 stack stays)
- [ ] L-005 Convert or reinstall the root, then enable the option on conversion day
- [ ] L-006 Verify unlock through the Fairing splash, and that greetd starts
      after unlock
- [ ] L-007 Later: TPM2 enrolment (`systemd-cryptenroll --tpm2-pcrs=7`) together
      with lanzaboote Secure Boot, with a recovery key kept
- [ ] L-008 Turn `systemd.shutdownRamfs` back on when the option is on, so
      systemd-shutdown can detach the dm-crypt device (constraint #51)

## Cyclorama wallpaper tool (2026-12-12)

- [✓] `pkgs/cyclorama` — Rust CLI + TUI (`cyc`, also `cyclorama` and `wallpaper`): `list`, `get`,
      `set`, `apply`, `deco` (Deco-R picker), `schema`, `describe`; CLI Standard envelope,
      exit codes, agent detection, `--dry-run`, `--fields`, accessible mode
- [✓] GNOME (`gsettings`), Plasma (appletsrc / `plasma-apply-wallpaperimage`)
      and COSMIC (cosmic-bg RON) writers, each a tested text transform
- [✓] X11 root wallpaper in pure Rust (x11rb, RandR, `_XROOTPMAP_ID`) —
      replaces feh for LeftWM's login wallpaper
- [✓] `lib/wallpaper.nix` split into `dir` + `name`; Niri, Margo and LeftWM
      login lines call `cyc apply`
- [✓] Docs: AGENTS.md, PRD.md §9.4/§9.6, docs/cyclorama.md, CHANGELOG.md
- [ ] Verify on real logins: Niri, Margo, LeftWM (multi-monitor), and `set`
      from the picker on GNOME, Plasma and COSMIC

## Tailscale (2026-12-23)

- ~~Sign in and verify Tailscale SSH~~ (dropped: replaced by the Muse bridge)

## Muse bridge (2026-12-25)

- [✓] `pkgs/muse-laptop-bridge/` and `steelbore.services.museBridge`, on in `hosts/common.nix`; Tailscale removed
- [ ] Approve Muse's machine on the tailnet and register the bridge with a one-off auth key
- [ ] Check from Muse: `hostname && whoami` answers `muse`, and `/home/mj` is refused

## Brightness control (2026-12-31)

- [✓] `steelbore-brightness` (Rust): CLI, terminal slider, popup control
- [✓] Popup slider on the Niri, Margo and LeftWM eww bars
- [✓] Tested on the ThinkPad by the user (2026-12-31)
- [✓] Terminal protocols in the slider (`spacecraft-tui-protocols`): kitty keyboard
- [ ] External monitors (DDC/CI) are not covered

## Known Issues & Notes

1. **COSMIC packages**: Uses native nixpkgs module (no third-party flake). `useFetchCargoVendor` deprecation warnings come from upstream nixpkgs packages — harmless.

2. **claude-code**: Installed out-of-band via the official installer (self-updating; release cadence outpaces nixpkgs). The former npm-pinning overlay was retired; `unstablePkgs.claude-code` in `modules/packages/ai.nix` is the declarative re-enable path. See `CONSTRAINTS.md` #4.

3. **XanMod kernel**: Sourced from unstable channel for latest version.

4. **sequoia-wot**: Tests disabled via overlay due to build failures.

5. **Console keymap**: Set to `us` only -- ckbcomp can't resolve multi-layout XKB configs (`us,ara`).

6. **Bash cannot be replaced via nixpkgs overlay**: Every nixpkgs derivation uses `final.bash` as its build shell via stdenv. Overriding `pkgs.bash` in an overlay creates an unavoidable bootstrapping cycle (`final.bash → prev.bash.stdenv.shell = "${final.bash}/bin/bash" → final.bash`). Bash is excluded from login shells but `programs.bash.enable` must remain `true` for NixOS PAM and activation script generation. Users get Nushell; root gets Brush.

7. **Overlays** are defined inline in `modules/core/nix.nix` (sole location; the dead `overlays/` reference copy was deleted).

8. **task-master-ai**: nixpkgs build is unfixable via overlay — upstream's `package-lock.json` omits the platform-specific optionalDependencies of `@biomejs/biome` and `esbuild`, and `npm ci`'s lockfile validation runs before any `--omit=optional` or fetcher-v2 logic. `modules/packages/ai.nix` ships a `task-master` shell wrapper that runs `npx -y --package=task-master-ai task-master "$@"` against `pkgs.nodejs` instead. See `CONSTRAINTS.md` #3.

9. **xdg-desktop-portal routing under multi-DE**: With GNOME, COSMIC, Plasma all enabled, each DE's NixOS module registers its own portal backends via `xdg.portal.extraPortals` and `configPackages`. The active backend is selected per-session via `XDG_CURRENT_DESKTOP`. Bravais adds explicit `xdg.portal.config.<de>.default` routing in `modules/desktops/cosmic.nix`, `modules/desktops/gnome.nix`, and `modules/desktops/plasma.nix` so Screenshot/ScreenCast/FileChooser interfaces resolve deterministically per session — without it, dbus startup popups and PrtSc "server crash" can occur in COSMIC.

10. **Empty files are `application/x-zerosize`, not `text/plain`** -- and it is not a subclass, so a `text/plain` default does not cascade. A file manager's "New file" produces exactly this, which is how COSMIC Files opened gedit (whose desktop entry claims `x-zerosize`; cosmic-edit's does not) while `text/plain` pointed at cosmic-edit. Fixed by making the handler *role* own the MIME list in `lib/default-apps.nix` instead of trusting each app's `MimeType=` line. Diagnose with `gio info -a standard::content-type <file>`; `xdg-mime query filetype` reports `text/plain` for an empty file and will mislead you. See `CONSTRAINTS.md` #22.

11. **Unified `start-<de>` commands**: All desktops expose a `start-<de>` launcher (`start-cosmic`, `start-gnome`, `start-plasma`, `start-niri`, `start-margo`, `start-leftwm`). `start-cosmic` comes from upstream `pkgs.cosmic-session` and `start-margo` is Margo's own supervisor (`pkgs/margo`); the rest are `writeShellScriptBin` wrappers in `modules/login/default.nix`. `start-leftwm` is the `startx` wrapper around `leftwm-xinitrc`.

---

## Summary

| Phase | Status | Progress |
|-------|--------|----------|
| 1. Foundation | Complete | 14/14 |
| 2. Core Modules | Complete | 32/32 |
| 3. Theme Engine | Complete | 11/11 |
| 4. Login Management | Complete | 6/6 |
| 5. Desktop Environments | In Progress | 63/69 |
| 6. Package Modules | In Progress | 139/146 |
| 7. Hardware Modules | Complete | 12/12 |
| 8. Host & User Config | Complete | 37/37 |
| 9. Overlays | Complete | 4/4 |
| 10. Testing | In Progress | 13/21 |
| 11. Documentation | Complete | 5/5 |
| **Total** | **94%** | **336/357** |

Counts are top-level `- [✓]` items per phase (sub-items and `[~]` partials
excluded); the dated sections after Phase 11 track their own follow-ups and
are not counted here.

---

*Last updated: 2026-04-20*
