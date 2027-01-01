# Changelog

All notable changes to Bravais are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

### Added

- **Ratspace** (Rust), a terminal-first Wayland desktop, as a greeter session
  (`steelbore.desktops.ratspace`), packaged from our fork at a pinned commit
  (`pkgs/ratspace`, built with a `fenix` stable toolchain), with the
  Bravais palette, font and shared keys. Its built-in locker takes Super+L
  and locks after five minutes idle; a lid close does not lock it.
  Super+Shift+V dictates (whisper.cpp), and Super+Shift+/ shows a cheat sheet
  generated from the bindings. It follows the shared Bravais keys, including
  move and resize pane, anyrun and rofi, drop-down shell, browser and radio
  keys. Super+Q closes the app first, then the pane (our fork's one change).

### Fixed

- **Foot starts without a config error.** Foot 1.28 no longer accepts the
  `[colors]` section, so the theme now writes `[colors-dark]`.
- **Mic mute works again on Niri and Margo.** The key, and a right click on the
  bar's mic icon, muted the microphone with `wpctl` and then SwayOSD unmuted
  it. Both now toggle once, through `swayosd-client`.
- **Bitwarden starts with Margo** when its "start at login" setting is on, as
  it does in the desktops that run XDG autostart.

### Added

- **Screen brightness control** (`steelbore-brightness`, Rust): a command line
  (`get`, `set`, `up`, `down`, `--json`), a terminal slider (`tui`), and a
  small popup slider on the Niri, Margo and LeftWM bars. Left click the bar's
  brightness reading for the popup, right click for the terminal slider, or
  scroll over it. The terminal slider uses the kitty keyboard protocol where
  the terminal has it (`--term-protocols` or `SPACECRAFT_TERM_PROTOCOLS`
  overrides).
- **A clipboard icon on the Niri, Margo and LeftWM bars.** Left click opens
  `ringboard-tui` in WezTerm, right click opens Ringboard's window, as
  Super+Ctrl+V does. The TTYs get nothing new.
- **ricom as an optional LeftWM compositor.** Set
  `steelbore.desktops.leftwm.compositor = "ricom"` to run this young Rust port
  of picom instead, with matching settings. picom stays the default.
- **`preflight` pauses when there is no network.** It waits for
  `cache.nixos.org` (up to 30 minutes) before the update checks and before the
  build, instead of failing every lookup and letting nix drop the binary cache
  and build everything from source. `--no-network-wait` skips it. A vendored
  check that misses a package is now reported as failed, not `[OK]`.
- **Rendezvous is installed.** `rendezvous <file>` queues files into one mpv
  player, with or without it being the default handler.
- **Rendezvous as a media handler option.** `app set videoPlayer rendezvous`
  (and `app set audioPlayer rendezvous-audio`) opens video and audio files in
  one shared mpv: a second file joins the running player's playlist instead of
  opening another window. Rendezvous shares umpv's socket. It is now the
  default for both, in place of COSMIC Player, which stays installed.
- **LightningView, Lap and PIC.** An image viewer and two photo managers, from
  upstream's `.deb` files and bumped by `update-vendored`. Lap's interface is
  Vue rather than Rust.
- **Herdr's desktop app.** `herdr-app`, with `herdr-core` (`hc`) to run its
  terminals, both from upstream's release archives and bumped by
  `update-vendored`. The app's own updater is turned off.
- **youtui.** A YouTube Music TUI and CLI, built from source; bumped by hand.
- **Remote access for Muse, replacing Tailscale.** `steelbore.services.museBridge`:
  Muse's Rust bridge joins the tailnet by itself and forwards to a loopback-only
  SSH server that admits a new unprivileged `muse` account. The Tailscale daemon
  and Tailscale SSH are gone.
- **Atkinson Hyperlegible fonts.** The original, Next and Mono families, for apps
  to pick; the default fonts are unchanged.
- **Herdr and freemux.** An agent multiplexer from nixpkgs, and a coding-CLI
  orchestrator from its static release binary, bumped by `update-vendored`.
- **Sonora, rmpc and ytermusic.** Sonora comes from upstream's own flake and is
  compiled locally (its binary cache is not trusted). rmpc and ytermusic are from
  nixpkgs, with rmpd (a Rust MPD server, vendored) serving `~/Music` for rmpc.
  rmpc's YouTube downloads do not play through rmpd.
- **`steelbore-defaults`: which application opens what, and changing it live.**
  A Rust tool that lists every file and link type with its default and every
  claimant (`audit` for those a browser may open by accident), and sets a type,
  an extension, a link scheme or a whole role in every session without a
  rebuild. Choices last until reset or until the declared default changes.
  `app now` goes through it with `--temporary`, so it now also reaches COSMIC
  applications under Margo and keeps defaults set in COSMIC Files.
- **Default-application roles for PDF, mail, archives, video and audio.**
  COSMIC Reader, Tuta, Ark and COSMIC Player; change them with `app set`.

### Changed

- **LeftWM runs ricom instead of picom.** Set `compositor` back to `"picom"` in
  `hosts/common.nix` to return.
- **ricom comes from our fork, `Spacecraft-Software/Ricom`.** Transparent windows
  show what is below them, also at full screen. ricom exits when the X server
  does, instead of using a full CPU core and flooding the log, and a second copy
  refuses to start. `ricomctl` refuses out-of-range numbers and control
  characters, and no longer prints those in window titles to the terminal.
- **`ricomctl` has new commands, and prints JSON in a pipe.** Commands are now a
  noun and a verb, such as `ricomctl window list`; the earlier words still work.
  Scripts need two changes: piped output is JSON, with a new shape for `--json`,
  and `ricomctl quit` needs `--yes`. For text in a pipe, add `--color always`;
  that has no effect where `AI_AGENT`, `AGENT` or `CI` is set. New
  are `--dry-run`, exit codes that name the problem, and `describe` and `schema`,
  which tell programs what the tool can do. Log out and back in after the
  update: the new `ricomctl` does not work with a ricom started before it.
- **bluetui comes from our fork, `Spacecraft-Software/bluetui` 0.9.1**, in place of
  0.8.3 from nixpkgs. It adds an interactive command line (`--interactive`),
  commands for scripts, accessible mode, remappable keys and the Steelbore
  themes. Pairing and unpairing questions start on "No".
  Closing its window or ending it with a signal restores the terminal.
- **wiremix comes from our fork, `Spacecraft-Software/wiremix`**, in place of the
  one from nixpkgs (version in `pkgs/wiremix/package.nix`). It adds commands for scripts, a command prompt (`-i`),
  accessible mode and the Steelbore themes, and also answers to `audio-mixer`.
  `-v` now means `--verbose`; `--tab` picks the first tab. It restores the
  terminal when it is killed or crashes, and shows a hand over what you can click
  in terminals that support it (`--term-protocols=-all` turns that off).
- **Flake inputs and vendored pins:** Construct, Claude Desktop, Codex Desktop,
  Grok Build, Obscura, rmpd and the Artcraft apps.
- **Vendored pins:** BrowserOS.
- Terminals, bars and the monospace default use DejaVuSansM Nerd Font in
  place of JetBrainsMono, which is no longer installed (no ligatures, and
  tighter lines). The serif default is DejaVu Serif. The interface and
  sans-serif default stay on Hack.
- **`umpv` is now Rendezvous.** `umpv` and its desktop entry run a small shell
  shim that hands the files to `rendezvous`, in place of mpv's Python script.
  Both feed the same player. Unlike the old `umpv`, a missing local file is
  reported, and a name with control characters is refused. mpv itself is
  unchanged and still comes from the binary cache.
- **Rendezvous is pinned to its v0.3.1 release.** The `rendezvous` input
  followed Rendezvous `main`, so `nix flake update` pulled unreleased code
  that still reported the last release's version. It now names the release
  tag (`github:Spacecraft-Software/Rendezvous/v0.3.1`), and moves only with a
  Rendezvous release. v0.3.0 adds `rendezvous queue list -E` (interactive
  table), `player start`, and Windows support; v0.3.1 fixes flags placed before
  a subcommand, which were read as file names.
- **Antigravity Desktop and IDE come from nixpkgs-unstable.** The
  `antigravity-nix` flake input is gone, and so is the version probe that
  `preflight`, `rebuild-classic` and `rebuild-classic.sh` ran for it, with the
  `antigravity-status` command. Desktop moves back from 2.43.0 to the version
  nixpkgs ships until nixpkgs catches up. The IDE keeps its settings in
  `~/.antigravity-ide`.
- Bumped the Construct flake input. It adds the `spacecraft-simplified-english`,
  `ohmyrust` and `ohmygo` skills and updates existing ones; `.github/skills/` is
  synced to it.
- Bumped flake inputs (Construct, mcp-servers) and the vendored Claude Desktop
  and Ollama pins.
- Bumped flake inputs (nixpkgs, Home Manager unstable, Construct) and the vendored
  AdGuard VPN CLI, Artcraft, CodeRabbit CLI, Codex Desktop, GitHub Copilot app,
  Goose Desktop, Grok Build and OpenCode Desktop pins.
- **Greeter session list.** Ordered as shells, then Margo, Niri, LeftWM, COSMIC,
  GNOME and Plasma; mjsh and Nushell are now `MJSH Shell` and `Nu Shell`.
- **Antigravity and Claude Desktop are bumped.** Moves the `antigravity-nix`
  flake input, which also fixes the Antigravity Desktop launcher for the
  executable Google renamed, and the vendored Claude Desktop release.
- **Ollama and flake inputs updated.** Moves the vendored Ollama release,
  nixpkgs (both channels), Home Manager (both), branding, calinator, construct,
  engram, escapepod, fairing, gantry, mcp-servers, pathfinder and vacuum.
- **Claude Code takes Construct skills from claude.ai only.** `.claude/skills`
  is now `none` in `agentPaths`, because the copies claude.ai syncs into
  `~/.claude/skills/synced` listed the same skills a second time. Links made by
  earlier generations are not pruned; delete those pointing into
  `~/.local/state/construct/current` once after the rebuild. `skills-sync` no
  longer updates Claude Code; upload to claude.ai does (constraint #41).
- **The skills sync is a Rust tool.** `nix run .#sync-skills` (`--check` to
  report only) replaces the Nushell script `pkgs/sync-skills.nu`; `preflight`
  and the Skills Drift workflow run it. It checks that every listed skill
  exists upstream before it changes anything, verifies the source against the
  lock's hash, and adds `--json`, `schema` and `describe`.
- **COSMIC lock screen: second fingerprint retry, and pam_fprintd `debug`.**
  After a long sleep the lock screen offered no fingerprint, and the journal
  held no pam_fprintd line for that wake, so the single retry from #375 never
  ran. `cosmic-greeter` now has two retries after a reader error (a mismatch
  still goes straight to the password) and logs every pam_fprintd return code,
  so the next failed wake shows the cause. Remove `debug` once a suspend,
  resume and fingerprint unlock is confirmed (constraint #39).
- **`preflight` follows the Spacecraft CLI and palette standards.** A bad flag
  now gets a structured `INVALID_ARGUMENT` error with a hint (exit 2) when the
  caller is a machine, instead of clap's plain text. New global flags:
  `--fields`, `--print0`/`-0`, `--absolute-time`, `--yes`/`--force` and
  `--theme`; `--format` also takes `jsonl`, `yaml` and `csv`. Colours now come
  from the resolved Steelbore theme (`--theme`, `SPACECRAFT_THEME`, the
  `theme.toml` declarations): `NO_COLOR` gives `steelbore-mono`, accessible
  mode the `-high-contrast` sibling, and a truecolor terminal gets the exact
  palette values instead of 256-colour approximations. Diagnostics that end in
  "run: <command>" carry the command in a `hint` field. The deps-bump branch
  date is UTC. Role values are in `pkgs/preflight/data/themes.json`, generated
  by `data/gen-themes.py` from the palette contract.

### Removed

- **The Ptyxis Flatpak.** Ptyxis came from both nixpkgs and Flathub and showed
  twice in every menu; the nixpkgs one stays. An installed copy goes with
  `flatpak uninstall app.devsuite.Ptyxis`.

### Fixed

- **The workspace numbers in the LeftWM bar line up.** They sat 7 px above the
  rest of the bar, and left of center over the active underline.
- **The emblem and "STEELBORE OS" line up in the eww bars.** They sat 1 px below
  and 1 px above the center line in LeftWM, Niri and Margo.
- **LeftWM has a compositor again.** Its theme started picom without the
  `picom.conf` beside it, and picom 13 exits when no backend is configured, so
  vsync, fading and inactive-window opacity did not apply. Unloading the
  theme stops picom, and reloading it applies a changed config.
- **picom no longer autostarts outside LeftWM.** Its autostart entry ran it
  with no config in every desktop, where the unit failed. LeftWM still starts
  it; the `picom` command is no longer on PATH.
- **The Rendezvous lock hash now matches GitHub's archive.** It covered a full
  checkout, including the folders the archive leaves out, so a machine without a
  cached copy failed to evaluate.
- **PDF files no longer open in Brave from COSMIC Files.** No default was
  declared for them, and COSMIC Files then takes the first claimant by name
  (constraint #69).
- **COSMIC shows which radio was switched.** `cosmic-osd` knew only the airplane
  icon, and showed it only when every rfkill device was blocked, so Bluetooth or
  Wi-Fi alone gave no popup, or the airplane when it was the last radio on. A
  patch (`pkgs/cosmic-osd/radio-osd.patch`, constraint #66) gives each its own on
  and off icon and keeps the airplane for both going together.
- **Plasma shows a popup when a radio is switched.** Plasma has Bluetooth and
  Wi-Fi popups, but nothing in 6.8 triggers them. A small Rust user service
  (`steelbore-plasma-radio-osd`, constraint #67) watches rfkill and does, with
  an airplane popup when both switch together.
- **COSMIC's Bluetooth applet really is restarted when the adapter returns.**
  The watcher's `pkill -x` could not match the applet's name, so after a resume
  the panel kept showing Bluetooth as off. It now matches the command line.
- **The Niri, Margo and LeftWM bars' Bluetooth icon follows the adapter.**
  `steelbore-bt-state` now reads BlueZ's adapter power and uses rfkill only when
  BlueZ gives no answer. `steelbore-bt-toggle` flips the same state, and its
  popup has its own Steelbore SVG icons.

- **OpenCode Desktop 2.6.6 builds again.** Upstream replaced the Electron app with
  a native one and moved the launcher, so the bump failed and `preflight`
  reverted it. The package now repackages the new layout (constraint #64) and
  no longer gets the Electron keyring flag.

### Added

- **`steelbore-menu` keeps one menu entry per application, in every session.**
  `steelbore-menu duplicate list` shows what is listed twice and why,
  `duplicate apply` keeps one of each and hides the rest, and `entry restore`
  brings an entry back (`duplicates`, `fix` and `undo` for short). `-E` browses
  the records, and colours come from the system theme. It hides an
  entry with an override in `~/.local/share/applications`, so it works for
  Nix and Flatpak entries too and deletes nothing. Entries that share only a
  name (GNOME's and KDE's System Monitor) wait for an
  `entry keep` or `duplicate allow`. A user
  service keeps the choices in place after updates and reports new duplicates.
- **OpenCode Dev, beside the stable OpenCode Desktop.** The blue Rune "OpenCode Dev"
  app is installed as `opencode-desktop-dev` with its own menu entry; the stable
  app is unchanged. The dev build is pinned by hand (constraint #65), because
  upstream publishes it only on its update feed.

- **F12 opens your browser, and Shift+F12 lets you pick which one.** The
  ThinkPad's star key (F12 without Fn) starts the saved browser in every
  session. Shift+F12 shows a list of every installed browser, Flatpaks
  included, so BrowserOS neo and Opera are there, with "System default"
  first; the choice is saved at once and opens, with no rebuild. A small
  Steelbore tool, `steelbore-browser` (`open`, `pick`, `set`, `list`,
  `status`, all with `--json`), does the work. Plain F12 (with Fn) still
  reaches the application, such as a browser's developer tools.
- **F11 opens the keyboard settings in every session.** The ThinkPad's
  keyboard key now opens GNOME Settings, KDE System Settings or COSMIC
  Settings on the Keyboard page. Under Niri, Margo and LeftWM it does
  nothing. It no longer cycles the keyboard backlight, which Fn+Space
  already does.

- **Super+Ctrl+T turns the touchpad off and on in every session.** A small
  Steelbore tool, `steelbore-touchpad-toggle` (`toggle`, `on`, `off`, `status
  --json`), switches the kernel's own input flag, so GNOME, Plasma, COSMIC,
  Niri, LeftWM and Margo all stop getting touchpad events at once, on
  Wayland and X11, and the TrackPoint keeps working. A notification says
  which way it went. It needs no sudo: a udev rule gives the `input`
  group write access to that one flag. GNOME's and Plasma's own touchpad
  settings keep showing the touchpad as on, and it is on again after a
  reboot.

- **COSMIC's panel has a Steelbore system monitor in place of Minimon.**
  CPU and RAM show with the same glyphs as the other bars and turn the
  warning colour at 75 % and the error colour at 90 %, which Minimon could
  not do; then come the download and upload rates. A click opens bottom
  or rustnet, as on the other bars. The colours follow COSMIC's dark and
  light themes. The Minimon Flatpak is no longer installed for new
  systems; an existing copy stays until removed.

- **COSMIC has a top-left hot corner.** Pushing the pointer into the
  top-left corner of any screen opens the workspace overview, and doing it
  again closes it, as in the other sessions. A small Steelbore daemon
  provides it (COSMIC has none), so the panel needs no Workspaces button.

- **`preflight`'s TUI has a help panel: press `?` or `F1`.** It lists the
  TUI's keys, the flags and environment of the current run, every flag
  with what it does (read from the same definitions as `--help`, so it
  stays complete), and what the task marks mean. `Esc`, `q` or `?` close
  it without stopping the run; only Ctrl+C stops the run from inside it.
  `--help` now groups its options under Rebuild, Updates, Maintenance and
  Output too.

- **Cyclorama (`cyc`, also `cyclorama` and `wallpaper`): one command for
  the wallpaper on every desktop.** `cyc set <image>` copies the image into
  `~/Pictures/Wallpapers/Steelbore`, makes it the login wallpaper of Niri,
  Margo and LeftWM (after the next rebuild), sets it on GNOME, Plasma and
  COSMIC, and shows it in the running session at once. Run bare at a
  terminal (or as `cyc deco`), it opens Deco-R, a picker with a preview of
  each image; `cyc get` shows what every desktop is set to. Niri, Margo and
  LeftWM now draw their login wallpaper with it, so LeftWM no longer needs
  feh for this. It was briefly called Wall-Y.

- **Plasma's KVitals monitor now colours high readings like the other
  bars.** CPU and memory turn the theme's warning colour at 75% and its
  error colour at 90%, and the battery at 30% and 15%, the same colours and
  limits as the Niri, Margo and LeftWM bar. Switching theme recolours them;
  the colours and limits are set by the rebuild, so KVitals' own colour page
  no longer keeps changes.

- **Clipboard history on Niri, Margo and LeftWM: Ringboard.** Super+Ctrl+V
  opens a searchable history of everything copied, floating over the
  windows, as it opens Clipboard Indicator on GNOME and Klipper on Plasma;
  `ringboard-tui` shows the same history in a terminal. The history is kept
  across sessions and reboots, and only these three sessions record into
  it: GNOME, Plasma and COSMIC keep their own clipboard managers.

- **`preflight --resume`, and a rebuild that waits for you only at the
  end.** Preflight now builds the system as you, then asks for the
  password once more right before the switch, which takes minutes. A
  prompt nobody answers no longer prompts twice and ends as a failed
  rebuild: the run stops with exit 4, keeps the built system safe from
  garbage collection, and `preflight --resume` switches it and commits the
  bumps the stopped run made. Before committing, Preflight also reloads the
  signing key when a switch has emptied the agent.

- **clipse, a clipboard history TUI.** `clipse` opens the history in the
  terminal on any Wayland session. It records only while `clipse -listen`
  runs, which nothing starts yet. wl-clipboard-rs was already installed.

- **The eww bars' clock opens Calinator, and the network rate opens
  rustnet.** On Niri, Margo and LeftWM, clicking the date and time opens
  Calinator, a terminal calendar that syncs with Google, Outlook, iCloud
  and CalDAV; clicking the download and upload rates opens rustnet, which
  lists each connection with the process behind it. rustnet gets the
  packet-capture rights it needs without running as root, and only for
  the wheel group.

- **GNU Guix beside Nix.** `guix build`, `guix shell` and `guix package`
  work, with Guix's own store in `/gnu`, for testing the Guix packages
  Spacecraft Software projects ship. The daemon starts on demand, and
  unused store items are collected weekly.

- **Switch the default browser without a rebuild: `app now browser
  brave`.** Like `theme now`, it takes effect at once, for links and
  files opened from then on in every session, and lasts until the next
  rebuild, which returns to `default-apps.nix`. It works for every role
  that opens files (browser, editor, file manager, image viewer);
  `app now off` undoes it, and `app set` + rebuild still makes a choice
  permanent. `$BROWSER` follows only the permanent choice.

- **The screensaver on GNOME, Plasma and COSMIC too.** After 4 minutes
  idle, Gantry's screensaver now shows on the desktop environments as on
  Niri and Margo, a minute before each desktop locks, and any key, click
  or mouse move ends it. It stays away while the screen is locked, while
  a video keeps the desktop awake, or while Caffeine is on. Not on Plasma
  under X11, which offers no idle signal to follow.

- **A screensaver on Niri, Margo and LeftWM, built on Gantry.** Gantry's
  own screensaver (the background effect, a big clock, the date and the
  art, in the active theme) now runs on the desktop too. Niri and Margo show
  it after 4 minutes idle in a fullscreen WezTerm and drop it on any key,
  click or mouse move; the lock still comes at 5 minutes. LeftWM locks with
  xsecurelock instead of i3lock, with the screensaver animating behind the
  password prompt (drawn by Alacritty, the one terminal that can draw inside
  the lock). Its password prompt takes the theme's colours and it unlocks by
  password only, as before.

- **GNOME's top bar in the palette's colours, like the eww bars.** The
  canvas behind it, the foreground for its text and a 2 px accent line
  along the bottom, from the active theme, so `theme set` moves it too.
  The banner extension carries the stylesheet; the bar stays clear in the
  overview and on the lock screen. It shows after a GNOME re-login.

- **A power button at the end of every bar.** The eww bars (Niri, Margo,
  LeftWM) end with a power glyph that offers lock, log out, suspend,
  restart and power off in rofi (`steelbore-power-menu`); Plasma's panel
  gains the Lock/Logout applet: lock, and the Leave screen. COSMIC's
  power applet and GNOME's system menu already sat in that place.

- **The emblem and banner open the app menu on every bar,** as Kickoff's
  does on Plasma: rofi on the eww bars, the app grid on GNOME and the App
  Library on COSMIC.

- **Every top bar shows the network rate again, beside cpu and ram.**
  GNOME's Resource Monitor and COSMIC's minimon get back the network
  readings the one-layout change switched off, and the Niri, Margo, LeftWM
  and Plasma bars gain one: download and upload, counted on the wired and
  wireless links only, so a VPN tunnel does not double the figure.

- **Every desktop's top bar now has the same layout.** The emblem and
  workspaces are on the left, the clock is in the centre, and on the right
  come cpu and ram, then the tray, the keyboard layout, the radio, audio and
  brightness indicators, and the battery last. The clock reads
  `2026-12-06 03:07:01` everywhere, and the layout reads `us` or `ar`. The
  Niri and Margo bar now shows its workspaces, and Plasma's panel takes the
  theme's colours instead of Breeze grey. On COSMIC the system monitor and
  phone applets move to the panel's right side and leave the dock. See
  docs/keybindings.md, *Bars*.

- **rqbit has a desktop app.** *rqbit desktop* sits beside the `rqbit` CLI
  in the application menu: the same BitTorrent client in its own window,
  with no browser tab to keep open. nixpkgs does not package it, so Bravais
  builds it from rqbit's source, pinned to a release; a new release is a
  one-word edit of the tag in `flake.nix`.

- **AdGuard's ad blocker, with a desktop app.** `adguard-cli` filters ads,
  trackers and malicious sites as a local proxy, and *AdGuard UI* in the
  application menu gives it a GTK window and a tray icon. AdGuard CLI needs
  an AdGuard licence (`adguard-cli activate`) after its trial. Neither is in
  nixpkgs, so each comes from its own flake input; a new release is an edit
  of its URL or tag in `flake.nix`. Their own update commands cannot replace
  a copy in the Nix store; update them with a rebuild instead.

- **Super+` toggles the drop-down terminal on COSMIC too.** The key opens
  the drop-down WezTerm, hides it when it has focus, and otherwise brings it
  to the workspace you are on, floating above the tiles, and focuses it.
  COSMIC lets no program place or size another window, so it appears where
  COSMIC puts floating windows rather than sliding from the top edge.

- **Long jobs survive a logout.** Your user's systemd now runs from boot to
  shutdown (lingering), so a job started with `systemd-run --user` keeps
  running when you log out, switch from GNOME to Plasma or COSMIC, or the
  desktop crashes. Until now ending the session stopped all of them. See the
  README, *Memory and long-running jobs*.

- **A drop-down terminal on Super+`.** The key slides a WezTerm window
  down from the top of the screen, the full width and half the height, and
  puts it away again; it keeps what you were doing in between. It works in
  GNOME, Plasma, Niri, LeftWM and Margo. F12 is left to applications, so
  browsers still open their developer tools with it. On GNOME, Alt+` still
  switches between an application's windows; Super+` no longer does.

- **`browser-cap`, to lift the browsers' memory cap when you need to.**
  `browser-cap off` lifts it until reboot, `browser-cap on` puts it back
  at once, and `browser-cap status` shows the cap in force and what the
  browsers use. No root and no rebuild, and any setting of your own for the
  browsers' group is left alone. See the README, *Memory and long-running jobs*.

- **Browsers can no longer starve the rest of the machine.** Chrome, Edge,
  Opera and Brave (the Flatpaks) now run in one shared group capped at 60%
  of RAM and half the swap; past half the RAM they are slowed and trimmed
  first. When they reach the cap, one tab crashes instead of something
  else being killed, and the browser stays open: until now one killed
  process closed every Chrome window. earlyoom also kills browser processes before anything
  but a build, and spares a fuzzer named `fuzz-<project>`. Takes effect for
  each browser the next time it starts.

- **A tray, clipboard history and workspace buttons on GNOME.** AppIndicator
  Support gives GNOME the system tray the other sessions have (nm-applet and
  many Flatpak apps show their icons again), Clipboard Indicator keeps a
  clipboard history on Super+Ctrl+V as Plasma does, and Space Bar shows
  numbered workspace buttons in the top bar. All three are enabled for you.

- **The Steelbore OS banner on COSMIC's panel.** A small built-in panel
  applet shows the Steelbore OS logo and `STEELBORE OS :: BRAVAIS`, the same
  identity banner the eww bars open with, and is placed first on the top
  panel automatically from the next login (or after `pkill cosmic-panel`).
  Your other applets stay where they are; removing it in Settings lasts
  until the next rebuild.

- **Checkers for exFAT and NTFS drives.** `fsck.exfat` (exfatprogs) is
  installed, and for NTFS `ntfsfix` (ntfs3g) on the stable channel or a full
  `fsck.ntfs` (ntfsprogs-plus) on unstable, so a USB drive left dirty by an
  unclean unplug can be repaired on the spot from a root shell. Drives still
  mount with the kernel's own drivers.

- **The Steelbore OS banner in GNOME's top bar.** A small built-in
  extension shows the Steelbore OS logo and `STEELBORE OS :: BRAVAIS` right
  of Activities, the same identity banner the eww bars open with. It is
  enabled on activation alongside your own extensions; turning it off in
  Extension Manager lasts until the next rebuild.

- **The Steelbore OS banner on Plasma's panel.** The application-launcher
  button now shows the Steelbore OS logo and `STEELBORE OS :: BRAVAIS`, the
  same identity banner the Niri, Margo and LeftWM bars open with. Both come
  from `lib/identity.nix`; it appears after the next Plasma shell restart or
  login.

- **One set of app-menu, audio and Bluetooth keys in every session.**
  Super+A opens the app menu everywhere, as it already did on GNOME and
  COSMIC: Kickoff on Plasma, rofi on Niri, LeftWM and Margo. Super+Ctrl+A
  opens wiremix and Super+Ctrl+B bluetui, both in WezTerm; under Niri
  they move there from Super+A and Super+B. Super+Shift+A and
  Super+Shift+B open pavucontrol and overskride under the WMs (new on
  LeftWM), and GNOME's, Plasma's and COSMIC's own sound and Bluetooth
  settings. On Plasma, KWin's "Activate Window Demanding Attention" gives
  up Meta+Ctrl+A, and the Meta+A / Meta+Shift+A activity keys set by hand
  are cleared.
- **Touchpad swipes on Plasma X11, LeftWM and COSMIC, from Escape Pod.**
  KWin's gestures exist only in its Wayland session and LeftWM has none, so
  three- and four-finger swipes did nothing there; COSMIC lacked the
  three-finger one. The Escape Pod service that maps the side buttons now
  reads the touchpad (read-only, never grabbed) and sends the workspace
  keys, Super+W (overview) for a swipe up and Super+G (Plasma's Grid View)
  for a four-finger swipe down. It picks a configuration per session, so a
  desktop with gestures of its own never acts on a swipe twice. LeftWM's
  Mod+W opens the skippy-xd overview.
- **Touchpad gestures line up across Plasma and Margo.** Plasma gets
  GNOME's 3-finger swipe up for Overview through a small KWin script, and
  Margo gets Overview on 3-finger up and 4-finger up/down. Plasma already
  switches workspaces on 3- and 4-finger left/right swipes. The scheme, and
  where Niri and COSMIC differ, is tabled in `docs/keybindings.md`.
- **A trademark policy (`TRADEMARKS.md`), as Gantry has.** It says how the
  Steelbore, Steelbore OS, Bravais and Spacecraft Software names and the
  Steelbore logo may be used. The logo art stays CC-BY-SA-4.0 and the policy
  carries the same licence.
- **Preflight shows its progress in the terminal tab and copies with `y`.**
  On terminals known to handle it (Windows Terminal, Ghostty, foot, Rio,
  VS Code, iTerm2 3.6+, kitty 0.39+, WezTerm builds from 2025-02-10), the
  overall gauge appears in the tab or taskbar via OSC 9;4, paused while a
  password or fingerprint prompt waits. In `--tui`, the kitty keyboard
  protocol makes `Esc` exact, and `y` copies the selected task or the log
  with OSC 52. Nothing is sent to an agent, CI, a pipe or the Linux console,
  and every mode is undone on exit, panic and SIGINT/SIGTERM/SIGHUP.
  `--term-protocols` / `SPACECRAFT_TERM_PROTOCOLS` force each one on or off.
- **WezTerm has the kitty keyboard protocol on** (`enable_kitty_keyboard`, off
  by default upstream), in both the system and the user config, so Preflight's
  `--tui` and Construct's explore view get exact `Esc` and modifier keys.
  Programs that do not ask for it still receive ordinary keys.
- **`bravais-cli rewrite --copy` and `suggest --copy`** put the result on the
  clipboard with OSC 52, which works over SSH and through tmux.
- **The GNOME Shell browser extension works in Chrome, Brave, Edge, Opera and
  BrowserOS.** Upstream `gnome-browser-connector` only writes `/etc/opt/chrome`
  and `/etc/chromium` on the host, which the Flatpak browsers and BrowserOS do
  not read and cannot run across the sandbox boundary. Home Manager now writes
  their native-messaging manifests (`org.gnome.browser_connector` and
  `org.gnome.chrome_gnome_shell`) and a Flatpak relay that hands stdio to the
  new D-Bus-activated `org.gnome.BrowserConnector.FlatpakIntegrator` service on
  the host, matching the KDE Plasma Browser Integration path.
- **CI checks Nix formatting.** A `nixfmt` flake check, built by a new
  workflow, fails when a tracked `.nix` file is not as `nix fmt` leaves it.
  The seven files that still failed it are formatted.

### Changed

- **The skill catalogue and the theme files move to their latest releases.**
  The agents get the current Construct skills (the coding orchestrator now
  knows when it runs in a web chat, and the Steelbore Standard and CLI
  skills are current), the `construct` command gains Standard §11.6 theme
  selection (`--theme`, `theme.toml`, high-contrast and colour-blind-safe
  variants), and the palette file and the Theme repository now carry the
  light palettes and the colour-blind-safe siblings.

- **The desktop theme is Hanzo Steel.** `theme.nix` names
  `steelbore-hanzosteel` in place of BlackPinkPanther, so every session,
  the boot splash and the Gantry login screen draw in it.

- **Margo and LeftWM tile like COSMIC.** The first window fills the
  workspace, the second takes half, the third splits that half, and so on
  (dwindle), in place of Margo's scrolling columns and LeftWM's
  main-and-stack. The other layouts stay a key away. Margo's thumb
  buttons now switch workspaces, as on COSMIC and LeftWM. GNOME and
  Plasma follow in their own changes; Niri keeps scrolling.

- **Plasma tiles like COSMIC.** Krohnkite's Spiral layout replaces
  Karousel's scrolling columns: the first window fills the screen and
  each new one splits the newest. Meta+T returns to it, Meta+Shift+T is
  master-stack, Meta+M monocle and Meta+Ctrl+Space cycles the layouts.
  The thumb buttons switch desktops, and a window that opens maximized
  joins the tiling again. Karousel stays installed, switched off.

- **GNOME tiles like COSMIC.** Pop Shell replaces PaperWM: every new
  window splits the focused one, with the shared gaps and a focus border
  in the theme's colour. Its keys follow the shared scheme (Super+V
  float, Super+R rotate, Super+Shift+Return resize mode). GNOME's own
  three-finger workspace swipe is back, and the thumb buttons switch
  workspaces. PaperWM stays installed, switched off.

- **COSMIC's panel matches the other bars.** minimon shows CPU and RAM
  as an icon and a percentage, then the network's download and upload
  rates, left to right, in place of rings and a chart. The Launcher, App
  Library and Workspaces buttons are gone from the panel; the Steelbore OS
  banner, which opens the App Library, and the workspace list stay.
  minimon has no thresholds, so its values do not change colour.

- **GNOME's Resource Monitor matches the other bars.** Disk activity and
  disk space are off, and CPU and RAM (with swap and the GPU, if switched
  on) turn the palette's `warning` colour from 75% and `error` from 90%,
  the thresholds of the eww bars and Plasma's KVitals.

- **`preflight --help` shows every flag in its examples.** The EXAMPLES
  block now covers each option, grouped into rebuild, updates, maintenance,
  output and subcommands, with every alias (the `--upgrade-*` spellings and
  the `--format` equivalents of `--tui`, `--cli` and `--json`). ENVIRONMENT
  also names `SPACECRAFT_A11Y`, `SPACECRAFT_TERM_PROTOCOLS`, `NO_COLOR` and
  the agent variables. A test fails if a flag is ever missing from it.

- **PaperWM shows no focus-mode or open-position icon in GNOME's top
  bar.** Both are switched off in its settings, as the bars in the other
  sessions show neither.

- **`preflight` keeps the laptop awake while it rebuilds.** From
  authentication until the switch is over, it holds a logind lock that refuses
  suspend and holds off the lid switch, so closing the lid or an idle suspend
  no longer freezes a build mid-download or an activation half-way; a lid shut
  during the run suspends the laptop once the run is done. The screen still
  locks, and following the Flatpak update afterwards does not hold the lock.

- **Super+W opens the window overview in every session, and on GNOME
  the top-left hot corner does too.** Plasma, COSMIC and LeftWM already
  used Super+W; GNOME, Niri (beside Mod+O) and Margo now do, and Margo's
  window-group toggle moved to Super+Ctrl+W. GNOME's hot corner had
  followed the Super key to the app grid; Super and the Activities button
  still open the grid. Margo's swipe-up and four-finger swipe-down
  gestures open the overview too now: they named an action Margo does not
  know (`toggleoverview`, from its own outdated example; it is
  `toggle_overview`), so they did nothing.

- **Chrome, Brave and Edge now come from nixpkgs instead of Flathub;
  Opera stays a Flatpak.** nixpkgs ships each vendor's own build, so
  nothing is compiled here. Natively the three follow the Qt theme on
  Plasma, which a Flatpak cannot. They also reach Plasma Browser
  Integration, the GNOME Shell connector and Bitwarden's fingerprint
  unlock without the sandbox relays. They save passwords to the keyring as
  before and stay under the shared browser memory cap. Edge in nixpkgs can
  trail Microsoft's release by a version. `edge` joins the `browser` role.

- **BrowserOS neo can follow the Qt theme.** Settings → Appearance →
  Mode → Qt now draws its menus and dialogs with the desktop's Qt style;
  before, BrowserOS had no Qt libraries and the option changed nothing.
  GTK mode already worked; Qt mode cannot work in the Opera Flatpak,
  whose sandbox has no Qt.

- **The mouse thumb buttons move between columns in every scrolling
  desktop.** On GNOME, Plasma and Margo they switched workspaces; now, as
  on Niri, back goes one column right and forward one column left, so the
  windows that scrolled off screen are one click away. COSMIC and LeftWM,
  which have no column strip, still switch workspaces with them.

- **BrowserOS neo finds the Plasma, GNOME and Bitwarden desktop hosts
  again.** Neo keeps its profile in `~/.config/browser-claw`, but the
  host files were still written to the old BrowserOS folder, which neo
  never reads, so Plasma Browser Integration, GNOME Shell integration and
  Bitwarden's biometric unlock could not reach the desktop.

- **On Plasma, every new window opens as a half-screen column**, as on
  Niri, GNOME and Margo. Karousel kept each window's own size, so a browser
  that opened maximized became a column as wide as the screen and pushed
  the others out of view. Super+R and Super+Minus / Super+Equal still
  resize it.

- **On Plasma, an app that restores its saved window size no longer takes
  the whole screen.** OpenCode Rune (and other Electron apps) put their
  last size back a moment after opening, after the new column had been
  set to half the screen; Karousel took that size, and the window beside
  it scrolled out of view. For three seconds after a window opens, the
  first size change the app makes is put back to half the screen. Dragging
  the edge is never undone; a Super+Equal or Super+Minus pressed in those
  three seconds may be, once.

- **LeftWM's gaps are really 8 px now.** LeftWM puts its margin around
  every window, so two 8 px margins made 16 px between windows and at the
  screen edge. The gap and the new-column width are now set once for
  every desktop.

- **Every tiling desktop now scrolls, like Niri.** Plasma tiles with
  Karousel instead of Krohnkite: windows are columns on a strip that
  scrolls sideways, with Niri's keys (Super+arrows focus, Super+Shift+arrows
  move, Super+[ / Super+] pull a window into or out of a column, Super+R
  cycles a third, half and two thirds of the screen, Super+Minus /
  Super+Equal change the width; screen zoom moves to Super+Ctrl+Minus /
  Super+Ctrl+Equal). Margo opens in its scroller layout, new columns half
  the screen wide; Super+T and Super+M still switch to master-stack and
  monocle. LeftWM and COSMIC have no scrolling mode and keep theirs.

- **Gaps are 8 px everywhere.** Margo's were 10 and COSMIC had none at the
  screen edge; Niri, GNOME, Plasma, LeftWM and COSMIC now match.

- **Plasma's open-maximize reverter is now `steelbore-plasma-unmax`**, the
  name it shows under System Settings → KWin Scripts, matching
  `steelbore-niri-unmax` and `steelbore-cosmic-unmax`. Behaviour is
  unchanged.

- **Engram bumped again; its package now brings its own SQLite.** The
  workaround that added SQLite to Engram's build in Bravais is gone, since
  Engram's own package supplies it.

- **Engram bumped: it now captures Antigravity sessions run inside Orca.**
  `engram ingest --harness antigravity` also reads the per-session roots
  Orca keeps under `~/.config/orca/agy-sessions/`, so a session started
  from an Orca workspace is found instead of `sessions: []`.

- **BrowserOS is the default browser.** Links, HTML files and `$BROWSER`
  now open BrowserOS instead of Chrome; `app set browser chrome` switches
  back.

- **Dependencies bumped (2026-12-12).** Flake inputs: both nixpkgs
  channels, both Home Manager channels, `construct` (with the
  `.github/skills/` copy re-synced) and `pathfinder`, whose version now
  names the jq release it matches. Vendored pins: Claude Desktop, Codex
  Desktop, Grok Build and Ollama.

- **Dependencies bumped (2026-12-11).** Flake inputs `calinator` and
  `pathfinder`. Vendored pins: Artcraft's bundles, Claude Desktop, Codex
  Desktop, Goose Desktop, Grok Build and Obscura. Grok Build's menu entries
  now launch it whatever its Electron binary is called: the new release
  went back from `grokbuild` to `cursor`, which broke the old rewrite.

- **The vendored-binary updater is written in Rust.** `nix run
  .#update-vendored -- [--check] [--keep-failed] [package]` replaces
  `nu pkgs/update-vendored.nu`, with the same thirteen packages and
  behaviour, plus `--json` output; `preflight --update-vendored` runs it
  and hands it your GitHub token, so a full run no longer leans on the
  anonymous API limit.

- **A rebuild survives a flaky download.** Preflight's system build keeps
  going past a failure, and when the only failures are downloads it retries
  them, up to three times. Garbage collection now runs after a successful
  switch, not before the build, and the sources the system was built from
  (about 1 GB) are kept, so nothing already downloaded is fetched again. A
  pinned-download update whose test build fails is undone instead of being
  left to fail the rebuild.

- **The "STEELBORE OS" banner is set in Black Ops One on every bar.** The
  stencil typeface now draws the banner on Plasma, GNOME, COSMIC and the
  Niri, Margo and LeftWM bars; every other font is unchanged. On Plasma the
  banner is a small widget right after the app-menu emblem, since the menu
  button's own label cannot change font; it follows a light or dark colour
  scheme, and a click opens the app menu as before.

- **Plasma's cpu, ram and network monitors use the eww bars' icons.**
  KVitals now shows the same chip, memory-stick and download/upload icons
  as the Niri, Margo and LeftWM bars, in the same order, and drops the
  extra network icon it put before the download and upload rates. The
  glyphs are defined once and shared by all the bars. KVitals is installed
  from the KDE store, so an update from there brings its own icons back
  until the next rebuild.

- **Focus follows the pointer on Plasma and COSMIC too.** A window takes
  focus as soon as the pointer enters it, without being raised, and keeps
  it while the pointer is over the desktop, as GNOME, Margo and LeftWM
  already did. A click still raises the window. On COSMIC a floating
  window also comes to the front when it takes focus.

- **COSMIC's clipboard history sits beside the tray.** The clipboard
  manager applet moves from the left of the top panel to just after the
  tray, where GNOME's Clipboard Indicator and Plasma's Klipper are, and it
  is added there if the panel has a tray but no clipboard applet.

- **Dependencies bumped (2026-12-10).** Flake inputs: both nixpkgs
  channels, both Home Manager channels, `construct` (with the
  `.github/skills/` copy re-synced), `calinator`, `engram`, `pathfinder`
  and `vacuum`. Vendored pins: Artcraft's bundles, Claude Desktop,
  CodeRabbit CLI, Codex Desktop, GitHub Copilot app, Grok Build and
  OpenCode Desktop.

- **The boot and shutdown splash follows the theme.** Fairing drew
  Steelbore Modern whatever `theme set` chose, because the boot image
  cannot see the system's theme setting. It now gets the active theme
  (or its high-contrast version) whenever Fairing knows it; a local
  theme keeps Fairing's default. Gantry, the login screen, already
  followed the theme.

- **Every bar reads "STEELBORE OS".** The title beside the logo drops
  the edition on the Niri, Margo and LeftWM bars, Plasma's launcher
  button, GNOME's top bar and COSMIC's panel. The login greeting and the
  `steelbore` shell banner keep the full "STEELBORE OS :: BRAVAIS".

- **New wallpaper on Niri, Margo and LeftWM.** The three sessions now
  read their wallpaper from one place, `lib/wallpaper.nix`, so changing
  it is a single edit.

- **Cursor is now Grok Build, at its latest release.** Cursor renamed its
  editor; the menu entry reads Grok Build and the command is `grok-build`,
  with `cursor` kept as a second name. It is the official package run in
  the same kind of FHS environment as before, so extensions' downloaded
  tools keep working, and the existing settings and extensions carry over.
  `update-vendored.nu grok-build` bumps it.

- **Goose Desktop updated** to upstream's latest release, still as the
  repackaged `.deb`. Its Flatpak was tried and left out: inside the
  sandbox it could not share the goose CLI's settings and sessions, or
  reach the system's tools.

- **Dependencies bumped (2026-12-08).** Flake input `gantry`, for its new
  `gantry saver run` command (the screensaver on its own) and its fix for
  a screensaver left spinning when its terminal closes.

- **GNOME focuses the window under the pointer**, as Margo and LeftWM
  do: hovering a window focuses it at once, without raising it, and the
  setting is now part of the configuration rather than a manual one.

- **COSMIC stays in the theme's own light or dark mode.** It switched to
  the light reading by time of day, so BlackPinkPanther's black canvas
  showed only at night; each rebuild now sets dark or light from the
  active palette, as GNOME and Plasma do. The toggle in COSMIC Settings
  still works until the next rebuild.

- **COSMIC's dark theme takes the palette's accent colour.** It used the
  text colour, which was amber under Steelbore Modern but white under
  BlackPinkPanther; it is now pink there, and Modern's accent elsewhere.

- **The desktop theme is BlackPinkPanther.** `theme.nix` names
  `steelbore-blackpinkpanther` in place of Steelbore Modern.

- **The ThinkPad loads the Intel graphics driver in the initrd.** With
  Fairing as the splash, i915 now loads before the first frame instead
  of 5.9 s into stage 2, where it took the screen from simpledrm and
  blanked it for about 0.3 s. The first frame comes about 0.25 s later
  and the initrd grows by about 6 MiB; Plymouth still keeps i915 out.

- **Dependencies bumped (2026-12-07).** Flake inputs: `construct` and
  `theme` (together, with the `.github/skills/` copy re-synced),
  `fairing`, `home-manager-unstable` and `pathfinder`. Vendored pins:
  Artcraft's bundles, Claude Desktop, CodeRabbit CLI, Codex Desktop,
  GitHub Copilot app, Ollama and OpenCode Desktop. A later bump the
  same day moved `escapepod` and `home-manager-unstable` again.

- **Even spacing on the eww bars.** Every icon now sits the same small
  gap from its value (cpu, ram, network, battery included) and every item
  is the same distance from the next, so the battery no longer stands
  apart from the backlight and the network arrows no longer touch their
  digits. The network rate uses the download-network and upload-network
  icons. Both eww bars match.

- **The stable channel is now NixOS 26.11 (Aldebaran).** `nixpkgs` follows
  `nixos-26.11` and Home Manager `release-26.11`; GNOME moves to 51, with
  PaperWM 51 already in place. The AWS CLI is now v2 (v1 is deprecated), and
  Nushell keeps not loading Home Manager's session variables, which 26.11
  would otherwise switch on. Both `stateVersion`s stay at 26.05.

- **GNOME keeps PaperWM tiling on NixOS 26.11.** 26.11 ships GNOME 51,
  and the PaperWM build nixpkgs carries stops at GNOME 50, so GNOME there
  would have fallen back to O-Tiling, without the Niri-style layout and
  keys. PaperWM 51 is now built from its GitHub release, so the scrolling
  strip works the same on 26.05 and 26.11. The CPU and RAM figures on
  GNOME's bar (Resource Monitor) come from their GitHub release for the
  same reason. Both pick up a new release by an edit of the tag in
  `flake.nix`.

- **PaperWM behaves more like Niri, and GNOME takes the palette's accent.**
  Focus scrolls only as far as needed (Niri's behaviour, not Margo's
  always-centre), new windows open half the screen wide, Super+Shift+R
  cycles ⅓ / ½ / ⅔ heights, and the focused window's border is the
  palette's focus colour, as on Margo. Workspaces sit on the palette's
  background instead of PaperWM's own tints, its workspace indicator and
  window-position bar are off, and GNOME's accent follows the palette
  (orange on Steelbore Modern).

- **`RUSTFLAGS` no longer forces `opt-level=3`.** The session's Rust flags
  (`modules/platform/x86-64.nix`) keep `target-cpu` and the mold link
  arguments, so each Cargo profile's own optimisation level applies again —
  `cargo build` dev builds stop compiling as if for release.

- **Dependencies bumped.** Flake inputs: both nixpkgs channels (unstable
  moves onto NixOS 27.05), both Home Manager channels, Gantry, Branding and
  Pathfinder. Vendored pins: Artcraft, Chrome Remote Desktop, Claude Desktop,
  Codex Desktop, GitHub Copilot, Goose Desktop, Obscura, Ollama and OpenCode
  Desktop. NixOS 27.05 gets its Steelbore OS codename, **Betelgeuse**.

- **BrowserOS moves to BrowserOS neo**, upstream's continuation of the browser, and CodeRabbit CLI is bumped (`modules/packages/browsers.nix`, `pkgs/coderabbit-cli/package.nix`).
  Neo keeps its profile in its own directory (its binary names
  `browser-claw`, not `browser-os`), so it opens with no bookmarks,
  sessions or settings; the old profile stays untouched in
  `~/.config/browser-os`. To carry it over, close BrowserOS and copy that
  directory to `~/.config/browser-claw` before neo's first launch.

- **GNOME tiles like Niri, with PaperWM.** Windows sit on a scrolling strip
  of columns, with Niri's gaps, focus-ring colour and column widths, and the
  shared keys: Super+F fullscreen, Super+Shift+F full-width column, Super+V
  floating, Super+arrows / Super+Alt+H/J/K/L focus, Super+Shift+arrows /
  H/J/K/L move, Super+R widths; GNOME keeps its own workspace keys,
  Alt+Tab switcher and Super+Home/End. O-Tiling stays installed but is
  switched off — except on the unstable channel's GNOME 51, which PaperWM
  does not support yet, where O-Tiling tiles instead.

- **GNOME tiles with O-Tiling, installed by Bravais.** It replaces Forge,
  which no longer loads on GNOME 50. If you installed O-Tiling yourself,
  remove that copy (`gnome-extensions uninstall o-tiling@oliwebd.github.com`)
  or it keeps shadowing the system one.

- **`pathfinder` bumped to its 0.2.0 release** (from `ffe2180`, already
  0.2.0's in-process engine): the math builtins now compute as jq 1.8.1's
  glibc libm does, to the last bit; an update of several paths deletes as
  jq does and no longer holds every round in memory; a regex gives up at
  Oniguruma's retry limit where jq does; number literals keep jq's
  decNumber limits; and text that is not UTF-8 is repaired as jq repairs
  it. This is the build Pathfinder's 24 h engine fuzz run passed. Its
  remaining differences from jq are listed in its `doc/DIVERGENCES.md`.
- **`construct` bumped so Antigravity reviews default to Gemini 4 Hydrogen.**
  The `spacecraft-coding-orchestrator` skill now sends routine reviews to
  `gemini-4-hydrogen-medium` and keeps Gemini 4 Carbon for security-relevant
  or thorough reviews. Its review prompt tells the model not to call tools,
  and a run with denied actions, an empty response or no structured output
  now counts as failed. Only the `construct` input moved; `.github/skills/`
  is unchanged.
- **`construct` bumped for the Antigravity review path.** The
  `spacecraft-coding-orchestrator` skill can now send a diff to Antigravity
  (`agy`) for a read-only review, and its Antigravity reference lists which
  current models suit coding, routine review and security review. Only the
  `construct` input moved; `.github/skills/` is unchanged.
- **Rebuild flags take `upgrade` as well as `update`.** `preflight --full-upgrade` (and `--upgrade-all`) works like `--full-update`, `--upgrade-vendored`, `--upgrade-ai-tools`, `--upgrade-appimages` and `--upgrade-flatpaks` like their `--update-*` flags, and `--no-upgrade` like `--no-update`. `rebuild-classic` (Nushell and POSIX) takes `--no-upgrade` and `--upgrade-all`.
- **The Steelbore OS logo now comes from the Branding repository.** The
  emblem (os-release logo, About pages, icons), the emblem-and-wordmark
  (KDE Info Center) and the Plasma splash logo are read from
  Spacecraft-Software/Branding, a new non-flake `branding` input, instead of
  copies in `assets/brand/`, which is gone. All of them are the current
  emblem, without the thin inner ring around the screw, so every surface shows
  the same logo as the login screen. A future logo change
  arrives with `nix flake update branding`.
- **Dependencies bumped again (2026-11-19):** `nixpkgs`, `nixpkgs-unstable`,
  `home-manager`, `home-manager-unstable` and `gantry` in `flake.lock`. The
  Gantry move redraws the login-screen Steelbore logo from the current emblem,
  which drops the thin inner ring around the screw.
- **Gantry bumped for the login-screen logo fix.** The greeter now draws any
  block glyph the console font lacks, so the Steelbore logo no longer shows
  `#` stand-ins, and the logo is rebuilt from the plain emblem.
- **Preflight's TUI shows its task list on the right** of the output pane on
  wide terminals (90 columns or more); narrower ones still stack it above.
- **cosmic-comp is no longer patched**, so it comes from the binary cache
  again instead of a 22-minute source build; Escape Pod supplies COSMIC's
  three-finger workspace swipe. The `escapepod` input moves to the release
  with touchpad gestures.
- **Dependencies bumped again (2026-11-16):** `nixpkgs`, `nixpkgs-unstable`
  and `home-manager-unstable` in `flake.lock`, and the vendored pins for
  AdGuard VPN CLI, Claude Desktop, Codex Desktop, Goose Desktop, Obscura,
  Ollama and OpenCode Desktop (each in its `pkgs/<name>/package.nix`).
- **Dependencies bumped:** `nixpkgs`, `nixpkgs-unstable`, `home-manager`,
  `home-manager-unstable` and `gantry` in `flake.lock`, and the vendored
  Claude Desktop pin (`pkgs/claude-desktop/package.nix`).
- **More of the tiling WMs' keys work on GNOME, Plasma and COSMIC.**
  Super+Shift+E opens the logout screen (Ctrl+Alt+Del and COSMIC's
  Super+Shift+Escape still work), Super+Shift+U runs the keyring rescue,
  and Super+Shift+/ opens the desktop's keyboard-shortcut settings where
  the WMs show their cheat-sheet. On Plasma, Krohnkite also takes Super+V
  (toggle floating; Klipper's clipboard popup moves to Meta+Ctrl+V),
  Super+Alt+H/J/K/L (focus), Super+Shift+arrows (move) and
  Super+Ctrl+Space (next layout). `docs/keybindings.md` has the table.
- **Preflight opens its full-screen TUI by default at a terminal.** A
  rebuild run by a person at an interactive terminal now shows the task
  checklist, gauge and live output without `--tui`; `--cli` (or
  `--format human`) keeps the line output with the bottom status bar.
  Agents, CI, pipes and accessible mode get exactly the output they got
  before, and the subcommands never open the TUI. When the TUI closes it
  leaves a one-line-per-step summary in the scrollback, plus the last 40
  log lines when a step failed, which used to vanish with the alternate
  screen. The whole output of a TUI run is written as it happens to
  `~/.local/state/preflight-last-run.log`, and the summary ends with its
  path.

### Removed

- **`preflight --update-ai-tools` no longer updates cursor-agent**, which
  is no longer installed. Grok Build (the former Cursor editor) and Grok's
  own tools are unchanged.

- **Plasma X11.** Plasma 6.8, in NixOS 26.11, ships only the Wayland
  session and nixpkgs dropped KWin's X11 build, so the greeter entry
  could no longer start. The `start-plasma-x11` launcher and its session
  entries are gone; Plasma runs on Wayland, and LeftWM is the one X11
  session. Escape Pod's all-swipes setup now serves LeftWM alone.

- **Six GNOME extensions that cannot load on GNOME 50**: Forge, Launcher,
  Open Bar, Wayland or X11, Window Gestures and Window title is back. Each
  declares GNOME 49 at most, so GNOME refused them and Extension Manager
  flagged them with an error. Forge's key overrides went with it.

### Fixed

- **Vacuum no longer offers to delete Construct's Android skill pages.**
  Its build-output cleaner took the `references/android/build/` folder in
  Google's vendored Android skills for build output, and removing it
  broke that skill's links. Vacuum now skips Construct's `android-skills`
  folder entirely, from its next update on.

- **GSConnect's browser extension reaches the phone from Chrome and Brave
  again.** GSConnect, installed for the whole system, deletes its own
  connector from the Chrome and Brave profile folders each time it
  starts, so the extension showed a red badge there. Those two browsers
  now read the connector from the system folders they also search, which
  GSConnect leaves alone. Edge and BrowserOS keep theirs.

- **The Gantry login screen is sharp again.** When the text console took
  over the screen just before greetd started, the boot set the larger
  Terminus 24 console font on the login VT, and Gantry drew on a coarse
  160x45 grid. The console font now waits whenever greetd is about to
  start, so Gantry keeps its fine 240x67 grid.

- **The COSMIC lock screen takes a fingerprint after a suspend.** The
  reader loses power in S3, so the scan the lock screen started before
  the suspend failed on resume and fell through to the password. A
  reader error now gets one more fingerprint attempt; a finger that does
  not match still reaches the password as before.

- **COSMIC's Bluetooth applet no longer shows Bluetooth as off after a
  suspend.** The ThinkPad's adapter returns from resume as a new
  controller, which the applet did not follow; a small watcher restarts
  the applet when bluez announces an adapter.

- **GSConnect's browser extension works in Chrome, Brave and Edge.**
  GSConnect installed system-wide never wrote its native-messaging
  manifest; Bravais now ships it on GNOME.

- **`preflight`'s TUI comes back whole after a password prompt.** After
  the authorization before the switch (or any `sudo` / `gitway-add` prompt),
  the TUI redrew only what changed, so borders, finished tasks and parts of
  the status line went missing until something forced a repaint. It now
  repaints the whole screen every time it returns from a prompt.

- **On Plasma, a window that opens maximized now joins the tiles every
  time.** A browser opened beside other windows could be un-maximized but
  left out of the layout, at its old size, until maximized and restored by
  hand. The un-maximize now waits until the tiler has seen the new window.

- **On Plasma, no stray `.directory` icon above your windows.** "Show in
  folder" started COSMIC Files' helper, which also draws COSMIC's desktop
  icons; inside Plasma they sat on top of every window and showed the
  hidden file Plasma keeps in `~/Desktop`. Under Plasma, "Show in folder"
  now opens Dolphin and under GNOME Nautilus, each desktop's own file
  manager; COSMIC, Niri, Margo and LeftWM keep COSMIC Files.

- **On Plasma, popups that open maximized now join the tiling layout.**
  A browser popup such as BrowserOS's Google sign-in window opened
  maximized, was restored a moment later, and then stayed at its small
  restore size floating over the tiles: the tiler never heard about the
  restore. Such windows are now restored in a way the tiler notices, so
  they tile like any other window. A window alone on its desktop still
  fills the screen; that window is tiled, not maximized.

- **Orca shows `orca-ide` as registered for other terminals.** Orca could
  never register its command-line tool itself here (it cannot unpack its
  AppImage under NixOS's AppImage runner), so Bravais linked it by hand, and
  Orca's settings kept calling that link stale. The link now sits exactly
  where Orca's own registration would put it, and is renewed by itself
  after Orca updates.

- **Bitwarden unlocks with your fingerprint in Chrome, Edge, Brave, Opera
  and BrowserOS.** The browser extension's "Unlock with biometrics" goes
  through the Bitwarden desktop app, and in the Flatpak browsers the small
  helper connecting the two could not start, so the option never worked
  there. It now runs in all four Flatpak browsers, and Brave, Opera and
  BrowserOS, which the desktop app does not set up itself, get it too.
  Turn on "Unlock with biometrics" in each extension's settings and confirm
  the matching fingerprint phrase in the desktop app.

- **Windows no longer open maximized on Plasma and GNOME.** Browsers and
  Electron apps remember being maximized and ask for it again on every new
  window; under Plasma's tiling that window covered the screen instead of
  taking its place in the layout. A small KWin script now restores a window
  that maximizes itself in its first three seconds, as Niri and COSMIC
  already did; maximizing it yourself later still works. GNOME's
  `auto-maximize`, which maximizes any window that opens nearly
  screen-sized, is off.

- **The Steelbore emblem shows on a light Plasma panel.** The emblem on
  the app-menu button was drawn in the theme's pale text colour, so it all
  but disappeared when Plasma was switched to a light colour scheme. It now
  takes the colour scheme's own text colour, dark on a light panel and light
  on a dark one. The Application Dashboard button shows the Steelbore emblem
  too, in place of the KDE logo.

- **Plasma no longer signs you out of browsers and apps.** KWallet was
  answering for the system's password store on Plasma, so browsers and
  Electron apps looked for their saved keys in the wrong place and showed
  you signed out, even after the wallet was unlocked; signing in on Plasma
  then signed you out on the other desktops. The login keyring now serves
  every session, KWallet keeps serving KDE's own apps, and anything you
  signed into on Plasma needs one more sign-in.

- **Plasma's drop-down terminal drops down again.** Super+` opened it as
  an ordinary tiled window, half the screen wide: the Krohnkite tiling
  script stopped reading the setting that kept its hands off it. It now
  uses Krohnkite's current one, so the terminal again covers the top half
  of the screen, above other windows.

- **Super+` works again on COSMIC and Plasma after a Niri session.**
  Niri leaves `NIRI_SOCKET` in the systemd user environment after it
  exits, so the drop-down terminal (and the bar's layout and workspace
  helpers) took the Niri path in the next session and failed on a dead
  socket. They now check that the socket exists.

- **Margo's grouped-window tabs show which one is active.** Inactive
  tabs now use the theme's panel fill instead of its border colour, which
  under BlackPinkPanther, Hanzo Steel, Magnetar, Tokyo Night and NavyWhite
  looked nearly the same as the active tab's focus colour.

- **Margo shows clearly which window has focus.** Only the focused
  window now gets a coloured border, in the theme's focus colour, as on
  LeftWM and Niri; the others' borders blend into the background. Under
  themes whose two border colours are close (BlackPinkPanther's are both
  pink), every window looked framed alike.

- **Notifications on Niri, Margo and LeftWM look as themed.** dunst never
  read the Steelbore notification style, so every popup showed dunst's
  plain blue box in a small fallback font. It now uses the theme's colours
  and Hack Nerd Font.
- **LeftWM's volume and brightness popups.** The volume bar's characters
  no longer mismatch, and the brightness popup shows its level again
  instead of a lone `%`. Both now draw a real bar in the accent colour.

- **BrowserOS neo in the app menu.** The Nix-installed BrowserOS (the
  current neo release) had no menu entry or icon, so the launcher only
  offered an older, hand-installed AppImage, and choosing BrowserOS as
  the default browser opened that old copy too. It now installs its own
  "BrowserOS neo" entry and icons, and removes Gear Lever's launcher for
  the old copy, which shadowed it.

- **LeftWM shows clearly which window has focus.** Only the focused
  window now gets a coloured border, in the theme's focus colour, as on
  Niri; the others' borders blend into the background. Under themes
  whose two border colours are close (BlackPinkPanther's are both pink),
  every window looked framed alike.

- **GNOME starts after a COSMIC session.** COSMIC's logout left the
  shared graphical-session target running, and GNOME's session startup
  stopped on it; COSMIC's logout now ends that target too.

- **COSMIC follows the active theme.** Its palette files went to
  `~/.config/.config/cosmic`, where COSMIC never looks, and COSMIC only
  rebuilds its theme when COSMIC Settings applies one, so it stayed in
  whatever colours were last set there. The files now land in
  `~/.config/cosmic`, and a new step (`steelbore-cosmic-theme`) builds the
  theme from them at every rebuild.

- **The mute and mic-mute LEDs keep following the keys.** When the audio
  server restarted (it does when a session ends), the LED daemon kept
  waiting on the dead connection and the LEDs froze. It now exits on a
  lost connection, and systemd starts it again.

- **The banner opens GNOME's top bar again.** Extensions that load after
  it (Space Bar, PaperWM) put their items in front of it; it now takes
  the first place and returns there when another item is added.

- **A theme switch now recolours Plasma.** Plasma kept the old palette's
  colours under the new theme's name, because the rebuild wrote only the
  name and Plasma skips a scheme it thinks is already applied. Each
  Plasma login now checks the colours themselves against the active
  scheme and applies it when they differ.

- **The drop-down terminal works in LeftWM again.** LeftWM 0.5.5 starts a
  scratchpad's program without a shell, so the whole command line was
  taken as one program name; the program and its arguments are now given
  apart (`lib/dropdown-terminal.nix`).

- **No deprecation warning at every terminal start.** Nushell 0.116
  deprecated `str downcase`; the two scripts that used it call
  `str lowercase`.

- **PaperWM loads on GNOME 51.** A copy of PaperWM installed by hand under
  `~/.local/share/gnome-shell/extensions` (declaring GNOME 50 at most)
  shadowed the system one, and GNOME refused it as incompatible. A local
  copy of any extension Bravais installs is now moved aside, to
  `extensions-shadowed/`, at activation.

- **The bar's brightness icon no longer touches its percentage.** Its sun
  glyph is drawn wider than the space the font gives it, so it ran into the
  first digit; the loud-volume and muted icons were a little tight for the
  same reason. Every icon now sits the same distance from its number, on
  the Niri, Margo and LeftWM bars.

- **`rebuild -b <branch>` after the PR merged builds `main` instead of
  stopping.** GitHub deletes a pull request's branch when it is merged, so
  re-running a PR-test command from your history used to stop with
  "origin has no branch". The rebuild now asks GitHub what became of the
  branch: merged, it builds `main` (where that work now is) and says which
  pull request merged it; closed without merging, or never pushed, it still
  stops, and says which.

- **The Steelbore OS title is no longer cut off on the Niri and Margo bar.**
  It sat flush against the screen edge.

- **The drop-down terminal fills the top of the screen on Plasma Wayland.**
  The first time Super+` opened it, it came up small in the corner at
  WezTerm's own size, because WezTerm's first frame undid the resize; it is
  now put back to the full width and top half. Plasma X11 was unaffected.

- **The Steelbore OS banner shows on COSMIC's panel.** The applet was listed
  in Settings › Desktop › Panel › Applets but crashed at every login, asking
  the panel for a window of unlimited height, so nothing appeared. It now
  sizes itself to the logo and text.

- **Window borders and bar colours use the palette's roles as intended.**
  Niri's focus ring and LeftWM's borders now mark the focused window in the
  palette's focus colour (Acid Lime, as Margo and GNOME do) and other
  windows in violet; they had orange on every unfocused window. Niri's
  urgent ring, overview backdrop, workspace background and insert hint,
  and Margo's maximised-window border and overview backdrop, no longer fall
  back to colours outside the palette. The bar shows high CPU, memory or
  low battery in the warning colour, and Caffeine-off and Bluetooth-off in
  violet instead of error red.

- **The browsers' swap cap now caps.** It was written as 50% of the swap,
  but systemd takes that percentage of the RAM, so it allowed all 15.5 GB of
  swap. It is now half the swap for real, about 7.75 GB.

- **`update-vendored` bumps BrowserOS and CodeRabbit CLI again.** BrowserOS now ships as "BrowserOS neo" under `browserclaw/v…` release tags in a repository that also releases several other projects, so the updater found no browser release and failed with "Row number too large". It now finds the newest `BrowserOS_neo` AppImage, and pins the release tag beside the version. CodeRabbit's version file started arriving as text rather than bytes, which broke its lookup with "Input type not supported"; the Debian-index lookup had the same latent fault. A GitHub lookup that matches nothing now says what it looked for.

- **A build drive that drops off USB no longer hangs or breaks the
  rebuild.** `/mnt/nix-tmp` now unmounts as soon as the Expansion drive
  goes away, so builds fall back to the system disk instead of a dead
  device, and mounts again when it is plugged back in. Preflight checks the
  build scratch before switching (stopping with the fix command when it is
  read-only or its drive is gone; `--repair-scratch` fixes it in place) and
  stops a build at once if the scratch breaks under it. The two older
  rebuild scripts carry the pre-build check.

- **A stalled download no longer hangs a rebuild for hours.** All three
  rebuild paths now pass `--option max-silent-time 1800` to
  `nixos-rebuild`, so Nix kills a build that prints nothing for 30
  minutes. A cargo-vendor fetch stuck on a dead connection held a
  `--full-update` switch open for over three hours with no CPU use.

- **`orca-ide` works in other terminals again.** Orca could not register its
  CLI because appimage-run swallows the `--appimage-extract` it relies on, so
  settings showed "Could not extract the Orca AppImage" and the launcher
  printed "Orca CLI is not ready". Home Manager now re-points Orca's
  `launcher/installed` link at the payload appimage-run already unpacked and
  puts an `orca-ide` wrapper on PATH.
- **Tables in Preflight's TUI output stay readable.** A box-drawn table wider than the Output pane (such as `update-vendored`'s summary) was word-wrapped into broken columns. Table rows are now clipped at the pane edge and panned with ←/→ (or h/l). The pane also keeps the newest line in view when long lines wrap; before, wrapped lines pushed the newest ones off the bottom. Scrolling moves a screen row at a time, so the start of a line taller than the pane can be read, and panning stops once the widest table is fully in view.
- **Preflight lists `vendored-pins` right after `update-vendored`**, not last. It is now part of the planned task list, and it is marked skipped if `update-vendored` fails.
- **Preflight's TUI puts the output first and the progress gauge at the bottom**: output on the left with the task list on the right (on narrow terminals, output above the task list), then the key hints, then the gauge on the last rows, where `--cli`'s status bar also sits.
- **Preflight's task list shows `github-token` where it runs**, just before `flake-update`, instead of last. It is now part of the planned schedule, and any step that is not scheduled is placed ahead of the first pending task rather than at the bottom.
- **Browsers no longer open fullscreen under Margo.** Margo turns a window's maximize request into fullscreen, and Chrome and other browsers ask to maximize every new window when they last closed maximized. A patch makes Margo's `ignore_maximize` window rule work (the parser accepted it, but nothing used it), and a rule applies it to the installed browsers. F11 and Super+F still go fullscreen.
- `preflight --branch` no longer blames uncommitted edits when the switch fails for another reason. A branch held by another git worktree is now named (`BRANCH_IN_WORKTREE`, exit 5, with the command that frees it), and a `DIRTY_TREE` refusal lists only the edits the move would really touch.
- **Preflight's TUI repaints itself after the laptop sleeps, and on Ctrl+L.**
  After a resume (or a resize) the terminal could repaint the screen behind
  the TUI, which then redrew only what it thought had changed, leaving
  borders, task rows and the gauge blank. It now repaints everything when
  the wall clock jumps, on a resize, and on Ctrl+L.
- **Spinners no longer flood Preflight's log.** A child that redraws its
  spinner by moving the cursor instead of with a carriage return (Clack's,
  in `opencode upgrade`) had every frame appended to one line that filled
  the output pane; those frames now update the activity line only.
- **Preflight keeps reading a step's output past its first blank line.** The
  reader took an empty line for the end of the stream and stopped draining
  the pipe, so a chatty step could fill it and block.
- **Git's output no longer scribbles over Preflight's TUI.** The git sync
  and the dependency commit let git write its fetch progress and merge
  diffstat straight to the terminal, over the full-screen view; a mid-run
  cache reclaim did the same with `vacuum`. Their output now goes into the
  TUI's log pane, and into the saved log, like every other step's.
- **Super+Shift+F maximizes on Plasma again.** Krohnkite's "Toggle Float
  All" shipped on the same key and won it, so the key floated every window.
- **The mouse side buttons switch desktops again on Plasma X11.** At login
  the X server could read Escape Pod's virtual keyboard before udev had
  finished with it and refuse it for good, so the buttons were grabbed but
  their keys never arrived. The service now checks that X has the keyboard
  and recreates it if not.
- **Ctrl-C stops a rebuild in Preflight's TUI.** The TUI puts the terminal
  in raw mode, so Ctrl-C, `q` and `Esc` only set a flag that the
  time-limited steps checked: a running `nix flake update`, garbage
  collection or `nixos-rebuild` carried on regardless. The keys now
  interrupt the run as Ctrl-C does at a plain prompt, leave the detached
  Flatpak update running, and print the run's summary on the way out.
- **Caffeine on Plasma and COSMIC notifies on every toggle.** The script
  always replaced notification 9913, which dunst honours but Plasma's server
  does not re-show once the first popup has expired, so only the first toggle
  was ever visible. On those desktops it now closes the last notification and
  posts a new one.
- **`rebuild` works from `mjsh`, and Preflight's authorization alert no
  longer repeats.** `rebuild` was only a shell alias, so the login shell
  answered `command not found`; the package now ships it as a command. The
  alert used to fire for every privileged step that outlasted 400 ms, even
  with `sudo` already cached, and stayed up for the whole build whenever the
  credential cache was off. It now stays silent on a warm cache and clears
  as soon as `sudo` starts the real command. The terminal's own popup
  (OSC 9/777), which cannot be dismissed, is now sent only when no desktop
  notification daemon took the alert.
- **The rebuild no longer fails linking Engram (`cannot find -lsqlite3`).**
  nixpkgs' `cargo-setup-hook` now exports `LIBSQLITE3_SYS_USE_PKG_CONFIG=1`,
  which overrides rusqlite's bundled SQLite, so the Engram package in
  `users/mj/home.nix` is given nixpkgs' SQLite until upstream stops relying
  on the bundled copy.
- **A quick Super tap opens Kickoff again on Plasma X11.** Each tap fired the
  launcher twice, once through KWin's own Meta key and once through the F19
  that the Escape Pod tap service sent, so the menu closed as it opened.
  KWin handles the tap natively on X11 as well, so the service and the F19
  binding are gone.

- **Preflight's startup probe no longer leaves the terminal raw or eats
  keys.** A SIGTERM or SIGHUP in its first 200 ms used to kill it with the
  terminal still in raw mode; Ctrl-C there did nothing, and a key typed then
  vanished. Now the terminal is restored first, Ctrl-C works, and `--tui`
  acts on the keys. The probe also skips background jobs and stops draining
  after 100 ms.
- **Preflight's `--tui` footer keeps `Copy: y` and `Abort: q` on screen** at
  80 columns, by switching to a shorter key list on narrow terminals.
- **`bravais-cli suggest` and `reference` exit 3 for an unknown tool with
  `--json`**, as without it; they exited 0. An unsupported `mcp --transport`
  is now a structured usage error (exit 2) with a hint.

- **`bravais-cli` no longer writes colour codes into pipes or agent output.**
  Human output is plain unless stdout is a terminal with no agent variable,
  `NO_COLOR` or `--no-color`; agent detection is now presence-based and also
  honours `AGENT` and `CI`; arguments carrying control characters are refused
  (exit 2), and JSON timestamps are whole-second UTC.

- **Routine Preflight runs do not start external application updates.** AI-tool
  updaters run only with `--update-ai-tools` (or `--full-update`); Flatpaks
  update only with `--update-flatpaks` (or `--full-update`); and AppImages are
  queried and updated only with `--update-appimages` (or `--full-update`).
- **GitHub Copilot App 1.1.35 builds again.** Its bundled ONNX Runtime exposes
  ABI name `libonnxruntime.so.1` while shipping only `libonnxruntime.so`; the
  package now installs the matching SONAME symlink so `autoPatchelfHook` can
  resolve the local dependency without weakening dependency checks.
- **Preflight clears authorization alerts when a credential is accepted.** A
  fingerprint or password no longer leaves the progress bar and desktop
  notification waiting for the long-running privileged rebuild to finish.

- **`preflight` shows a persistent progress bar, a full-screen TUI mode, and
  authorization notifications.** At a terminal, `preflight` now pins a live
  bottom status bar with overall step completion, elapsed time and sub-step
  activity (`pkgs/update-vendored.nu` now prints `[idx/total] checking …` and
  `[OK] built .#<attr> -> <ver> (<took>)` completion lines). Passing `--tui` /
  `-E` (`--format explore`) opens a full-screen `ratatui` TUI with a task
  checklist, overall progress gauge and scrollable live output pane (`--accessible`
  / `SPACECRAFT_A11Y` switches to monotonic 10%-step linear announcements).
  Whenever `preflight` waits on `sudo` (password or fingerprint) or `gitway-add`,
  it alerts you via a critical D-Bus desktop notification (dismissed automatically
  once authenticated), terminal bell and OSC 9/777/2 sequences (bell-only on bare
  Linux VTs), and Zellij pane/tab title badges (`--no-notify` disables).

- **GSConnect is installed for GNOME**, with the KDE Connect protocol's TCP/UDP
  ports open for phone pairing. Enable it in Extension Manager. Plasma's native
  KDE Connect daemon is excluded from GNOME autostart so it does not compete
  with GSConnect; its behavior in the other sessions is preserved.

- **The top-left hot corner opens the workspace overview under Margo and
  LeftWM**, as it already did under GNOME, Plasma and Niri. Margo uses its own
  overview; LeftWM, which has none, gets skippy-xd's paging view, started with
  the session.

- **The NetworkManager tray icon (nm-applet) runs under Margo and LeftWM.** It
  already appeared in Niri's tray, by way of its autostart entry; the other two
  sessions run no autostart, so they now start it themselves. The package is now
  installed for every bare-WM session rather than only by COSMIC.

- **Right-clicking the network icon toggles Wi-Fi.** On all three bars it runs
  the new `steelbore-wifi-toggle` (NetworkManager radio on/off with a dunst
  message, like the Bluetooth and airplane toggles).

- **The Niri and Margo bar has a system tray.** Tray icons from apps such as
  Bitwarden and Claude Desktop appeared nowhere, since neither session has a
  panel. The Eww bar now carries its `systray` widget (already used by the
  LeftWM bar), which is both the StatusNotifierItem host and watcher.
- **Bar icons are clickable on all three bars.** Bluetooth opens `bluetui` (right click toggles the radio),
  network `nmtui`, CPU and RAM `bottom`, each in Alacritty. Volume and
  microphone open `wiremix` on a left click and toggle mute on a right click.
  Caffeine toggles and the keyboard layout cycles on right click,
  like their key binds.
- **`~/Applications` is on `PATH` and the TUI managers have short names.** AppImages
  Gear Lever places there run from a terminal (appended, once, in bash,
  Nushell and Ion). New aliases in all three: `wifi` (nmtui), `audio` and
  `mixer` (wiremix), `bluetooth` (bluetui). Also `rebuild` (preflight), `files` (yazi),
  `monitor` (bottom), `ports`, `myip`, and `gs`/`gd`/`gl` for git.
- **`preflight` commits the bumps it makes.** After a successful switch on
  `main`, the updated `flake.lock` and any vendored pins it bumped are
  committed (signed, with your usual `git commit` setup) on a new local
  branch, `chore/deps-bump-<date>`, and the checkout goes back to a clean
  `main`. When `construct` moved, `.github/skills/` is re-synced into the
  same commit. Nothing is pushed: the run prints the `git push` command.
  On a PR branch, under `--dry`, or when the switch fails, the bumps are
  left uncommitted as before. `--no-commit` turns it off.
- **Plain `preflight` no longer needs any git first.** Uncommitted edits to
  files that the update also changes (a vendored pin bumped locally and on
  `main`, say) no longer stop the run: the edits are
  stashed and reapplied after the move, and one that clashes stays in `git stash` while the incoming version is built. A local
  branch already merged into `main` returns to `main` like a deleted one.

- **Slack is installed as a Flatpak** (`com.slack.Slack`, from Flathub). Like
  the other Electron Flatpaks it is told it runs under GNOME inside its
  sandbox, so it keeps its sign-in in the keyring under Niri and LeftWM.
- **`preflight` checks your AppImages for updates.** Every run asks Gear
  Lever which of the AppImages it manages have a newer release and says
  so; `preflight --update-appimages` (or `--full-update`) installs them,
  skipping any app that is running. AppImages in `~/Applications` or
  `~/AppImages` that Gear Lever does not manage are named, with a hint to
  integrate the ones that carry update information. `--no-appimages`
  skips the check; `preflight appimage status` runs it on its own.
- **The text consoles (tty2 to tty6) use Terminus 24.** NixOS sets no console
  font, so they ran on the kernel's small VGA font. The font is also
  re-applied as each console's login prompt starts: under a quiet boot the
  one boot-time attempt ran before the screen console was ready and failed
  silently (constraint #52).
- **Super+Shift+D opens the app menu in every session.** On COSMIC, GNOME
  and Plasma it sits beside Super alone (the App Library, the app grid and
  Kickoff); Niri and Margo now open rofi's app list on it, as LeftWM did.
- **Claude Code can hand coding work to your OpenCode Go models.** Each
  model gets a Claude Code subagent (`oc-kimi`, `oc-deepseek-flash`,
  `oc-deepseek-pro`, `oc-qwen`, `oc-grok`, `oc-gemini`, `oc-muse`) whose
  description says what it is for, so Claude picks the model by task;
  `oc-glm-review` reviews a finished change read-only with GLM-5.3. The
  list and the routing live in `lib/opencode-go.nix`. Sign in once with
  `opencode auth login`. See `docs/ai-delegation.md`.
- **The CodeRabbit CLI is installed** (`coderabbit`, alias `cr`), pinned
  and bumped with the other vendored binaries. Sign in once with
  `coderabbit auth login`. A `.coderabbit.yaml` gives CodeRabbit's
  GitHub reviews the repository's rules.
- **`oc-glm-security` gives a change a security-only review** with
  GLM-5.3, read-only: injection, secrets in the store, loose permissions,
  privilege escalation, unverified downloads, impure builds and unsafe
  Rust. Use it beside `oc-glm-review` on changes to PAM, sudo, units,
  secrets, network services or downloads.

- **F9 (the gear key) opens COSMIC Settings**, as it already opens
  System Settings on Plasma and Settings on GNOME.
- **`Meta+D` opens KRunner on Plasma**, as `Mod+D` opens the launcher
  on Niri and COSMIC and search on GNOME. `Alt+Space`, `Alt+F2` and
  `Search` still work.
  *Peek at Desktop* loses its default `Meta+D` and has no key.
- **GNOME: Super opens the app grid, and Super+D searches.** Tapping Super
  on its own (or clicking Activities, or the hot corner) now opens the
  app grid instead of the window overview; tap it again to close it.
  Super+D opens the overview with the search box ready, as Mod+D opens
  the launcher under Niri, LeftWM and Margo. Super+A and Super+S keep
  their GNOME meanings. The app-grid behaviour comes from the *Start
  Overlay in Application View* extension, which is now installed and
  switched on for you; your other extensions stay as they are.

- **Rebuilds show the Flatpak update's progress.** `preflight`, `rebuild`
  and `scripts/rebuild.sh` now follow the Flatpak update they start with a
  live progress bar (operation 2 of 5, percentage, speed and time left)
  instead of returning and leaving you to run `flatpak-status` again and
  again. The update still runs on its own, so Ctrl-C only stops the
  watching. `--detach-flatpak` returns straight away as before, and
  `preflight flatpak watch` (or `flatpak-watch` in Nushell) picks the bar
  up again later. `preflight` also shows a spinner during its silent steps.
  Agents, CI and piped runs see no spinners and get the same output as
  before.

- **The mouse works on the TTYs.** On any virtual console, drag with the
  left button to select text (double-click for a word, triple-click for a
  line), click the middle button to paste it, and right-click to extend a
  selection. Programs that ask for the mouse, such as htop, mc or vim with
  `mouse=a`, get the clicks instead. The TrackPoint, the touchpad (tap to
  click) and a USB mouse all work. It is `steelbore-reticle`, an in-tree
  Rust daemon (`pkgs/steelbore-reticle`, `steelbore.console.mouse` in
  `modules/core/reticle.nix`) that replaces gpm; `steelbore-reticle device
  list` shows the devices it reads.
- **Margo is a new session at the greeter.** Margo is a Rust (Smithay)
  port of the mango compositor: tags instead of workspaces, mango's
  layouts, and its sliding window animations. It is configured to animate
  the way mango does by default (`users/mj/margo.nix`), and it reuses the
  Niri session's bar, launcher, notifications, lock, idle and hardware keys.
  Pick **Margo** in tuigreet, or run `start-margo`. Its config is
  `~/.config/margo/config.conf`; `mctl check-config` validates it and
  `Mod+Ctrl+R` reloads it in place.
- **The Artcraft suite is installed as Flatpaks.** WordCraft, PhotoCraft,
  VectorCraft, FilmCraft, LightCraft, PdfCraft, EffectCraft, DesignCraft,
  FigCraft, SoundCraft, DeckCraft, CADCraft and GridCraft come from each
  app's official release bundle, pinned in `pkgs/artcraft/sources.nix`. The
  weekly Flatpak update cannot update them; `nu pkgs/update-vendored.nu
  artcraft` (or `preflight --update-vendored`) bumps them. They replace the
  AppImages in `~/Applications`. The Artcraft Launcher is not installed,
  because it installs apps itself, outside the declared list.
- **Caffeine on Plasma and COSMIC.** `Meta+Shift+C` now toggles Caffeine
  there too, as it already did on Niri and LeftWM. On Plasma the battery
  applet lists it among the apps blocking sleep, though its own *Manually
  Block Sleep and Screen Locking* checkbox does not change. The key is a
  default, so you can rebind it in System Settings › Shortcuts. COSMIC also
  gets the `cosmic-ext-applet-caffeine` panel applet; add it once in
  Settings → Desktop → Panel → Configure panel applets. The applet and the
  key are separate switches, and either keeps the machine awake.
- **`preflight --update-ai-tools` updates the AI tools installed outside
  Nix.** It runs each tool's own updater in turn — `claude update`,
  `codex update`, `opencode upgrade`, and the same for Grok, Cursor Agent,
  Copilot, Kiro, Goose, Antigravity, omp and pool, plus
  `uv tool upgrade --all` and `npm update --global`. Tools you have not
  installed are skipped, a failure does not stop the others, and any updater
  still running after 30 minutes is stopped. `preflight --full-update` now
  includes it.
- **Kilo, MiMo Code, Kimi Code and Qwen Code are now installed with npm**,
  because their own updaters could not update their original installs. They
  are updated along with your other npm global packages, and their old
  install folders are gone from your PATH. Kimi Code keeps its settings and
  sign-in in `~/.kimi-code`.
- **`steelbore-version`, and `nixos-version` as its alias.** Reports the
  running system's version (`26.05.… (Altair)`), its full name, codename and
  nixpkgs revision, as text or JSON. `nixos-version` now runs the same
  program and keeps NixOS's output format, so scripts that parse it still
  work, but it prints the Steelbore OS codename instead of NixOS's.
- **Steelbore OS logo.** The Steelbore OS emblem and wordmark are installed
  as system icons, drawn in the active theme's text colour, so they change
  with `theme set`. GNOME's About page shows the emblem (os-release
  `LOGO=steelbore-os`); KDE Info Center shows the wordmark with the OS name,
  edition and website. The mark is light, so it has little contrast on a
  light toolkit theme.

- **Plasma Browser Integration in Brave, Edge, Opera and BrowserOS.** Plasma
  only registers its native host for Firefox and a fixed list of Flatpaks
  (Chrome among them), so the extension could not reach Plasma from these
  four. Each now has a host registration; the three Flatpaks also get the
  D-Bus permission the relay needs. Tor Browser is left out on purpose.

### Fixed

- Plasma X11 opens Kickoff on a lone Super tap through Escape Pod, replacing
  xcape. Left/right Super combinations and long holds stay ordinary input;
  the Wayland session keeps KWin's native handling.

- **Preflight asks for privilege authorization at startup**, before SSH, git sync
  or updates can leave it waiting for an unattended password or fingerprint
  prompt. All three rebuild implementations select sudo, doas or run0 through
  `PREFLIGHT_PRIVILEGE_TOOL`, use that helper for privileged steps, and leave
  credential lifetime to system policy. Dry builds run without escalation.

- **The unstable configuration evaluates again.** The `window-gestures` GNOME
  extension only ever shipped for GNOME 45-48, so nixpkgs-unstable (which now
  carries 49-51 extensions only) no longer has the attribute. It is now
  installed only where it exists; stable keeps it.

- **OpenCode Desktop's local server starts again.** Preserve the bundled Bun
  executable's application trailer by disabling stripping, and check its version
  and `serve` command after packaging. This fixes `Desktop IPC handler failed`
  caused by `Script not found "serve"`. An existing cached CLI from a broken
  build also needs replacement (CONSTRAINTS.md #54).

- **OpenCode Desktop builds again.** Its new release renamed the launcher
  inside the package; the build now reads the launcher's name from the
  package's own desktop entry instead of restating it, and fails with a clear
  message if that name stops matching a program.

- **The unstable channel evaluates on NixOS 26.11**, which removed the
  scripted initrd: the boot splash no longer sets `boot.initrd.verbose` or
  `boot.initrd.systemd.enable` there (the systemd initrd is the only one),
  and Fairing's module stops reading the removed option.

- **Status lines no longer cover the shutdown splash.** `systemd.show_status`
  was `auto`, which turns the "Stopping ..." lines on as soon as a stop job runs
  slow, and they drew over Fairing's shutdown screen. It is now `false` (also
  in the initrd); the journal still records every line. Not yet tested on the
  machine.
- **Toggling Bluetooth from the bar showed no message.** The toggle waits
  0.3 s before reading the new state, so eww's 200 ms click-command kill ended
  it before the notification. The bar now starts both radio toggles detached.
- **Clicking a bar icon opened its TUI and closed it again at once.** Eww kills
  a click command that is still running after 200 ms, and the terminal is that
  command. The Bluetooth, network, volume, microphone, CPU and RAM clicks now
  start the terminal detached with `setsid -f`, on the Niri, Margo and LeftWM
  bars.
- **The bar icons' fixed width now sits on the icon labels.** The previous
  width rule sat on the click-area widget, which GTK gives no minimum width,
  so the Wi-Fi and Caffeine glyphs stayed clipped on the Niri, Margo and
  LeftWM bars.
- **The Bluetooth, Caffeine and network icons in the bar no longer lose a slice
  of their glyph.** Padding the Wi-Fi label only fixed that icon; the three
  icons now share a fixed-width box wide enough for their widest glyph, on
  the Niri, Margo and LeftWM bars.
- **Gantry keeps its katakana font and the screen size.** When the framebuffer
  console took over, udev re-ran `systemd-vconsole-setup`, which put plain
  Terminus 24 over the greeter's font two seconds after Gantry loaded it
  (no katakana, and a 160x45 grid instead of 240x67). The service now skips
  itself while greetd is up; the other VTs still get the font from their
  getty.

### Changed

- **The Plasma splash looks like the Fairing boot splash.** The Steelbore logo
  in the accent colour, a rounded progress bar with its percentage, and a line
  under it naming what is loading (Plasma services, system settings, session
  manager, desktop and panels), all from the active palette. The bar follows
  the stages Plasma reports and never moves backwards. It replaces the replay
  of the Plymouth animation.
- **The Plasma panel has the Niri/Margo bar's shape.** 32 px thick (was 46),
  not floating, opaque; it already sat on the top edge and takes its colours
  from the active palette's colour scheme. Applied from `users/mj/plasma.nix`
  at activation; restart `plasma-plasmashell.service` or log in again to see it.
- **Flake inputs and vendored upstream pins bumped.** `flake.lock` moved
  (Gitway, Vacuum, Home Manager unstable and others), and the claude-desktop,
  codex-desktop, ollama, opencode-desktop and Artcraft pins were refreshed.
  `coderabbit-cli` could not be checked ("Input type not supported") and is
  unchanged.
- **WezTerm is the default terminal across every Bravais desktop.** Super+Enter
  opens it in GNOME, COSMIC, Plasma, Niri, LeftWM and Margo; terminal-backed
  status-bar actions and shell sessions use it too.

- Refresh the Fairing input to use the current Steelbore emblem and full
  wordmark in the splash, retaining palette-role colouring and compact-logo
  support. The input also replaces its yanked transitive executor release.

- **Escape Pod replaces xremap for mouse side-button workspace navigation.**
  The pinned first-party package uses explicit mouse interface names, leaving
  keyboards and the TrackPoint ungrabbed. Back still goes right and forward
  goes left. GNOME, Plasma and COSMIC retain their session-scoped service;
  Niri and Margo retain native bindings. LeftWM shares the same command and
  keeps its daemon PID across theme reloads. Emergency exit 6 does not restart.

- **Refresh the flake inputs and vendored applications.** Bump nixpkgs on both
  channels, Engram and Pathfinder, plus the Artcraft bundles, Claude Desktop,
  Codex Desktop, GitHub Copilot, Goose Desktop, Obscura, Ollama and OpenCode Desktop.

- **Engram no longer fails with "database is locked" behind another
  writer.** The `engram` input moved to the Engram commit where opening the
  database writes nothing, and a read on a busy database skips its read count
  instead of failing. The running system was already built from that commit;
  this pins it, so the next rebuild does not roll engram back.

- **Engram stops reporting Claude Code's `session-owner` records as
  unrecognised.** The `engram` input moved to the Engram commit that adds the
  new record type to the ingest reader's known types (Engram #36). Every Claude
  Code session now writes these, so each capture's `unknown_record` count kept
  climbing, although no conversation was lost.

- **A `recover-disk-space` skill frees disk space on request.** The
  `construct` input moved to the Construct commit that adds it. Called with
  `/recover-disk-space`, it surveys usage and asks one multiple-choice
  question per cleanup, running only what you pick. It uses Vacuum, covers the
  Nix cleanup Vacuum leaves out (old generations, stray GC roots, stale ESP
  entries), and hands every `sudo` command to you instead of running it. On a
  "No space left on device" error the model only suggests it.
- **The coding orchestrator skill has an off switch and works under any
  orchestrator.** The `construct` input moved to the Construct commit where
  `spacecraft-coding-orchestrator` takes "orchestrator off" (or "Claude
  only", "GPT only", …) to keep the rest of the session to the orchestrating
  model's own family, and "orchestrator on" to resume delegating. The skill
  no longer assumes Claude orchestrates: a GPT, Kimi or other model running
  the session follows the same procedure.
- **The coding orchestrator skill asks every decision as a choice.** The
  `construct` input moved to the Construct commit where
  `spacecraft-coding-orchestrator` puts each decision it needs from the user
  as one multiple-choice question, the recommended option first, rather than
  an open-ended one.
- **The greeter's shell sessions (Brush, Ion, mjsh, Nushell) open in
  Alacritty instead of Rio, under cosmic-comp instead of cage.** Alacritty is
  the default terminal everywhere else, and Rio hangs when its compositor
  closes it. cosmic-comp's kiosk mode replaces the C `cage` with the Rust
  COSMIC compositor already installed; COSMIC's shortcuts stay live there.

- **Dependencies bumped:** nixpkgs (both channels), Home Manager (both),
  antigravity-nix, engram, Fairing and Pathfinder; and the vendored
  adguardvpn-cli, Artcraft bundles, Codex Desktop, GitHub Copilot app, Goose
  Desktop, Obscura, Ollama and OpenCode Desktop.

- **The vendored-pin summary lists Artcraft apps one per line.** Thirteen
  names in one cell made the table wider than the terminal and squeezed the
  action column to a letter per row.

- **Lock is Super+L in every session.** COSMIC gained it; Niri, LeftWM and Margo moved it from
  Super+Shift+L, matching GNOME and Plasma. Their vim focus keys moved to
  Super+Alt+H/J/K/L, so Super+Shift+H/J/K/L now swap in all four directions
  on Niri and Margo. Plasma's Krohnkite and GNOME's Forge lose their Super+L
  focus-right key; `docs/keybindings.md` has the table.
- **Maximize is Super+Shift+F in every session that can.** GNOME, Plasma and
  COSMIC gained it beside their own key, COSMIC also got Super+F for
  fullscreen, and Margo (no maximize action) uses its monocle layout.

- **Margo scrolls the touchpad the natural way.** Margo defaults to the
  opposite of Niri and the X11 sessions; `trackpad_natural_scrolling` is now
  on in `users/mj/margo.nix`. The mouse wheel is unchanged.

- **The coding orchestrator skill offers Qwen Coder.** The `construct` input
  moved to the Construct commit that adds Qwen Coder, the Qwen Go plan's
  cloud agent, as a hand-off backend: the user runs it, it publishes one
  branch and PR, and Claude checks and re-applies its diff. `theme` was
  already at its current `main`.
- **The coding orchestrator skill offers Grok Build and Qwen Code.** The
  `construct` input moved to the Construct commit that adds both as
  backends to `spacecraft-coding-orchestrator`, alongside Codex, Poe,
  Antigravity and OpenCode Go. `theme` was already at its current `main`.
- **The boot and shutdown splash now draw the Steelbore logo.** The `fairing`
  input moved to the Fairing commit whose built-in mark is the Steelbore
  gear, drill and B, drawn in the theme's accent colour.
- **Gantry is bumped to its current `main`.** The locked rev predated the
  fix that loads the katakana font after the first frame, so on the quiet
  boot the font load failed (the console had not left the dummy driver yet)
  and the rain lost its characters once Terminus 24 took over the console.
  The bump also brings the palette-before-first-clear hand-off from Fairing.
- **`rebuild` now runs `preflight`; the old Nushell/POSIX scripts are
  `rebuild-classic`.** `users/mj/rebuild.nu` and `scripts/rebuild.sh` became
  `rebuild-classic.nu` and `rebuild-classic.sh`, and the Nushell command and
  binary are `rebuild-classic`. They behave as before.
- **Claude Desktop bumped** to the newest release in Anthropic's apt index,
  the critical update the app was offering (`pkgs/claude-desktop/package.nix`).
- **The C `jq` is no longer installed.** `jq` is Pathfinder, the
  jq-compatible shim over jaq that was already answering `jq` for you, so
  root and system services now have no `jq` and use jaq. jaq stays:
  Pathfinder runs its own pinned copy and provides no `jaq` command.
- **`construct` bumped** to bring in the `spacecraft-coding-orchestrator`
  skill, the procedure for Claude Code to plan and review while the
  OpenCode Go delegates write the code. It loads only when asked for by
  name or asked to delegate. No vendored Copilot skill changed.
- **`construct` bumped again** for the reworked coding orchestrator: it
  can now hand work to Codex, a Poe model or Antigravity as well as the
  OpenCode Go delegates, and when you say "orchestrate" without naming a
  backend it asks which one, recommending Codex. No vendored Copilot skill
  changed.

- **Fairing draws the boot splash in place of Plymouth.** Fairing,
  Spacecraft Software's Rust splash, shows real boot progress from the
  first seconds of the boot until the Gantry login screen, and paints the
  login console with the theme's background before it lets go, so there
  is no black console in between. Press Esc to see the boot messages over
  the splash. Poweroff and reboot get Fairing's shutdown screen. The boot
  now uses the systemd initrd, which Fairing needs. Plymouth stays one
  word away: `steelbore.boot.splash.provider = "plymouth"` in
  `hosts/common.nix`. If a boot misbehaves, pick the previous generation
  in the boot menu.

- **Claude Desktop moves to the 3.x line**, the release the app was
  offering as an update (`pkgs/claude-desktop/package.nix`).

- **Dependencies bumped:** `nixpkgs`, `nixpkgs-unstable`, `home-manager`,
  `home-manager-unstable`, `antigravity-nix`, `construct`, `engram` and
  `gitway` flake inputs, with the vendored Copilot skills re-synced from
  the new `construct`.
- **The login screen is now Gantry**, Spacecraft Software's own greeter,
  in place of tuigreet. It draws on the console in the Steelbore theme,
  with an animated background, the GANTRY banner, a session picker (F2),
  settings (F1), a power menu (F12) and an idle clock. F5 switches to a
  line-by-line mode for screen readers. Fingerprint login stays off at
  the login screen, as before.
- **Margo tiles the way mango does.** New windows take the master area
  and push the others down the stack, instead of opening as a new column
  on the right. Super+S still switches a tag to the scrolling layout,
  and `users/mj/margo.nix` says how to make that the default.
- **The mouse thumb buttons switch Margo's tags** the way they switch
  workspaces in the other desktops (back goes right, forward goes left),
  and Super+wheel does the same. Because Margo grabs the buttons itself,
  browsers no longer see them as back/forward there, as under Niri.
- **The same keys in every desktop.** GNOME, Plasma, Niri, LeftWM and
  Margo now share one set of keys, listed in `docs/keybindings.md`:
  Super+D launcher, Super+Return terminal, Super+Q close, Super+F
  fullscreen, Super+V float, Super+1…9 and Super+Shift+1…9 workspaces,
  Super+Space keyboard layout, Super+Shift+L lock, Super+Shift+E exit,
  Super+Shift+C Caffeine, and Print / Super+Print / Shift+Print for
  region, window and whole-screen captures. GNOME and Plasma keep their
  own keys beside them (Alt+F4, Super+L, Ctrl+F1…F4); in exchange, their
  Super+1…9 now switch workspaces instead of opening the Nth dock or
  task-bar app. What moved in the window managers:
  - **Niri:** Mod+F is fullscreen and Mod+Shift+F maximizes the column
    (they were the other way round).
  - **LeftWM:** Mod+V floats (was Mod+Shift+F), Mod+Space switches the
    keyboard layout, and the tiling layouts move to Mod+Ctrl+Space.
    Mod+Shift+L locks, and Ctrl+Alt+L still works. Mod+Print captures
    the focused window, and Shift+Print captures the whole screen.
  - **Margo:** it gets the Arabic layout. Super+V floats, Super+Space
    switches the keyboard layout and Super+Ctrl+Space the tiling layout.
    Super+Shift+L locks (was Alt+L), Super+Shift+E exits (was
    Super+Shift+Q), and Super+Ctrl+E is the previous group. Super+Ctrl+←/→
    switches workspaces, Shift+Print captures the screen (was
    Ctrl+Print), and Super+Shift+/ lists the keys.

- **`preflight` builds origin's latest code.** Every run now starts with a
  `git fetch` and a fast-forward of the checkout, so a rebuild no longer
  builds whatever branch happened to be checked out. If that branch was
  merged and deleted upstream, it switches back to `main`. Uncommitted
  changes (such as freshly bumped vendored pins) are kept and named in a
  warning. It stops with a clear message and a command to run when those
  changes clash with the new commits, when the branch has local commits
  origin lacks, or when the branch was never pushed.
  `preflight --branch <name>` switches to a PR branch before building,
  and `--no-sync` builds the checkout as it is. The Nushell `rebuild`
  and `scripts/rebuild.sh` do the same.
- **The shutdown screen glows red.** Poweroff and reboot now play a new
  cut of the shutdown animation (`assets/boot/shutdown.mp4`): the same
  logo and layout, with a red progress bar and dots in place of the blue
  ones. It is shown the same way as before and stops at the same point,
  before the clip's own fade to black.
- **Dependencies bumped:** `nixpkgs`, `home-manager`, `home-manager-unstable`
  and `antigravity-nix` flake inputs, and the Claude Desktop, Codex Desktop
  and Ollama vendored packages.
- **Animated boot splash and a shutdown screen.** The boot splash plays
  the Steelbore boot animation again: the logo with a progress bar that
  fills, then the dots keep cycling for as long as the boot takes. Powering
  off or rebooting plays its own "Shutting down Steelbore OS" animation, the
  same way. Only the part of each clip that moves is stored as frames, so
  both play at full resolution and the boot image grows by under 3 MiB.
- **KDE Plasma's loading screen plays the same animation** after you log in
  to Plasma, in place of the Breeze splash. Picking another splash in System
  Settings lasts until the next rebuild.
- **Dependencies bumped:** `nixpkgs`, `engram`, `nix-flatpak` and `pathfinder`
  flake inputs, and the Claude Desktop, Codex Desktop, GitHub Copilot app,
  Goose Desktop, Ollama and OpenCode Desktop vendored packages.
- **mjsh's prompt matches Nushell's.** mjsh now draws its prompt from the
  same Starship config as Nushell and Ion (the powerline prompt that follows
  `theme set`), instead of Operator's minimal preset. Its
  `~/.config/mjsh/config.toml` is now managed by Home Manager; the
  hand-written file is moved aside as `config.toml.backup`.
- **The unstable channel is bumped.** The `nixpkgs-unstable`,
  `home-manager-unstable` and `antigravity-nix` inputs moved to their
  latest revisions.
- **The ThinkPad is now `steelbore-thinkpad`.** The hostname and the flake
  outputs are renamed from `bravais-thinkpad` (`.#steelbore-thinkpad`,
  `.#steelbore-thinkpad-unstable`); the `.#bravais` alias is unchanged, and
  `preflight`, `rebuild` and `scripts/rebuild.sh` target the new name.
- **Antigravity and the unstable channel's Home Manager are bumped.** The
  `antigravity-nix` and `home-manager-unstable` inputs moved to their
  latest revisions.
- **The OS identifies itself as Steelbore OS Bravais.** `/etc/os-release`
  and `/etc/lsb-release` now name Steelbore OS (`ID=steelbore`, still
  `ID_LIKE=nixos`), with Bravais as the edition, Spacecraft Software as the
  vendor, the project's own website and issue tracker, and the theme's
  accent colour. Each release has a Steelbore OS codename, an Arabic-origin
  star name (Altair on the stable channel, Aldebaran on unstable), which
  `hostnamectl` shows after "Steelbore OS Bravais". Boot-menu
  entries, the TTY greeting and the initrd follow. The greeter, both bar
  titles, the Plymouth theme description, `preflight` and the bravais-mcp
  `env` tool take the name from the same place. The `steelbore` shell banner
  replaces the old "Industrial Sci-Fi Desktop Environment" title with the
  OS name, release, codename and maintainer details. `nixos-version` keeps
  NixOS's own codename, and tools that detect NixOS only by `ID=nixos` no
  longer recognise the machine.

- **A rebuild bumps every flake input.** `preflight`, `rebuild` and
  `scripts/rebuild.sh` now run a bare `nix flake update` instead of a
  hand-kept list of five, so `pathfinder`, `engram`, `vacuum`, `theme`,
  stable `nixpkgs` and every other input move on each run, and a new input
  is picked up without an edit. `--update-all` stays: in `preflight` it
  still adds the vendored pins, elsewhere it is accepted for compatibility.
- **`nixpkgs-unstable`, `home-manager-unstable` and `antigravity-nix`
  bumped** in `flake.lock`.

### Fixed

- **The Wi-Fi icon in the Niri, Margo and LeftWM bars could be cut in half.** Making the
  icon clickable clipped its wide glyph to the label's box; the label now has
  padding to fit it.
- **`preflight` no longer stops on a `flake.lock` bump that origin also
  changed.** A tool-generated lock with uncommitted changes that the incoming
  commits touch too aborted the sync (`LOCK_CONFLICT`) under `--no-update`,
  asking for a manual `git restore flake.lock`. The local bump is now dropped
  and origin's lock stands, with a note in the sync line, on every run.

- **Chrome Remote Desktop builds again on Google's newest release.** The
  new .deb moved the X-server code out of the `chrome-remote-desktop`
  script into a `shared_lib.py` beside it, so the store-path substitutions
  no longer matched and the vendored-package update failed the build. They
  now patch the file each string lives in, including the new
  `/usr/lib/xorg/Xorg` lookup and the new `desktop-session` entry point
  (`pkgs/chrome-remote-desktop/package.nix`).

- **Super+Enter opens Alacritty on GNOME with a tiling extension enabled.**
  O-tiling binds Super+Return (and Super+F for toggle floating) itself and
  its grab wins; Forge does the same with Super+Return, Super+V,
  Super+Shift+C and Super+Shift+L. Those actions now have no key, so the
  shared keys reach Alacritty, fullscreen, Caffeine and lock. Takes effect
  at the next GNOME login.
- **The `oc-*` OpenCode subagents find `opencode` from any Claude Code.**
  They call `~/.opencode/bin/opencode` by full path; a Claude Code started
  outside an interactive shell has no `~/.opencode/bin` on PATH, so every
  delegation failed with "command not found".

- **A stale COSMIC shortcuts backup no longer stops Home Manager.**
  The rebuild failed with "custom.backup would be clobbered by backing up
  custom" and left every user-level change unapplied, GNOME and Plasma
  shortcuts included. The COSMIC shortcuts file is now overwritten
  outright.
- **Margo's bar shows the keyboard language instead of "??".** The
  indicator now asks Margo for the active layout (`mctl get
  keyboard-layout`) rather than falling through to the X11 reader, and
  shows the first configured layout until the first key press.
- **Meta+Enter opens Alacritty on Plasma.** The Krohnkite tiling script
  had taken the key for its "Set master" action. It also held Meta+D,
  Meta+F and Meta+Shift+L, so KRunner, fullscreen and lock could miss
  them too; those four Krohnkite actions now have no key. Takes effect
  at the next Plasma login.
- **Super+Enter opens Alacritty on COSMIC too.** It opened COSMIC
  Terminal there, while every other session opens Alacritty. COSMIC
  Terminal is still on Super+T.
- **The shutdown animation stays on screen until the power goes off.**
  Near the end of a poweroff or reboot the screen used to switch to a
  black console showing "Failed to unmount /run/shutdown/mounts/...:
  Device or resource busy" and "Unable to finalize remaining file
  systems, ignoring". The last step of shutdown pivoted into a small
  shutdown ramdisk, and that pivot reset the screen to text mode. That
  step is now off while the splash is enabled; the root file system is
  still remounted read-only and synced before power-off. Press Esc during
  the animation to see the shutdown messages, as before.
- **Text consoles show their login prompt again.** Switching to
  a text console from any desktop gave a blank screen: the console mouse
  opened the new console the moment you switched, and logind only starts
  a login prompt on a console nothing has open. It now waits for the
  first mouse movement.
- **Ctrl+Alt+F1…F12 switch to a text console from Margo.** Margo bound
  the keys but never acted on them; a patch in `pkgs/margo/` does the
  switch.
- **Chrome web apps show their icons again.** Flatpak Chrome now writes
  newer web apps (YouTube, YouTube Music, Anghami, Disney+) with an icon
  path inside its sandbox that does not exist outside it, so every
  launcher drew a blank placeholder. A user service points those
  launchers at the icon Chrome did install, at login and whenever a web
  app is added or updated.
- **Rebuilds no longer fail on a ChatGPT/Codex desktop hash mismatch.**
  OpenAI only publishes a "latest" download, so whenever garbage
  collection removed the pinned file, the next rebuild fetched OpenAI's
  newer upload and stopped on the hash. The pinned file is now kept
  through garbage collection, so a new OpenAI release changes nothing
  until you bump it with `nu pkgs/update-vendored.nu codex-desktop`. The
  pin itself moves to OpenAI's current build.
- **GNOME's Super+Alt+Left/Right switch workspaces again.** Bravais's own
  workspace keys had left out these two GNOME defaults.

- **PATH no longer repeats the out-of-band dirs.** `~/.local/bin`,
  `~/.cargo/bin`, `~/.npm-packages/bin` and `~/.opencode/bin` were appended
  once per nested shell, so a terminal under the login shell carried each
  of them three times. Bash, Nushell and Ion now add a dir only when PATH
  lacks it, in the same order and still after the Nix paths.

- **Claude Desktop and the other Electron AI apps find the keyring under
  Niri, LeftWM and Margo.** Claude warned "No system keyring is available"
  and stored its sign-in in plaintext, because Electron does not recognise
  those sessions and skips the Secret Service. Claude, OpenCode, Goose,
  Codex and Grok Bot desktop now launch with the same
  `--password-store=gnome-libsecret` flag the editors already get, so they
  use the login keyring that greetd unlocks. Restart each app after
  rebuilding; you may have to sign in once more.
- **Margo starts from the greeter instead of dropping straight back to
  it.** margo loads the Wayland server and EGL libraries at run time
  rather than linking them, so the package never recorded where they
  live and margo exited with "could not load libwayland-server.so"
  before drawing anything. The package now records both library paths.
- **Plasma panel pins no longer turn into blank-file icons after a
  rebuild.** The task manager had saved some pins (Dolphin, Konsole,
  Antigravity, Alacritty) as a path inside one build of the system, so
  once a rebuild and garbage collection removed that build, the pin lost
  its icon and launched nothing. Every rebuild now rewrites such pins to
  the app's own name, which keeps working across builds. A running panel
  picks it up after `systemctl --user restart plasma-plasmashell` or the
  next login.
- **The Caps Lock and Num Lock LEDs light again on the console.** The
  side-button remapper that runs under GNOME, COSMIC, Plasma and LeftWM
  grabbed the built-in keyboard as well as the mouse, and while it held
  that grab every LED change was dropped, so the lights stayed dark in
  those sessions and on any TTY reached from one. It now leaves the
  keyboard alone; it only ever needed the mouse buttons.
- **LeftWM locks the screen, and Caffeine works there.** Ctrl+Alt+L ran
  gtklock, which is Wayland-only and exits at once under X, so LeftWM
  never locked; the Caffeine button paused a `swayidle` that does not run
  under X. LeftWM now locks with i3lock through xss-lock: after 5 minutes
  idle, on Ctrl+Alt+L and before suspend, with the panel off at 6 minutes
  as under Niri. Caffeine (bar button, or the new `Mod+Shift+C`) clears
  those timers. Unlock with the password; fingerprint is not offered there.

### Changed

- **`nixpkgs` and five vendored binaries bumped.** `nixpkgs` moved in
  `flake.lock`; `claude-desktop`, `codex-desktop`, `github-copilot-app`,
  `ollama` and `opencode-desktop` moved to the versions pinned in their
  `pkgs/<name>/package.nix`.
- **The splash build quantizes in pure Rust.** A new in-tree tool,
  `pkgs/steelbore-quantize`, palette-quantizes the splash with the Rust
  `imagequant` crate (the engine inside pngquant 3) and the `png` crate,
  replacing pngquant's C front end and libpng. It writes unfiltered rows at
  zlib level 9, so the splash image is 6% smaller than pngquant's (555 KB vs
  589 KB). `nix build .#steelbore-quantize` builds it on its own.
- **Boot splash is now a still image.** `assets/boot/splash.png` (the
  "Steelbore OS Boot Screen" artwork) replaces the `splash.mp4` clip; `pkgs/steelbore-plymouth` shows it scaled to fit
  the screen. The theme shrinks from ~4.8 MiB of frames to ~0.6 MiB, which
  returns about 4 MiB of headroom to every initrd (constraint #43).

### Added

- **`jq` is now Pathfinder for mj.** The `pathfinder` flake input supplies a
  jq-compatible shim over jaq: it translates jq's command line, supplies the
  jq builtins jaq lacks, and hands off to jaq, so scripts written for jq keep
  working (jaq alone rejects nine jq flags and does not auto-vivify). It
  shadows the system reference jq for mj only; root, services and full-path
  callers still get jq 1.8.2.
- **Meta+Space switches keyboard layout in Plasma** as an alternate to
  Ctrl+Space (Wayland and X11). It is a second key on the layout switcher's
  global shortcut; the XKB option list can hold only one Space toggle.
- **A Win key tap opens the launcher in Plasma X11.** kwin_x11 6.6 has no
  modifier-only shortcuts, so `start-plasma-x11` runs `xcape` to turn a
  lone Super tap into Alt+F1.
- **LeftWM shows the Steelbore wallpaper**, the same file Niri uses, with the
  solid background colour as the fallback.

### Fixed

- **Plasma X11 starts as an X11 session; Orca launches there again.**
  tuigreet was given the X sessions folder through `--sessions`, which marks
  every entry `XDG_SESSION_TYPE=wayland`, so Plasma X11's own services tried
  to reach a Wayland display and Electron apps such as Orca exited at
  startup. X sessions now go through `--xsessions` (with
  `--no-xsession-wrapper`, since each entry starts X itself) (constraint #44).
- **LeftWM joins the real session bus.** The session ran under
  `dbus-run-session`, a private bus without the gnome-keyring that PAM
  unlocked at login, so `steelbore-keyring-check` reported "no default
  collection" and `gitway-add` hung with no fingerprint or password prompt.
  It now uses the systemd user bus and imports its display into the
  systemd user environment for the session's lifetime.
- **LeftWM bar shows its workspace tags and keeps the brand left.**
  `leftwm-state -n` split each update over many lines and eww's `deflisten`
  kept only the last one (`)`), so no tag buttons ever rendered; the left
  group also spread its children evenly, pushing the window title against
  the clock. The brand label is now fixed at the far left (as on Niri),
  then the tags, then the title. The filled pills behind clickable bar
  indicators came from the user `gtk.css`, which outranks eww's stylesheet;
  a reset scoped to `.steelbore-bar` there removes them.
- **Zellij key hints are readable.** The `<n>` hints in the status-bar
  ribbons were red on orange (1.15:1); they now use the ribbon's navy text
  colour (6.66:1), told apart by bold weight and brackets.
- **LeftWM bar renders styled again.** GTK rejected the whole stylesheet
  over web-only CSS properties on the window title (`max-width`,
  `text-overflow`, …), so the bar drew with no colours, and the indicators
  were spread evenly across the right third. The title is now capped with
  `:limit-width`, and the indicator box packs tightly.

- **Windows no longer appears in the boot menu.** systemd-boot kept
  auto-detecting the leftover `EFI/Microsoft` loader on the ESP after
  Windows was removed. A `systemd-boot.extraInstallCommands` hook in
  `modules/core/boot.nix` now deletes it on every bootloader install, so
  preflight, `rebuild` and `scripts/rebuild.sh` all apply it on their next
  switch; it also frees ESP space.

### Added

- **mjsh login session.** greetd now offers an `mjsh` session beside
  Nushell, Brush and Ion (wrapped in cage + rio like them), and
  `/etc/greetd/environments` lists mjsh by its full path.

### Fixed

- **Home Manager activates again under COSMIC.** cosmic-settings-daemon
  now also replaces `~/.config/gtk-3.0/gtk.css` with its own symlink, so
  `home-manager-mj.service` refused to clobber it and every HM change was
  stranded (constraint #30). The GTK 3 file is now `force`-owned like the
  GTK 4 one.
- **Claude Desktop builds again.** Release 2.19675.1's native module
  links `libpipewire-0.3`; `pipewire` is now in its `buildInputs`, so
  autoPatchelf no longer fails the rebuild.

### Changed

- **Flake inputs and three vendored binaries bumped.** `nixpkgs`,
  `nixpkgs-unstable`, `home-manager-unstable`, `antigravity-nix` and
  `construct` moved in `flake.lock`; `claude-desktop`, `codex-desktop` and
  `browseros` moved to their newly pinned versions. `.github/skills/` was
  re-synced (`spacecraft-steelbore-standard` changed).
- **Flake inputs and two more vendored binaries bumped.** `nixpkgs`,
  `nixpkgs-unstable`, `home-manager-unstable` and `construct` moved in
  `flake.lock`; `codex-desktop` and `obscura` moved to the versions pinned
  in their `pkgs/<name>/package.nix`. `.github/skills/` was re-synced
  (`spacecraft-steelbore-standard` changed).
- **Flake inputs and three vendored binaries bumped.** `nixpkgs`,
  `home-manager`, `home-manager-unstable` and `antigravity-nix` moved in
  `flake.lock`; `codex-desktop`, `goose-desktop` and `ollama` moved to the
  versions pinned in their `pkgs/<name>/package.nix`. `construct` did not
  move, so `.github/skills/` needed no re-sync.
- **Boot animation clip replaced again.** `assets/boot/splash.mp4` is the
  2026-10-05 clip. Its frames are heavier, so the Plymouth theme now cuts
  them at 480 px instead of 640 px to keep the initrd (48.5 MiB) under the
  constraint #43 ceiling.
- **Chrome Remote Desktop disabled.** `steelbore.services.chromeRemoteDesktop`
  is off on the ThinkPad, and `~/.chrome-remote-desktop-session` is only
  written while it is on.
- **New boot animation clip.** `assets/boot/splash.mp4` is replaced by a
  new 10 s clip; the initrd grows from 46.4 to 47.5 MiB, still inside the
  constraint #43 budget.
- **Flake inputs and four more vendored binaries bumped.** `nixpkgs`,
  `nixpkgs-unstable`, `home-manager-unstable`, `antigravity-nix` and
  `construct` (with its `mcp-servers` input) moved in `flake.lock`;
  `chrome-remote-desktop`, `codex-desktop`, `github-copilot-app` and
  `opencode-desktop` moved to the versions pinned in their
  `pkgs/<name>/package.nix`. `.github/skills/` was already in sync.
- **Flake inputs and four vendored binaries bumped.** `nixpkgs`,
  `nixpkgs-unstable`, `home-manager`, `home-manager-unstable` and
  `antigravity-nix` moved in `flake.lock`; `claude-desktop`,
  `codex-desktop`, `github-copilot-app` and `ollama` moved to the versions
  pinned in their `pkgs/<name>/package.nix`. `.github/skills/` needed no
  re-sync.

- **Niri wallpaper.** The startup wallpaper is now
  `~/Pictures/Wallpapers/Steelbore/ChatGPT_Image_2026-09-30_16-46-13.png`
  (still a loose file, with the background-role fill as fallback).
- **Login shell is now `mjsh`.** The primary user's login shell is
  Operator's standalone shell at `~/.local/bin/mjsh` (out-of-band, not a
  Nix package), appended to `/etc/shells`. Nushell, Brush and Ion stay
  registered; root keeps Brush; terminals that set a shell still launch
  Nushell.

### Added

- **Carapace.** The multi-shell argument completer (`carapace`, Go,
  from nixpkgs) is installed system-wide and wired in through Home
  Manager's `programs.carapace`: Nushell gets it as its external
  completer and Bash/Brush source its completions. Ion has no
  integration.
- **Boot animation.** A Plymouth theme (`pkgs/steelbore-plymouth`,
  `steelbore.boot.splash`) plays `assets/boot/splash.mp4` once, without
  its audio, from early boot until the login screen, on the active
  palette's canvas. The clip is cut to 12 fps, 640 px frames (~3 MiB) to
  fit the ESP (constraint #43), and initrds are now compressed at zstd
  level 19. Boot messages are hidden (`quiet splash`). The splash draws on
  `simpledrm` from the first kernel second; `i915` takes the display over
  later in boot, which may show as a brief flicker.
- **Startup sound.** `assets/boot/startup-sound.mp3` plays once per boot
  at the first graphical login (Niri, GNOME, COSMIC, Plasma; not LeftWM),
  via the `steelbore-startup-sound` user service. Stop it with
  `systemctl --user stop steelbore-startup-sound`.

- **`preflight`, `rebuild` and `scripts/rebuild.sh` authenticate the flake
  update to GitHub.** Anonymous `github:` lookups are capped at 60 an hour,
  and `--update-all` ran out mid-update with `HTTP error 403`. The `gh`
  CLI's keyring token is handed to `nix flake update` alone, as a
  `NIX_CONFIG` `extra-access-tokens` entry, and is never written to a file
  or printed. Without `gh` the update runs anonymously, as before.

### Changed

- **No colour value is typed in Bravais any more; every one comes from
  `steelbore.toml`.** COSMIC's Light Builder now uses the active palette's
  Standard §11.6.2 light counterpart (`steelbore-navywhite` for Modern),
  exposed as `steelborePalette.counterpart`. It used to use three
  hand-picked "Paper" shades, so COSMIC's daytime colours change. The curated
  xterm-256 indices for Steelbore Classic are keyed by Classic's roles and read
  their hex keys from the TOML; the index output is unchanged. The
  `steelbore-warm` example local theme is removed. It only borrowed the
  accent of the registered `steelbore-high-contrast` palette, which remains
  selectable. The local-theme shapes are documented in `theme.nix`.

- **Flake inputs and two vendored binaries bumped again.** `nixpkgs`,
  `nixpkgs-unstable`, `construct` and `antigravity-nix` moved in
  `flake.lock`; `codex-desktop` and `opencode-desktop` moved to the
  versions pinned in their `pkgs/<name>/package.nix`. `.github/skills/`
  needed no re-sync.

- **Flake inputs and two vendored binaries bumped.** `nixpkgs`,
  `nixpkgs-unstable`, `home-manager-unstable`, `construct`,
  `antigravity-nix` and `nix-flatpak` moved in `flake.lock`; `codex-desktop`
  and `ollama` moved to the versions pinned in their `pkgs/<name>/package.nix`.
  `.github/skills/` is re-synced to the new `construct` lock.

- **`PRD.md` refreshed to v3.2 to match the current tree.** The palette
  sections describe the Standard §11.1 role tokens resolved by
  `lib/palette.nix` rather than named colours, Niri is documented with its
  eww bar and dunst notifier, the x86-64 march level is pinned per machine
  in its host config rather than built as a v1–v4 matrix, and the flake
  inputs and directory layout follow `flake.nix` and the tree. A new §16
  Operations & Tooling covers rebuild, skills delivery, the theme and app
  registries and the vendored binaries; the Verification Plan moves to §17,
  whose session checks now test running units and processes instead of
  `--version`. §1 gains audience, supported hardware, workflows, non-goals
  and a per-area implemented / verified / planned status table, and
  operational detail that duplicated `AGENTS.md`, `docs/` and
  `CONSTRAINTS.md` is replaced by pointers.

- **The Niri wallpaper is now
  `~/Pictures/Wallpapers/Steelbore/Gemini_Generated_Image_6t0x936t0x936t0x.jpeg`**
  (was `Steelbore_wallpaper_blue.png`). The solid-background fallback is
  unchanged.

### Removed

- **Nix `warp-terminal`.** Warp now comes only from its self-updating
  AppImage in `~/Applications/`; the nixpkgs build lagged months behind
  and showed a second "Warp" in the app menu. The theme YAML stays.
- **WaveTerm is no longer installed from nixpkgs.** nixpkgs-unstable removed
  it (EOL Electron, no maintainer), which broke evaluation of
  `bravais-thinkpad-unstable`. The AppImage in `~/Applications/` is the
  installed copy; `/etc/waveterm/config.json` and `wavetermConfig` in
  `lib/terminal-theme.nix` went with the package.

### Fixed

- **`nixos-rebuild switch` no longer fails with `No space left on device`
  in the bootloader step.** The 196 MiB EFI partition kept every
  generation's XanMod kernel and initrd (~54 MiB a pair) and filled on the
  fourth; `boot.loader.systemd-boot.configurationLimit = 3` prunes old
  entries before the new kernel is copied (constraint #42).

### Changed

- **`AGENTS.md` is split so every agent can read all of it.** It had grown
  to 88.4k characters: Claude Code warns above 40k, and Codex stops reading
  project docs at 32 KiB, which fell 112 bytes into "Known constraints" — so
  Codex had never seen any of the forty constraints. The entries moved
  verbatim to `CONSTRAINTS.md` under their existing numbers, and `AGENTS.md`
  keeps a one-line rule for each; the rebuild, skill-pointer and
  vendored-binary detail moved to `docs/`. `AGENTS.md` is now 31.7 KB.
  References to "AGENTS.md constraint #N" point at `CONSTRAINTS.md`, and the
  cosmic-comp note in `modules/core/nix.nix` now cites #35 rather than #34.
- **`AGENTS.md` trimmed to what the code cannot teach.** The technology
  table, the module map, the plain file listing, the flake-input roll call
  and five security rows only restated `flake.nix`, `modules/` and the
  package lists — and six of those claims were already wrong. The
  skill-pointer prose in `AGENTS.md`,
  `docs/skill-pointer.md` and `users/mj/home.nix` describes the real layout:
  `~/.agents/skills` is a directory of per-skill links (`perSkillLinks`),
  not one symlink, and a skill a moved-ahead tree *adds* is not linked, and
  one it *drops* dangles, until the next activation.
- **Stale pointers repointed.** `CONTRIBUTING.md`, the README Quick Start
  and PRD §16.1 told contributors to run bare `nix flake check`, which
  constraint #17 rules out; they now give the toplevel build, the unstable
  eval and the two cheap `checks`. Seven "see CLAUDE.md" / "AGENTS.md
  §8.11" pointers that resolved to the 144-byte import stub or to nothing
  now name `AGENTS.md`, `CONSTRAINTS.md` or the skill they meant; the
  "PATH in home.nix" convention is renamed for the file that holds it
  (`users/mj/shell.nix`). The README documentation index lists
  `AGENTS.md`, `CONSTRAINTS.md`, `docs/` and `CONTRIBUTING.md` and marks
  `ARCHITECTURE.md` as v0 history. `CHANGELOG.md` joins the AGENTS.md
  maintenance list.
- **`.github/copilot-instructions.md` is a thin overlay over `AGENTS.md`**
  (Standard §5.7). Every Copilot surface loads both files with no
  precedence order, so its stale project summary — `git commit -s`,
  `nix flake check` as the gate, cargo/rustfmt/clippy beside rustup,
  `steelbore.hardware.intel.marchLevel`, `v0/`, NixOS 25.11, a retyped
  palette table — contradicted AGENTS.md inside one context window. Only
  the `.github/skills/` vendored-mirror rules remain.
- **Per-agent skill directories, Vercel-shaped.** `agentPaths` entries carry
  a mode: `per-skill` gives Claude Code, Kiro, Qwen and Antigravity a real
  directory of one link per Construct skill; `none` gives Codex, OpenCode,
  Copilot and the rest — which read `~/.agents/skills` natively — nothing,
  and removes the directory symlink the old layout made. claude.ai's
  `synced/` and Codex's `.system/` move into their owners' directories
  once. CONSTRAINTS.md #41 records why: the symlinks exposed those private
  trees to every agent, and Construct's pointer guard swept the hub aside
  on every activation (42 backups, 124 MB). `construct` and `theme` bumped;
  `.github/skills/` re-vendored (the brand-guidelines frontmatter fix).
- **Agents list the skill hub once.** OpenCode, Kilo, Mimo and Grok read
  `~/.agents/skills` natively and also scanned `~/.claude/skills` as a
  Claude-compatibility path (Mimo also `~/.codex/skills` and
  `~/.opencode/skills`), which resolves to the same skills here — every
  skill appeared twice, and the stale claude.ai copies a third time. Their
  compatibility scans are now off via `home.sessionVariables`
  (`OPENCODE_DISABLE_CLAUDE_CODE_SKILLS`, `KILO_DISABLE_CLAUDE_CODE_SKILLS`,
  `MIMOCODE_DISABLE_{CLAUDE_CODE,CODEX,OPENCODE}_SKILLS`,
  `GROK_CLAUDE_SKILLS_ENABLED=false`). Cursor and Goose have no switch.
- **Vendored binaries and flake inputs bumped** — `claude-desktop` and
  `goose-desktop` (versions in `pkgs/*/package.nix`), plus nixpkgs,
  nixpkgs-unstable, home-manager, home-manager-unstable and
  antigravity-nix in `flake.lock`.

### Added

- **VSCodium, twice.** `unstablePkgs.vscodium-fhs` (keyring-wrapped like
  Cursor and Kiro) and the `com.vscodium.codium` Flatpak, both at the
  user's request — the one deliberate exception to the "never both"
  delivery policy in `modules/packages/flatpak.nix`. The copies keep
  separate settings and extensions. The Flatpak shares VS Code's override
  (now `ideFlatpakOverride` in `users/mj/apps.nix`, the same bytes for
  both) and its `XDG_CURRENT_DESKTOP=GNOME` keyring override. The theme
  extension is linked into both copies' extensions roots. Each copy is an
  `editor` candidate: `app set editor vscodium` or `vscodium-flatpak`.
- **`preflight --full-update`** is a visible alias of `--update-all`. Typing
  it used to fail, and clap's did-you-mean offered `--no-update` — the
  opposite request.
- **`skills-status` reports claude.ai staleness.** claude.ai syncs the
  account's skills into `~/.claude/skills/synced` one-way and they are
  uploaded by hand, so nothing said when they fell behind (20 commits, on
  2026-09-25). `skills-status` now hashes every synced twin against the
  locked Construct tree and names the stale ones.
- **REUSE compliance runs in CI.** `.github/workflows/reuse.yml` runs
  `reuse lint` on every push and pull request. `checks.reuse-lint` in
  `flake.nix` already existed but only fires under `nix flake check`, which
  constraint #17 rules out, so it had never run.
- **The Theme repository is a flake input.** `theme`
  (`github:Spacecraft-Software/Theme`, `flake = false`) ships the §11 palette
  family pre-rendered into formats Bravais never generated itself, and
  `lib/theme-assets.nix` maps the active `theme.nix` slug to those files:
  the VS Code / Cursor / Antigravity IDE theme extension (all 24 themes,
  linked into each editor's extensions root), Zed's theme family and Lapce's
  themes (whole family, editors keep their pickers), libadwaita GTK 4 and
  GTK 3 named-colour overrides on adw-gtk3, every KDE colour scheme with the
  active one written to `kdeglobals`, the Starship powerline preset and
  Nushell's `color_config`. A local theme in `./themes/` resolves every asset
  to `null`, and each consumer falls back to the role-token rendering it had
  before — Starship's inline preset now reads its muted/surface keys from
  `structure`/`surface`/`foreground` instead of three pre-family hexes.

- **Eleven registered palettes.** `theme.nix` documents the v2.08 family:
  Magnetar, Biolume, Hanzo Steel, BlackPinkPanther, Green and Green Alt join
  Modern, Classic, Blue, NavyWhite and Tokyo Night (construct already carries
  steelbore.toml v3.5.0; nothing in `lib/palette.nix` changed).

### Fixed

- **`reuse lint` passes again** (Standard §4.3). Four newer crates
  (`preflight`, `steelbore-beacon`, `steelbore-cosmic-unmax`,
  `steelbore-vpn`), `scripts/rebuild.sh`, `users/mj/rebuild.nu`, every
  `Cargo.lock` and the three project skills had fallen outside
  `REUSE.toml`; the stanzas are now globs so the next crate cannot. The
  vendored COSMIC protocol XML is declared under its real upstream license,
  HPND-sell-variant (the text lands in `LICENSES/`), never relicensed; the
  three `.claude/skills/` carry the `LICENSE` §5.6 requires; and the
  AGENTS.md convention line no longer spells the tag REUSE parsed as an
  invalid expression — it also describes the aggregate-copyright convention
  the repo actually follows.
- **Chrome Remote Desktop starts again.** Its headless X server asks for the
  `dummy` video driver and the `void` input driver, neither of which lives in
  `xorg-server`; `ModulePath` pointed only there, so the server died with
  "no screens found" and the unit restart-looped — since 2026-09-03.

  `ModulePath` now points at a `buildEnv` unioning `xorg-server`,
  `xorg.xf86videodummy` and `xorg.xf86inputvoid`, because one `ModulePath`
  cannot name three store paths.

  Note this never made a rebuild fail: a unit that will not start makes
  `switch-to-configuration` exit **4**, meaning "activated, some unit failed".
  The generation was live and correct throughout.

### Added

- **`preflight --update-vendored`** bumps the version+hash-pinned upstream
  binaries (`pkgs/update-vendored.nu`) as part of a rebuild, after GC and
  before the switch; `--check` under `--dry`. Until now `preflight` only
  nagged monthly to run the script by hand. `--update-all` implies it, so
  "update everything" also covers the pins `nix flake update` cannot move.

- **Output scale is pinned, and steppable.** niri's automatic scale picked
  1.25 for the ThinkPad's 1920x1080 panel (about 157 DPI), so the desktop
  was laid out as 1536x864 and looked oversized. The Niri config now pins
  `eDP-1` to `scale 1.0`, and `Mod+Shift+Minus` / `Mod+Shift+Equal` step
  the focused output one rung along 1.0/1.25/1.5/1.75/2.0 through
  `steelbore-output-scale`, a Nushell helper over `niri msg output`. That
  IPC change is temporary by design, forgotten on the next config reload,
  which is why the persistent value lives in the config block.

- **Firefox, from nixpkgs.** `programs.firefox.enable` in the browsers bundle.
  It had been commented out in favour of the Flathub build, which was itself
  never enabled, so no Firefox was installed at all. The Flatpak route was
  chosen on the assumption that a Firefox source build is too large under the
  march pin; that pin only exports compiler flags for user-driven builds and
  leaves the system nixpkgs alone, so the package substitutes from cache.

- **`jq` beside `jaq`.** `jaq` stays the preferred JSON processor; `jq` is
  the reference implementation, for scripts written against its exact
  semantics (`jaq` has no auto-vivification, for one).

- **`steelbore-vpn` — an AdGuard VPN inspector and teardown helper**, because
  `adguardvpn-cli disconnect` hangs indefinitely in TUN mode on this system.
  The client records the pid of its **sudo shim** in `vpn.pid`, then SIGTERMs
  that pid and polls until it exits; sudo-rs blocks SIGTERM there, so the
  signal parks in the pending set and the poll never ends (constraint #36).

  `steelbore-vpn tunnel stop` signals the **tunnel** instead, which does have a
  thread able to receive SIGTERM, so the client's own route teardown runs. The
  order matters: killing the shim first — the one thing an unprivileged user is
  permitted to do — makes `disconnect` return "VPN stopped" while leaving the
  tunnel orphaned to init with `tun0` still up.

  `tunnel list` shows the blocked/pending signal pair that explains the hang,
  and `tunnel status` checks the route script against the contract the client
  enforces. Both are unprivileged; only `stop` needs root.

- **SCRIPT-mode routing for AdGuard VPN TUN connections.** A root-owned,
  mode-0700 route script installed declaratively at the path the client
  expects, so TUN mode carries traffic *and* leaves systemd-resolved's DoT +
  DNSSEC alone — the two goals that `AUTO` and `NONE` each satisfy only one of.

  This replaces a `Tunnel routing mode: none` setting under which the VPN
  installed no routes at all: connected, `tun0` present, and every packet still
  going out the physical interface (constraint #37).

  The mode itself lives in the client's encrypted config and cannot be
  declared, so it stays a one-time `adguardvpn-cli config set-tun-routing-mode
  script`. `steelbore-vpn tunnel status` reports whether the script is usable,
  so the two halves cannot silently drift apart.

### Changed

- **3-finger touchpad swipe switches workspaces under COSMIC**, matching niri.
  cosmic-comp bound 4 fingers to workspace switching and 3 to nothing — its
  3-finger arm is a literal upstream `// TODO: 3 finger gestures` returning
  `None`. An overlay makes 3 share the 4 arm, so 4-finger keeps working.

  Unifying on **3** rather than 4 loses nothing: moving niri to 4 would collide
  with its Overview gesture and would also be a source patch, of the
  compositor whose 4-finger arm is already useful.

  **Cost:** cosmic-comp builds from source (~22 min), losing the binary cache.
  `doCheck = false` is required, not a nicety — `buildPhase` finishes in
  ~21m30s and then `cargoCheckHook` recompiles the crate at `-j 8` to run
  upstream's tests, which exhausted memory twice on this machine (the first
  attempt let the kernel OOM-kill both browsers). Same remedy as `nil`
  (constraint #13). Upstream's tests say nothing about a gesture patch and
  Hydra has already run them.

### Added

- **`su` now reminds you to use `sudo -i`, in every shell.** One POSIX helper
  (`steelbore-su-guard`) bound in bash, Brush, Nushell and Ion, so the message
  and its reasoning live in exactly one place and cannot drift. Answering `y`
  runs `su` as before.

  It is a **reminder, not a gate**: with no TTY, or with `STEELBORE_SU_OK=1`,
  it execs the real `su` straight through, so scripts, units and pipes behave
  exactly as before. `command su` (bash/Brush) and `^su` (Nushell) also bypass
  it.

  A PATH wrapper would have needed no shell bindings at all, and cannot work
  here: `/run/wrappers/bin` is first in the session PATH, so nothing in a
  profile can shadow the setuid `su`. See AGENTS.md constraint #34, which also
  records that Brush reads `~/.bashrc`, that Ion's `fn` is fixed-arity so Ion
  needs an `alias`, and that Nushell needs `def --wrapped` plus `^`.


- **`steelbore-cosmic-unmax`** — the COSMIC counterpart to
  `steelbore-niri-unmax`, reverting clients that maximize themselves right
  after opening. COSMIC exposes no setting for this, and it is the client's
  request that cosmic-comp is honouring, so no window rule can refuse it.
  A Rust Wayland client using `zcosmic_toplevel_manager_v1.unset_maximized`,
  run as a user service on `cosmic-session.target`.

  The three protocol XMLs are vendored and compiled with `wayland-scanner`, so
  the crate resolves from crates.io alone rather than needing a
  `cargoLock.outputHashes` entry for the `cosmic-protocols` git repository.

  One bug worth recording, found by running it against a live COSMIC session
  rather than by reading it: `first_seen` is set when the toplevel handle is
  created, which for windows that were *already open* is daemon startup — so
  every one of them looked freshly appeared, and a window maximized hours
  earlier would have been unmaximized seconds after login. Pre-existing
  toplevels are now settled after one initial Wayland roundtrip.


- **Android support: `steelbore.hardware.android` + a `nix develop .#android`
  devShell.** The module installs `pkgs.android-tools` and accepts the SDK
  licence; the SDK itself stays out of the system closure and lives in the
  devShell, because platform and build-tools versions belong to a project
  rather than to a machine.

  Notably **not** `programs.adb.enable` — that option has been removed and now
  fails evaluation, since systemd 260 handles uaccess automatically. No
  `adbusers` group, and no re-login needed. Versions were read out of
  androidenv's pinned `repo.json` rather than guessed: platforms `35`/`36`
  (API 37 does not exist there) and build-tools `37.0.0`.
- **Waydroid: `steelbore.services.waydroid`.** Android apps in an LXC container
  against the host kernel — for running apps and testing your own without a
  handset. The counterpart to `steelbore.hardware.android` above, which is the
  *device* half (adb to a real phone); neither needs the other. The usual NixOS blocker does not apply here: the XanMod kernel
  already has `CONFIG_ANDROID_BINDER_IPC=y` and `CONFIG_ANDROID_BINDERFS=y`
  built in, so no extra module packages are needed.

  Wayland-only — works under Niri, GNOME, COSMIC and Plasma-Wayland, and **not**
  under LeftWM, which is an X11 startx session with no Waydroid backend. The
  Android system image is a one-time `sudo waydroid init`, a multi-hundred-MB
  download that no NixOS option fetches for you.

### Changed

- **The fingerprint reader no longer autosuspends.** It sat at
  `power/control = auto` with a 2 s delay, and the vfs0090 firmware does not
  survive being woken mid-scan — it drops off the USB bus and re-enumerates.
  Measured within a single second on 2026-09-08: kernel `usb 1-9: USB
  disconnect`, fprintd `device was disconnected`, cosmic-greeter's `pam_fprintd`
  release failure, then a fresh enumeration. The user-visible symptom was the
  COSMIC lock screen showing "place your finger on the reader" and withdrawing
  it before a finger could arrive. A udev rule pins `power/control="on"` for
  `06cb:00bd`.

- **`cosmic-greeter` keeps fingerprint.** It was initially classified as a
  session-entry path and denied, which would have removed the only fingerprint
  surface actually in use. On this host greetd is the display manager, so
  cosmic-greeter is *only* the COSMIC lock screen — where the 11400/12200
  inversion is harmless, exactly as for `gtklock`. The classification now
  follows `services.displayManager.cosmic-greeter.enable`, so it returns to
  `fprintDeny` by itself if it ever becomes the greeter.

- **Fingerprint is now an explicit allow/deny policy, not an inherited
  default.** `security.pam.services.<name>.fprintAuth` defaults to
  `services.fprintd.enable`, which had silently placed `pam_fprintd` in **28 of
  32** PAM services — including `chsh`, `chfn`, `chpasswd`, `useradd`,
  `userdel`, `usermod`, `group*`, `su` and `runuser`, none of which anyone
  chose. `modules/hardware/fingerprint.nix` now states two lists and applies
  them with `lib.genAttrs`, cutting the surface to **8**: `sudo`, `sudo-i`,
  `polkit-1`, `gtklock`, `swaylock`, `xlock`, `vlock`, `kde-fingerprint`.

  **Behaviour removed:** TTY `login` no longer accepts a fingerprint. That is
  deliberate — `login` carries `pam_gnome_keyring` at PAM order 12200 while
  `pam_fprintd` is `sufficient` at 11400, so a fingerprint TTY login minted a
  session whose keyring stayed locked, with no `Mod+Shift+U` available to
  repair it. Same reasoning already applied to `greetd`; `cosmic-greeter` is
  covered too. `passwd` and `chpasswd` are refused because authenticating by
  fingerprint never populates `PAM_OLDAUTHTOK`, leaving `pam_gnome_keyring`
  unable to re-key the very keyring it is there to re-key.

- **`steelbore-keyring-unlock` no longer replaces the keyring daemon.** It
  piped the password into `gnome-keyring-daemon --unlock --replace`, and
  `--replace` *kills* the PAM-seeded daemon and takes over
  `org.freedesktop.secrets` — vaporising the `Secret.Session` object of every
  connected client, which is exactly the shape of the "No such secret item at
  path" failure its own probe was written to detect. It now drives the
  Secret Service `Unlock` prompt over D-Bus and never touches the password at
  all; `gcr-prompter` collects it. The old dmenu-bar password prompt is gone
  with it — its UI shape was indistinguishable from a phishing prompt.

### Added

- **`steelbore-keyring-check`** — read-only keyring diagnosis, split out of
  `steelbore-keyring-unlock`, spawned ~5 s into every Niri and LeftWM session.
  Exit `0` ok / `2` locked / `3` missing-or-wrong `default` alias / `4`
  dangling items. It fixes two real bugs in the old inline validation: a
  *missing* alias reported success (the empty `locked` string simply failed the
  `= "true"` test and fell through), and the alias's **identity** was never
  checked at all — only its lock state — so a `default` pointing at the wrong
  collection passed silently.

- **Polkit authentication agent under LeftWM.** LeftWM spawned none, so every
  polkit-mediated action failed there with no dialog — including
  `fprintd-enroll`, which needs `net.reactivated.fprint.device.enroll`. Added
  to `leftwm-session-inner` rather than the theme's `up` script, because `up`
  re-runs on every `LoadTheme` and would accumulate one agent per load.

- **gcr 3 prompter pinned.** `modules/core/keyring.nix` declares
  `services.dbus.packages = [ pkgs.gcr ]` and asserts the major version.
  `pkgs.gcr_4` ships **no** `gcr-prompter`, so an upstream migration would
  otherwise remove every keyring dialog with no error to explain it.

- **Vendored skill renamed: `spacecraft-standard-constitution` →
  `spacecraft-steelbore-standard`** (Steelbore Standard v1.49, Construct PR
  #42). The `pkgs/sync-skills.nu` allow-list is updated — without it the
  skill would silently stop being vendored — along with
  `.github/copilot-instructions.md`, the vendored bundle directory (refreshed
  to the v1.49 content it will re-sync to), and the cross-references inside
  the other vendored skills. `flake.lock` still pins a pre-rename Construct
  rev; the next `sync-skills` run after a flake bump regenerates the vendored
  tree verbatim.
- **Vacuum, Engram and crates-mcp are declarative.** All three were
  `cargo install` builds under `~/.cargo/bin`, so a fresh machine reproduced
  none of them. The Engram case was the sharp one: `mcp-servers/mcp.toml`
  registers that server as `command = "engram"`, resolved by *bare name on
  PATH*, so whatever cargo last built from an uncommitted working tree was
  literally what every MCP host spawned.
  - `vacuum` and `engram` join as `github:` flake inputs, threaded through
    `extraSpecialArgs` and installed user-scoped in `home.packages` — their
    state and config are entirely `$HOME`-side. Vacuum's own `nixosModule` is
    deliberately unused: its whole body is `environment.systemPackages`, which
    would put the binary in the system profile while the `roots` bounding its
    deletions stayed in one user's `$HOME`.
  - Engram had no `flake.nix` at all; one was written upstream (with the
    `srcOverride` idiom and a packaging version-skew fix) and the repo — the
    only private one among the inputs, which is why `github:` first 404'd —
    was made public like the rest.
  - `crates-mcp` is third-party, so it is packaged in `pkgs/` and pinned by
    version + hash rather than by rev. Its four live network tests against
    crates.io and docs.rs are skipped by name; the five offline ones still
    gate the build.

  Every binary `mcp.toml` resolves by bare name now comes from Nix.

### Fixed

- **A documented rule was unreadable from everywhere but one directory.**
  Engram's `--db` default is the bare *relative* path `engram.db` with no XDG
  fallback, so any run that did not pass `--db` minted a fresh, empty store in
  the current directory. Two had accumulated, and
  `skill-description-1000` — which `/spacecraft-software/CLAUDE.md` documents
  as readable via `engram rule list --scope spacecraft-software` — existed
  *only* in `/spacecraft-software/engram/engram.db`. The rule is back in the
  real store, both strays are deleted, and `ENGRAM_DB` now pins the path so
  the footgun cannot fire again. The store also moved off `~/.gemini/`, which
  was never Gemini-specific — just wherever the first harness registered it.

### Added

- **The system theme is now declared to running applications** (Standard
  §11.6.4, §11.6.5). `theme.nix` has re-themed this machine from one word for a
  long time, but only at *build* time: every terminal, both bars, the TTY and
  greetd get their colors baked into generated config, and
  `modules/theme/default.nix` exported per-role hex and never the slug. A
  program started afterwards could see individual colors and still not learn
  which theme was active, nor whether a high-contrast or mono sibling was in
  force. §11.6.5 makes closing that the OS's obligation.
  - `modules/theme/declaration.nix` (new) — options under `steelbore.theme.*`,
    rendering `/etc/steelbore/theme.toml`, exporting `SPACECRAFT_THEME`, and
    installing the advisory registry at `/etc/steelbore/themes.json`.
  - `environment.sessionVariables`, not `environment.variables`:
    `/etc/set-environment` is sourced by login shells but not by systemd user
    services or graphical `.desktop` launches, and §11.6.5 requires the export
    to reach graphical sessions.
  - The slug keeps exactly one source. `default.nix` sets
    `steelbore.theme.active = mkDefault steelborePalette.meta.slug` rather than
    re-importing `theme.nix`, so `theme try <slug>` — which deliberately builds
    a palette the file does not name — stays correct for free.
  - `lib/palette.nix` gains `meta.polarity`, `meta.pair` and a `resolution`
    attrset. `steelbore.toml` carries `[resolution.*]` only from 3.2.0 and the
    `construct` input is pinned, so the table is used when present and derived
    from the canvas otherwise. Verified against the currently pinned
    `construct`, which predates 3.2.0: the fallback yields identical answers, so
    nothing breaks in the window before `nix flake update construct`.
  - `flake.nix` hoists the theme registry into the outer `let` so `theme list`
    and `/etc/steelbore/themes.json` are one definition, and adds per-entry
    `polarity`/`pair` plus top-level `light`/`dark`.
  - `theme now <slug>` writes the per-user declaration, so §11.6-aware
    applications switch with **no rebuild** (§11.6.5's closing SHOULD).
    `theme now --clear` drops it.

### Fixed

- **The desktop was unconditionally dark regardless of the declared palette**
  (Standard §11.6.5). `color-scheme`, `gtk-theme`, `icon-theme` and the Qt style
  were hard-coded to their dark variants in `users/mj/desktop-theme.nix`, which
  was right for every palette except one: `steelbore-navywhite` is light-canvas
  (§11.3.4), so a NavyWhite system told toolkits `prefer-dark` — the precise
  inconsistency §11.6.5 forbids. Third-party applications read only the platform
  preference, so they rendered dark chrome around a light interface. All four now
  follow `steelborePalette.meta.polarity`.

- **`STEELBORE_THEME="true"` retired** from `home.nix` and
  `users/mj/shell.nix`. Nothing anywhere read it, and Standard §11.6.4 now names
  it as *not* a Standard interface — the theme variable carries a **slug**, so a
  boolean under a confusable name would make `STEELBORE_THEME=true` resolve to a
  theme that does not exist and fall through in silence. `PRD.md` documented it
  as `SPACECRAFT_THEME = true`, which matched neither the old code nor §11.6;
  corrected.

- **`reuse lint` passes again — 320/320, zero invalid expressions.** It had been
  failing at 316/319 with two invalid SPDX expressions, and the failure was
  invisible in normal use: `nix flake check --no-build` only *evaluates*
  `checks.reuse-lint`, so the derivation was never built and the gate never
  fired. Four causes, all pre-existing:
  - `pkgs/steelbore-niri-unmax/`'s `.gitignore` and `Cargo.lock` were missing
    from `REUSE.toml` — its sibling `steelbore-audio-led` and `bravais-mcp` were
    both listed, this package was simply never added.
  - `pkgs/steelbore-niri-unmax/Cargo.toml` carries an inline license tag but no
    copyright, and was missing from the stanza that supplies one.
  - `.github/skills/spacecraft-cli-standard/references/testing-compliance.md`
    quotes <!-- REUSE-IgnoreStart -->`rg -L 'SPDX-License-Identifier: …'`<!-- REUSE-IgnoreEnd --> in a compliance table, and REUSE
    reads to end of line, so it parsed the rest of the table cell as the file's
    license expression. Under the `closest` precedence that vendored tree uses,
    an invalid in-file expression beats `REUSE.toml`. Fixed with a **path-scoped**
    `precedence = "override"` rather than by editing the file (a synced copy —
    `REUSE-Ignore` comments would drift from upstream and be overwritten) and
    scoped to that one path rather than all of `.github/skills/**`, because a
    blanket override would flatten `microsoft-rust-guidelines`' upstream
    "GPL-3.0-or-later OR MIT" and credit the wrong holder (§4.2).
  - This changelog tripped the same scanner quirk in the entry that *documented*
    it; the quoted command is now wrapped in `REUSE-Ignore` markers.

  Also noted while fixing: `pkgs/steelbore-niri-unmax/src/main.rs` was passing
  only by accident — `main.rs` prints `Copyright (C) 2026 …` in its `--version`
  output and REUSE read that string as the file's copyright notice. It is now
  covered deliberately, so rewording a `println!` cannot silently break
  compliance.

- **`pkgs/update-vendored.nu` no longer abandons the run on the first
  failure.** `nix build` raising inside `update-one` propagated out through
  the `each` in `main`, so one broken package silently skipped every package
  after it in the list. This was not theoretical: claude-desktop 1.24012.11
  failed to build, and the other six packages were never attempted — the run
  looked like it had simply finished.
  - `nix build` is now `try { … ; true } catch { false }`, reporting
    `action: "build failed"` rather than raising.
  - Each package's dispatch in `main` is wrapped in its own `try`/`catch`, so
    an upstream 404, a moved release asset, or a prefetch timeout costs that
    one package instead of the rest of the list (`action: "error: …"`).
  - Failures are re-listed in a summary block after the table, because a bad
    row is easy to miss in an eight-row summary.
  - On a build failure the version/hash rewrite is deliberately **left in
    place**: the bump is nearly always correct and the packaging is what needs
    fixing, so the modified file is the starting point for that fix. The
    summary says so and points at `git diff`.
  - The script still exits zero; `rebuild`'s monthly `--check` nag depends on
    that. Revisit if this is ever wired into CI.

- **claude-desktop 1.24012.11 build failure.** Upstream renamed the desktop
  entry from `claude-desktop.desktop` to the reverse-DNS app ID
  `com.anthropic.Claude.desktop` (matching `StartupWMClass` so docks group
  windows correctly), and `installPhase` hardcoded the old path. The binary,
  icons and `Exec=` are unchanged. Now installed by glob
  (`install -Dm644 -t $out/share/applications usr/share/applications/*.desktop`)
  rather than re-hardcoding the new name, so the next rename cannot break the
  build either — nothing in this repo refers to the entry by filename.

- **Ollama's pinned version is no longer restated in five places.** The
  0.31.1 → 0.32.5 bump orphaned hardcoded version strings in
  `modules/services/ollama.nix`, `hosts/common.nix`, `modules/packages/ai.nix`,
  `PRD.md` and `TODO.md`. Rewritten to point at `pkgs/ollama/package.nix` as
  the single source of truth instead of naming a version that goes stale on
  every bump.

### Changed

- **Vendored binaries bumped** — ollama 0.31.1 → 0.32.5, goose-desktop
  1.43.0 → 1.45.0, opencode-desktop 1.18.4 → 1.18.12, github-copilot-app
  1.0.9 → 1.1.3, browseros 0.46.0 → 0.47.18, claude-desktop 1.18286.0 →
  1.24012.11. chrome-remote-desktop and adguardvpn-cli were already current.
  All build; the `bravais-thinkpad` toplevel builds with them.

### Added

- **Alpaca (`com.jeffser.Alpaca`, Flathub)** — GTK4/libadwaita GUI client for
  Ollama, GPL-3.0-or-later. It was already present in
  `modules/packages/flatpak.nix` but commented out under a note reading
  "DISABLED with Ollama", which had gone stale: the Ollama service is enabled
  again (`hosts/common.nix`, `steelbore.services.ollama.enable`). Flatpak
  rather than nixpkgs per the delivery policy — a sandbox-friendly GTK app
  Flathub ships ahead of the nixpkgs copy.
  - Operational note recorded in the module: Alpaca can manage its **own**
    bundled Ollama instance, but this host already runs one as a system
    service on `127.0.0.1:11434`. Point Alpaca at that instance rather than
    letting it start a second one — two servers compete for the same models
    and RAM.

- **AdGuard VPN CLI** (`pkgs/adguardvpn-cli/`, wired into
  `modules/packages/networking.nix`) — the inventory in `Packages.md` has
  listed it since the v0 rewrite, but it was never installed, and the note
  filing it under "available in nixpkgs" was wrong: neither 26.05 nor
  nixos-unstable package it. They ship `adguardhome` (a network-wide DNS
  blocker) and `adguardian` (a TUI for that), which are different products
  from the VPN client. So the official release tarball is vendored.
  - Unlike every other vendored binary here, this one needs **no
    `autoPatchelfHook` and no `buildInputs`** — upstream ships a fully static
    ELF, so it runs unmodified on NixOS. The derivation is an unpack plus two
    `install` calls. `dontStrip` is set so the shipped detached signature keeps
    matching the binary, and an `installCheckPhase` runs `--version` inside the
    sandbox (under a scratch `HOME`, since first run creates a data directory)
    to prove the static claim at build time rather than at first use.
  - Unfree (proprietary AdGuard EULA); `allowUnfree` is already set in
    `modules/core/nix.nix`, so no gate change was needed.
  - **TUN mode conflicts with `modules/core/dns.nix`.** It opens `/dev/net/tun`
    and rewrites `/etc/resolv.conf`, which systemd-resolved owns here while
    running DNS-over-TLS + DNSSEC — so a TUN connection displaces that
    encrypted resolver. `adguardvpn-cli config set-mode SOCKS` needs no
    privileges and leaves resolved alone. TUN mode needs `sudo`, or a
    `security.wrappers` entry granting `cap_net_admin`, because a store path
    cannot carry file capabilities.
  - The built-in `update` / `check-update` subcommands cannot write to the
    read-only store. `pkgs/update-vendored.nu` gains an eighth entry instead;
    its `up-github` helper grew optional `tag_pattern` / `strip_suffix`
    parameters because upstream tags read `v1.7.12-release` while the version
    string is `1.7.12`. Existing callers are unaffected — both parameters
    default to the previous behaviour.

- **`mcpctl` is now a declared flake input** — `mcp-servers`
  (`git+file:///spacecraft-software/mcp-servers`), installed into
  `home.packages`. It was previously installed imperatively via
  `nix profile install`, which a fresh machine would not reproduce, and
  `rebuild`'s MCP drift probe compensated by hunting for it on `PATH` and
  falling back to a `cargo build --release` artifact. That probe now calls it
  by store path, so the fallback and the "mcpctl not built" branch are gone;
  a failing probe reports its stderr instead of being silently skipped.
  - `git+file:` rather than `path:` deliberately: a path input is
    content-addressed and drifts its NAR hash on every source edit (constraint
    #10 — the reason the five local Rust-app path inputs were dropped). A git
    input pins a rev, so the working tree can change freely and only
    `nix flake update mcp-servers` moves it. The trade-off is that `git+file:`
    sees **committed** content only, so an mcpctl change must be committed
    before a Bravais rebuild picks it up.
  - **Action required once:** `nix profile remove mcpctl`. `~/.nix-profile/bin`
    precedes `/etc/profiles/per-user/mj/bin` on `PATH`, so until the imperative
    copy is gone it shadows the declarative one for interactive use.

- **`theme.nix`, local themes, and a `theme` command** — the palette was already
  swappable, but not conveniently: the knob sat at line 135 of a 380-line
  `flake.nix`, trying a theme meant editing a tracked file, and every palette
  came from Construct's upstream TOML with nowhere to put your own.
  - The active theme moved to **`theme.nix`** at the repo root — a four-line file
    whose only job is naming it.
  - **`themes/<slug>.nix`** adds local themes. Either derive from a registered
    palette (`{ base = "steelbore"; accent = "#FF8A3D"; }`) or bind the roles
    outright. They resolve through the same path as registered palettes, so they
    inherit role completion, the hue-derived ANSI map and xterm-256 handling.
    Unknown role names, malformed hex, missing required roles and unknown `base`
    slugs are all rejected at eval time — previously a typo'd role was silently
    ignored and a bad hex failed deep inside the color converter naming neither
    the file nor the token.
  - Every selectable theme gets a buildable system at
    **`themeSystems.<system>.<slug>`**, so a theme can be applied with nothing in
    the repo changing. These are deliberately *not* `nixosConfigurations`
    entries: `nix flake check` force-evaluates every one of those, and a full
    system costs ~1.9 GB in the evaluator plus ~1.3 GB for each additional one
    held alongside it — fifteen variants needed ~23 GB and were OOM-killed on a
    31 GB machine, taking an unrelated process with them. As a non-standard
    output they stay lazy: the check skips them with a warning (3.4 GB peak,
    ~100s) and only the theme you build is ever evaluated. `theme try`
    consequently activates the way `nixos-rebuild` does internally — set the
    system profile, then `switch-to-configuration switch`.
  - **`theme list` / `show` / `set` / `try`** (Nushell, beside `rebuild`). Reads
    a new `theme-registry` package output — every theme resolved to JSON — which
    evaluates only the palette library, so `theme list` is instant where walking
    `nixosConfigurations` costs about a minute per theme. `list`/`show` print
    truecolor swatches rather than returning a table, because Nushell strips ANSI
    inside table cells; `theme registry` remains the structured, pipeable view.
  - The `bravais` alias now points at `nixosConfigurations.bravais-thinkpad`
    instead of calling `mkBravais` a second time, dropping a full duplicate
    evaluation from `nix flake check`.

### Changed

- **Palette is now the Standard §11 family, and switchable** — Standard v1.35
  turned §11 from a single palette into a family of seven adoptable palettes
  and renamed the six-token palette Bravais shipped to *Steelbore Classic*.
  Bravais named those colors by brand (`steelborePalette.moltenAmber`) in 428
  places, so changing palette meant editing all 428. §11.1 requires references
  to go through *role* tokens precisely so the palette can be swapped without
  touching consumers; that indirection now exists. `lib/colors.nix` became
  `lib/palette.nix`, which selects a member by slug and resolves it to a
  complete role record, reading values out of the canonical `steelbore.toml`
  shipped by the `construct` input rather than restating them (§11.4). Roles a
  palette omits resolve through a fallback chain (`info` → `structure`,
  `surface` → `background`, `warning` → `error`, `focus` → `success`), so
  consumers never branch on which palette is active. Switching the whole
  system — ~15 terminals, both bars, every WM, the TTY console, greetd — is one
  word in `flake.nix`.

- **Adopted Steelbore Modern** (`steelbore`, the Standard default) in place of
  Classic. Text moves from Molten Amber to Platinum Mist on the same Void Navy
  canvas, with Plasma Orange accents, Pulse Violet structure and a real
  Plasma Magenta warning role distinct from Mars Red error. `SPACECRAFT_WARNING`
  had been carrying the *error* color — a six-token palette had no separate
  warning — and is now correct, with `SPACECRAFT_ERROR`, `SPACECRAFT_SURFACE`
  and `SPACECRAFT_STRUCTURE` added.

- **16-color ANSI mapping is derived, not hand-collapsed.** It also existed
  twice — in `lib/terminal-theme.nix` and `modules/theme/default.nix` — kept in
  step by hand; it is single-sourced in `lib/palette.nix` now. `red` and `green`
  stay pinned to the error and success roles (every terminal reads them that
  way), and the remaining color slots go to whichever role token sits nearest
  the slot's canonical hue. A fixed role→slot table could only ever be
  hue-correct for one palette — Classic's `accent` is Steel Blue where Modern's
  is Plasma Orange — so the assignment is measured per palette instead. Slots
  still collide where a palette genuinely lacks a hue (Modern has no cyan), but
  nothing is collapsed by hand. Applied to Classic the derivation reproduces the
  previous hand-written mapping exactly.

- Bumped `actions/checkout@v4` → `@v5` in all four workflows; v4 targets the
  deprecated Node 20 and was annotating every run.

### Added

- **nil Nix LSP** — `github:UnbreakableMJ/nil` flake input (fork of
  oxalica/nil), threaded through `specialArgs`/`extraSpecialArgs`, installed
  system-wide via `modules/packages/development.nix`, and used in the
  devShell (replacing the previous `nixpkgs.legacyPackages` nil reference).
- **steelbore-kbd-light-cycle** — cycles `tpacpi::kbd_backlight` 0→1→2→0
  for the ThinkPad T490s `XF86KbdLightOnOff` hotkey (F11 in hotkey mode).
  Rootless via the brightnessctl udev ACL (`input` group).
- **steelbore-osd** — dunstify-based X11 OSD wrapper for LeftWM (swayosd is
  Wayland-only). Handles volume-up/down/mute, mic-mute, brightness-up/down
  with progress-bar popups (replace-id → HUD feel).
- **LeftWM multimedia/hardware hotkeys** — 13 XF86 binds mirroring Niri:
  volume up/down/mute, mic-mute, media play/next/prev, brightness up/down,
  keyboard-backlight cycle, Bluetooth + airplane radio toggles, and
  keybinding help (`Mod+Shift+Slash` → `rofi -dmenu` over
  `~/.config/leftwm/keybinds.txt`).
- **Shared helper wrappers** — `steelbore-bt-toggle`,
  `steelbore-airplane-toggle`, `steelbore-caffeine`, and the new
  `steelbore-kbd-light-cycle` + `steelbore-osd` moved to
  `modules/desktops/shared.nix` (gated on `niri.enable || leftwm.enable`)
  so both WMs get them. `brightnessctl` udev rule also moved here so
  LeftWM gets the same rootless backlight ACL as Niri.
- **steelbore-bt-state** — single source of truth for the Bluetooth
  indicator. Emits `off | on | connected` by combining the rfkill
  soft-block check with a `bluetoothctl info` walk of paired devices.
  Consumed by both Eww bars (the `bt`/`bt_state` defpolls) and the
  toggle OSD so the icon, color, and notification stay consistent.
- **nix-ld enabled** (`programs.nix-ld.enable = true` in
  `modules/packages/development.nix`) — allows running unpatched dynamic
  binaries (npm packages, Python wheels with native extensions, VS Code
  server, pre-built toolchains).
- **Adit flake input placeholder** in `flake.nix` — commented-out `adit`
  input with activation checklist for when Adit (Spacecraft Software's
  universal SSH_ASKPASS helper) ships its flake.

### Changed

- **Eww indicator icons overhauled (Niri + LeftWM)** — all status-bar
  glyphs now resolved from the installed JetBrainsMono Nerd Font v3.4.0
  cmap (verified codepoints, not guessed):
  - **Bluetooth** — three-state: `nf-md-bluetooth_off` (red) when
    soft-blocked, `nf-fa-bluetooth` (dim steel blue) when on but idle,
    `nf-md-bluetooth_connect` (green) when a paired device is linked.
    The old single `mdi-bluetooth` glyph is gone; the CSS grew a
    `bt-connected` class.
  - **Network** — `nf-fa-wifi` (wireless), `nf-fa-ethernet` (wired),
    `nf-fa-plane` (red when down). Replaces the v2-era `mdi-wifi` /
    `mdi-ethernet` / `mdi-lan-disconnect` codepoints, which point at
    the wrong glyphs under Nerd Font v3.
  - **Caffeine indicator** — new bar widget mirroring the
    `steelbore-caffeine` toggle: `nf-md-coffee_outline` (green) when
    staying awake, `nf-md-coffee_off` (red) when idle. Reads the
    `XDG_RUNTIME_DIR/steelbore-caffeine.active` flag file every 3 s.
  - **Metric labels** — the `CPU` / `RAM` / `BAT` words are replaced by
    `nf-oct-cpu`, `nf-fa-memory`, and `nf-md-battery` glyphs (the
    percentage text and amber/red threshold colors are unchanged).
- **Bluetooth toggle OSD** — the toggle-off branch now fires with
  `dunstify -u critical`, so dunst renders "Bluetooth Off" in the red
  oxide urgency palette (frame + foreground) just as prominently as the
  toggle-on message. The off event is no longer a quiet blue notification.

### Fixed

- **Antigravity loading stale Construct skills** — `spacecraft.construct.agentPaths`
  omitted Gemini entirely on the assumption that "Gemini reads `~/.agents/`
  directly". That holds for Gemini CLI, but Antigravity scans
  `~/.gemini/config/skills` (via the `~/.gemini/antigravity/skills` symlink),
  which was an unmanaged hand-copy last refreshed 2026-05-27. Every one of its
  16 skills had drifted, 26 skills were missing, and 2 removed ones
  (`spacecraft-standard`, since renamed `spacecraft-standard-constitution`;
  `android-intent-security`, moved into `android-skills/`) were still being
  served — which is why Antigravity kept citing "SFRS", a term the Construct
  repo replaced with "Dual-Mode Self-Documenting CLI Standard". Added
  `.gemini/config/skills` to `agentPaths` so the activation script replaces the
  stale directory with a symlink to `~/.agents/skills`.

- **Copilot reading stale Construct skills** — `.github/skills/`, which the
  GitHub Copilot coding agent, Copilot CLI and the VS Code agent mode all load,
  was a hand-vendored copy last refreshed 2026-05-20. Eight of its ten skills
  had drifted from Construct and two no longer existed upstream under those
  names (`rust-guidelines`, since split into `microsoft-rust-guidelines` and
  `spacecraft-rust-guidelines`; `spacecraft-standard`, renamed
  `spacecraft-standard-constitution`). Same failure as the Antigravity entry
  above, in the one place the `agentPaths` symlink cannot reach it: the cloud
  agent gets a plain `git clone`, with no Nix store and no flake input to
  resolve, so these skills genuinely have to be vendored. Replaced the hand-copy
  with `pkgs/sync-skills.nu`, which materialises the directory from the
  `construct` rev already pinned in `flake.lock` — the same rev Home Manager
  installs into `~/.agents/skills`, so local and cloud agents now read
  byte-identical skills — plus a `Skills Drift` workflow running its `--check`
  mode, so a stale copy fails CI instead of quietly mis-instructing the agent.
  The vendored set went 10 → 13: both orphans resolved to their upstream
  successors, and `spacecraft-nix-guidelines`, `spacecraft-nu-guidelines` and
  `spacecraft-rust-guidelines` were added — the three that match what actually
  gets written in this repo.

- **REUSE mis-crediting vendored Microsoft prose** — the blanket `.github/**`
  annotation in `REUSE.toml` is `precedence = "aggregate"`, so once the
  refreshed `microsoft-rust-guidelines` brought in files tagged
  `GPL-3.0-or-later OR MIT` / `(C) Microsoft Corporation`, REUSE flattened that
  `OR` into an aggregate and named Mohamed Hammad a copyright holder of
  Microsoft's text — contrary to Standard §4.2, which requires
  third-party-derived artifacts to preserve their upstream license. Added a
  `.github/skills/**` stanza with `precedence = "closest"` so a vendored file's
  own header wins wherever it has one, and `LICENSES/MIT.txt` for the MIT text
  now in-tree. (`reuse lint` still reports one invalid expression in
  `spacecraft-cli-standard/references/testing-compliance.md` — an upstream
  Construct bug, a table cell quoting <!-- REUSE-IgnoreStart -->`rg -L 'SPDX-License-Identifier: …'`<!-- REUSE-IgnoreEnd --> that
  the scanner reads as a real tag. It predates this change.)

- **Eww bar not rendering (both Niri and LeftWM)** — three yuck escaping
  bugs introduced during the Phase D split:
  1. `printf "%d"` → `printf \"%d\"` — bare inner quotes closed the yuck
     string; eww 0.6.0 rejected with "Invalid token" and the bar never
     loaded.
  2. `\xEF\x8A\x93` → `\\xEF\\x8A\\x93` — yuck stripped a lone backslash
     from `\x`, so Nerd Font glyphs rendered as literal "xEFx8Ax93" text.
     Doubling the backslashes passes `\x` through to the shell printf.
  3. `''${IF}` → `\''${IF}` — yuck interpreted `${IF}` as a yuck variable
     reference; prefixing with `\` (→ `\$` in yuck) passes it through to
     the shell as a bash variable.
- **Nushell `rebuild` command broken** — `$nu.home-path` renamed to
  `$nu.home-dir` in Nushell 0.112.2; the vendored-binary stamp check
  failed with `column_not_found` on every invocation.
- **F11 key mapped to hotkey-overlay** — the T490s F11 hotkey glyph is the
  keyboard-backlight toggle (`XF86KbdLightOnOff`), not a literal F11 key.
  Removed the `F11 { show-hotkey-overlay; }` bind; added
  `XF86KbdLightOnOff → steelbore-kbd-light-cycle`.
- **Mic mute** — `XF86AudioMicMute` now calls `wpctl set-mute
  @DEFAULT_AUDIO_SOURCE@ toggle` (swayosd's `--input-volume mute-toggle`
  is a no-op on this PipeWire build); the `steelbore-audio-led` daemon
  lights `platform::micmute` once wpctl flips the mute state.
- **Ptyxis `tty: ttyname error: No such device`** — removed
  `use-custom-command` / `custom-command` from the Ptyxis dconf profile.
  VTE now resolves the login shell via `getpwuid()` (nushell, set
  system-wide) and connects it to the PTY correctly.

### Changed

- **Eww config split into per-WM files** — the shared eww bar config
  (previously in `users/mj/niri.nix`) is now split into a Niri-specific
  config (`users/mj/eww.nix` with BT radio + network glyph defpolls) and a
  LeftWM-specific config (`modules/desktops/leftwm.nix` under
  `eww-leftwm/` with workspace tags via leftwm-state IPC, window title,
  and systray). `modules/login/default.nix` updated to launch
  `eww open bar --config ~/.config/eww-leftwm` for LeftWM sessions.
- **Dead ironbar config removed** — `ironbar/config.yaml` and
  `ironbar/style.css` blocks in `users/mj/niri.nix` were leftovers from the
  Phase D split; ironbar was never installed. Removed (~60 lines).
- **Per-machine host configurations.** `hosts/` is now one directory per
  physical machine. Shared host settings moved to `hosts/common.nix`;
  `hosts/bravais/` became `hosts/thinkpad/` (imports `../common.nix` +
  `./hardware.nix`, sets `networking.hostName = "bravais-thinkpad"` and
  pins `steelbore.hardware.intel.marchLevel = "v3"` — the i7-8665U is
  x86-64-v3 with no AVX-512, so the old v4 default would emit illegal
  instructions). `mkBravais` now takes `{ host, channel }` instead of
  `{ marchLevel, channel }`, and the 10-entry march × channel matrix is
  replaced by `bravais-thinkpad`, `bravais-thinkpad-unstable`, and a
  `bravais` alias → stable ThinkPad. Adding a machine = drop a
  `hosts/<machine>/` dir + two output lines in `flake.nix`.
- **Project renamed: Lattice → Bravais** (full name: *Steelbore OS
  Bravais*). The crystallography theme is preserved — a Bravais lattice
  is a kind of lattice — and every identifier follows: `mkLattice` →
  `mkBravais`, all 10 `nixosConfigurations` keys (`bravais`,
  `bravais-v{1..4}`, `bravais-unstable`, `bravais-unstable-v{1..4}`),
  `networking.hostName`, the working-tree path (`/steelbore/lattice` →
  `/steelbore/bravais`), the GitHub repo (`Spacecraft-Software/Lattice` →
  `Spacecraft-Software/Bravais`), all module headers, the greetd greeting
  (`STEELBORE :: BRAVAIS`), and every documentation file. `v0/` is
  intentionally left untouched as a frozen pre-flake snapshot of the old
  name; see `v0/README.md`.

## [2.1.0] — 2026-04-05

### Added

- **greetd + tuigreet login manager** — Professional graphical login replacing TTY-first boot
  - ISO 8601 date/time display (`%Y-%m-%d %H:%M:%S`)
  - Session memory (remembers last selected desktop)
  - Password asterisks for visual feedback
  - Steelbore branding in greeting message
  - PAM integration for GNOME Keyring

- **Steelbore themes for all terminal emulators**
  - Ghostty configuration (`/etc/ghostty/config`)
  - WaveTerm JSON configuration (`/etc/waveterm/config.json`)
  - Warp Terminal YAML theme (`/etc/warp/themes/spacecraft.yaml`)
  - COSMIC Term theme reference
  - Ptyxis dconf profile with full 16-color palette

- **USER_MANUAL.md** — Comprehensive user documentation
  - Complete Niri keybinding reference
  - Complete LeftWM keybinding reference
  - COSMIC and GNOME quick start guides
  - Terminal emulator comparison and usage
  - Shell configuration (Nushell aliases)
  - System administration commands
  - Troubleshooting guide
  - Quick reference card

- **Enhanced Niri keybindings**
  - Arrow key alternatives for all navigation
  - Workspaces 6-9 support
  - Mouse wheel workspace switching
  - Screenshot keybindings (Print, Mod+Print)

- **Enhanced home.nix XDG configurations**
  - User-level Ghostty config
  - User-level WezTerm config with tab bar theming
  - User-level Rio config
  - Ironbar status bar configuration

### Changed

- **modules/login/default.nix** — Complete rewrite from TTY script to greetd service
- **modules/packages/terminals.nix** — Expanded from 3 to 8 terminal configurations
- **users/mj/home.nix** — Added dconf settings, expanded XDG configs
- **PRD.md** — Updated to version 2.1, reflecting actual implementation
- **implementation_plan.md** — Converted to implementation status document

### Fixed

- **XKB layout conflict** — Removed duplicate keyboard layout from leftwm.nix
  - Host configuration (`us,ara`) is now the single source of truth
  - Desktop modules no longer set conflicting layouts

### Removed

- TTY-first `gui` session selector script (replaced by greetd)

---

## [2.0.0] — 2026-04-02

### Added

- **Complete architecture rewrite** — Modular, opt-in design with `steelbore.*` namespace
- **Four desktop environments**
  - Niri (Wayland) — Scrolling tiling compositor with Ironbar
  - LeftWM (X11) — Tiling WM with Polybar
  - COSMIC (Wayland) — Full desktop from System76
  - GNOME (Wayland) — Full desktop with extensions

- **Steelbore color palette** — Unified theming across all components
  - Void Navy (`#000027`) — Mandatory background
  - Molten Amber (`#D98E32`) — Primary text
  - Steel Blue (`#4B7EB0`) — Accents
  - Radium Green (`#50FA7B`) — Success
  - Red Oxide (`#FF5C5C`) — Errors
  - Liquid Coolant (`#8BE9FD`) — Info

- **Module categories**
  - `steelbore.desktops.*` — Desktop environments
  - `steelbore.hardware.*` — Hardware support (fingerprint, Intel)
  - `steelbore.packages.*` — Application bundles (10 categories)

- **Terminal configurations**
  - Alacritty with Steelbore theme
  - WezTerm with Steelbore theme
  - Rio with Steelbore theme

- **Home Manager integration**
  - Starship prompt with Steelbore palette
  - Nushell configuration with aliases
  - Git configuration with SSH signing

- **PRD.md** — Product Requirements Document
- **implementation_plan.md** — Architecture and migration plan

### Changed

- Migrated from monolithic configuration to modular flake structure
- Replaced sudo with sudo-rs (Rust implementation)
- Updated to XanMod kernel

---

## [1.0.0] — 2026-03-15

### Added

- Initial NixOS flake configuration
- Basic GNOME desktop support
- Home Manager for user configuration
- Hardware configuration for bravais host

---

*--- Forged in Spacecraft Software ---*
