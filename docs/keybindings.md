# Keybindings — one scheme across every session

The long form of PRD §9's keybinding notes. Bravais keeps one set of keys
across GNOME, Plasma, Niri, LeftWM and Margo, the way Garuda keeps its
i3/Sway/Hyprland keys in its DE editions: each window manager's keys are added
to GNOME and Plasma **next to** their stock keys, and the WMs change only where
they disagreed with each other. "Super", "Meta" and "Mod" are the same key.

**Change one session, change all five.** Where a key lives:

| Session | File | How it is written |
|---|---|---|
| GNOME 50 | `users/mj/gnome.nix` | `dconf.settings`, plus an activation step that edits the lists GNOME shares with Settings (`enabled-extensions` and `disabled-extensions`, `custom-keybindings`) |
| Plasma 6 | `users/mj/plasma.nix` | `kwriteconfig6` into `kglobalshortcutsrc` on activation (pinned: a System Settings change is reverted at the next rebuild); app keys as `X-KDE-Shortcuts` defaults (a rebind sticks) |
| Niri | `users/mj/niri.nix` | `binds { }`; `Mod+Shift+/` shows them |
| LeftWM | `modules/desktops/leftwm.nix` | `keybind: [ ]`, and the `keybinds.txt` that `Mod+Shift+/` shows — keep the two in step |
| Margo | `users/mj/margo.nix` | `bind =` lines; `Super+Shift+/` lists them |

COSMIC is installed too but keeps its own defaults, which already share most of
these keys; `users/mj/desktop-theme.nix` adds the few it lacks (Super+D,
Super+Space, Super+Shift+C, Super+Shift+D, Super+L (lock), Super+F (fullscreen), Super+Shift+F (maximize), F9, Super+Shift+E
(log out), Super+Shift+U (keyring), Super+Shift+/ (Keyboard settings), Super+Ctrl+A / Super+Ctrl+B (wiremix, bluetui), Super+Shift+A / Super+Shift+B (Sound and Bluetooth settings), and Super+Return for
WezTerm).

## The shared keys

| Action | Key | Notes |
|---|---|---|
| Launcher / search | Super+D | GNOME: overview search. Plasma: KRunner. WMs: anyrun / rlaunch (LeftWM Mod+Shift+D: rofi) |
| App grid / menu | Super alone · Super+A · Super+Shift+D | GNOME (app grid), Plasma (Kickoff) and COSMIC (App Library) take all three; Super+A is GNOME's and COSMIC's stock key. The WMs have Super+A and Super+Shift+D (rofi drun) |
| Audio mixer | Super+Ctrl+A = wiremix · Super+Shift+A = GUI mixer | wiremix in WezTerm everywhere. Super+Shift+A: pavucontrol under the WMs; GNOME, Plasma and COSMIC open their own Sound / Audio settings page. Plasma: KWin's Activate Window Demanding Attention gives up Meta+Ctrl+A, and the hand-set activity keys (Meta+A, Meta+Shift+A) are cleared |
| Bluetooth | Super+Ctrl+B = bluetui · Super+Shift+B = GUI | bluetui in WezTerm everywhere. Super+Shift+B: overskride under the WMs; GNOME, Plasma and COSMIC open their own Bluetooth settings page. Super+B keeps each desktop's stock action (COSMIC: web browser; Plasma: Switch Power Profile) |
| Clipboard history | Super+Ctrl+V | Niri, Margo and LeftWM: Ringboard's history window, floating (`ringboard-tui` is the same history in a terminal; `lib/clipboard-history.nix`). GNOME: Clipboard Indicator (Ctrl+F9 too). Plasma: Klipper. COSMIC: the panel's clipboard applet, no key |
| Terminal | Super+Return | WezTerm everywhere, COSMIC included. Plasma's Ctrl+Alt+T still opens Konsole; COSMIC's Super+T still opens COSMIC Terminal |
| Drop-down terminal | Super+` | A WezTerm window that slides from the top edge: the full width, the top half (see below). COSMIC places and sizes it itself |
| Close window | Super+Q | Alt+F4 still works in GNOME and Plasma |
| Fullscreen | Super+F | |
| Maximize | Super+Shift+F | Niri: maximize column. GNOME: PaperWM's full-width column. Margo: monocle layout (Super+T returns to dwindle). Plasma keeps Meta+PgUp too; GNOME keeps Alt+F10 (Super+Up is PaperWM's focus-up). LeftWM has none |
| Toggle floating | Super+V | Niri, LeftWM, Margo, and Plasma (Karousel; Klipper's clipboard popup moved to Meta+Ctrl+V). GNOME: PaperWM moves the focused window into or out of its scratch (floating) layer (Super+Ctrl+Escape too; Super+Escape shows the last scratch window); GNOME's notification list keeps only its other stock key, Super+M |
| Focus | Super+arrows, Super+Alt+H/J/K/L | WMs, GNOME (PaperWM; GNOME's Super+←/→ half-tile goes) and Plasma (Karousel; KWin's Meta+arrows quick tile goes). LeftWM has up/down only (lefthk limit). Plain Super+H/J/K/L no longer focus: Super+L locks |
| Move / swap window | Super+Shift+arrows, Super+Shift+H/J/K/L | Left/right move the column, up/down the window within it, in Niri and Plasma (Karousel). WMs and GNOME (PaperWM, which gives up its monitor-focus keys for this; GNOME's Super+Shift+arrows move-to-monitor goes — Super+Ctrl+Shift+arrows still moves between monitors). LeftWM has up/down only |
| Workspace 1–9 | Super+1…9 | GNOME and Plasma give up "open the Nth dock / task-bar app" for this |
| Send window to 1–9 | Super+Shift+1…9 | |
| Previous / next workspace | Super+Ctrl+←/→ | Niri's workspaces are vertical: Mod+PgUp/PgDn there. GNOME keeps its own workspace keys under PaperWM (which binds none), Super+PgUp/PgDn included |
| Workspace overview | Super+W, top-left hot corner | GNOME: the window overview (Super and Activities open the app grid; `pkgs/steelbore-gnome-overview` binds both). Plasma: Overview. Niri: overview (Mod+O too). COSMIC: workspace overview (its stock key; the hot corner is `pkgs/steelbore-cosmic-hotcorner`, as COSMIC has none). Margo: `toggle_overview` (its window groups moved to Super+Ctrl+W). LeftWM: skippy-xd paging |
| Mouse thumb buttons | column or workspace ←/→ (back goes right) | Niri, GNOME (PaperWM) and Plasma (Karousel) move one column. COSMIC, LeftWM and Margo (dwindle) switch workspaces. Niri and Margo bind them natively, so apps lose back/forward there |
| Keyboard layout (us/ara) | Super+Space | Ctrl+Space too in Plasma, LeftWM and Margo |
| Next tiling layout | Super+Ctrl+Space | LeftWM (Super+Ctrl+Shift+Space: previous) and Margo. Niri, GNOME (PaperWM) and Plasma (Karousel) scroll columns and have no layouts |
| Lock | Super+L | LeftWM keeps Ctrl+Alt+L too; COSMIC keeps Super+Escape |
| Exit session | Super+Shift+E | WMs. GNOME, Plasma and COSMIC open their logout screen (GNOME and Plasma keep Ctrl+Alt+Del, COSMIC Super+Shift+Escape) |
| Caffeine | Super+Shift+C | |
| Keyring unlock (rescue) | Super+Shift+U | Every session |
| Cheat-sheet | Super+Shift+/ | WMs. GNOME, Plasma and COSMIC open their keyboard-shortcut settings instead |
| Screenshot | Print = region or the screenshot UI · Super+Print = focused window · Shift+Print = whole screen | Margo has no window capture yet (no `mscreenshot` in the package) |

## Drop-down terminal

Super+` (the key left of 1) starts a WezTerm window with its own
class, `steelbore-dropdown`, and then hide and show it. It covers the full
width and the top half of the screen; the class, command and height are
stated once in `lib/dropdown-terminal.nix`. WezTerm has no drop-down mode,
so each session supplies one:

| Session | How it drops down |
|---|---|
| LeftWM | Its scratchpad (`modules/desktops/leftwm.nix`), the one Mod+` already toggled |
| Margo | Its named scratchpad (`users/mj/margo.nix`); Super+Ctrl+Return toggles it too. `pkgs/margo/dropdown-scratchpad.patch` keeps it at the top edge, which margo 4.1.0 re-centred on every show |
| GNOME | The Quake Terminal extension (`users/mj/gnome.nix`), above other windows and kept out of PaperWM's strip. GNOME's switch-windows-of-an-app keeps only Alt+`. The extension declares GNOME 45–51 |
| Niri | `steelbore-dropdown` (`modules/desktops/dropdown-terminal.nix`) over `niri msg`. A window rule floats it at the top. Niri cannot hide a window, so the script parks it on the empty workspace at the bottom of its output; Super+1…9 are unaffected |
| Plasma | `steelbore-dropdown` over kdotool: on top, borderless, off the task bar, on the current desktop. A Karousel window rule keeps it out of the strip (`users/mj/desktop-theme.nix`) |
| COSMIC | `steelbore-dropdown` over `steelbore-cosmic-dropdown` (`pkgs/steelbore-cosmic-unmax`), a `zcosmic_toplevel_manager_v1` client: it minimizes the window to hide it, and to show it unminimizes it, pins it to every workspace (which floats it) and focuses it. The protocol cannot move or resize a window, so it opens where COSMIC puts a floating window, at WezTerm's own size; the key is in the custom-shortcut RON (`users/mj/desktop-theme.nix`) |

Pressed while the drop-down has focus, the key hides it; otherwise the key
brings it to the current workspace and focuses it. Clicking another window
leaves it down. F12 is left alone, so applications keep it (a browser's
developer tools, for one); on Plasma it stays Yakuake's stock key.

## Bars

Every session's top bar follows one layout, so moving between desktops
doesn't move anything you look for:

```
[emblem] STEELBORE OS  [workspaces]   ·   clock   ·   cpu ram net · tray · layout · radios, audio, light · battery · power
```

- **Title:** the OS name, `STEELBORE OS`, beside the emblem on every bar, set in Black Ops One (`lib/banner-font.nix`): the eww bars, GNOME's top bar, COSMIC's panel and, on Plasma, a banner widget right after the Kickoff emblem (`pkgs/steelbore-plasma-banner`; Kickoff's own label cannot take a font).
- **Clock:** `%Y-%m-%d %H:%M:%S`, centred. The eww bars add the UTC offset, and a click opens Calinator, the terminal calendar.
- **Monitors:** cpu, ram and the network rate (down, up), at the head of the right side. The eww bars count only physical links (`lib/eww-net-rate.nix`); there cpu and ram open `btm`, and the network rate opens `rustnet`.
- **Layout:** the short code, `us` or `ar`. GNOME shows its own label for the input source (`en`), which has no setting.
- **Emblem and banner:** open the app menu — rofi on the eww bars, Kickoff on Plasma, the app grid on GNOME, the App Library on COSMIC. One button everywhere but Plasma, where the emblem is Kickoff's button and the banner a widget beside it that opens Kickoff.
- **Power:** last on the right. The eww bars' glyph opens `steelbore-power-menu` (lock, log out, suspend, restart, power off, in rofi); Plasma's Lock/Logout applet shows lock and the Leave screen; GNOME's system menu and COSMIC's power applet already sit there.

| Session | Bar | Where it is set |
|---|---|---|
| LeftWM | eww | `modules/desktops/leftwm.nix` (constraint #26: keep it in step with the next row) |
| Niri, Margo | eww | `users/mj/eww.nix`; workspaces from `steelbore-bar-workspaces` (`modules/desktops/shared.nix`) |
| Plasma | Panel | `users/mj/plasma.nix`: Breeze style drawn from the colour scheme, re-applied at login if COSMIC replaced it; spacers either side of the clock; KVitals pinned to cpu, ram and net down/up, drawn with the eww bars' glyphs (`lib/bar-glyphs.nix`) |
| GNOME | Top bar | `users/mj/gnome.nix`: Panel Date Format for the clock; Resource Monitor with cpu, ram and network; the bar painted from the palette (canvas, foreground, accent line) by the banner extension's stylesheet (`pkgs/steelbore-gnome-banner`) |
| COSMIC | Panel | `modules/desktops/cosmic.nix`: clock `format_strftime`; the system monitor (`pkgs/steelbore-cosmic-monitor`, in place of Minimon) first on the right, then the tray, the clipboard history applet (beside the tray, where GNOME's Clipboard Indicator and Plasma's Klipper sit; added only to a panel with a tray), Connected and the layout; the monitor shows cpu and ram (the eww glyphs and a percentage, warning colour from 75 %, error from 90 %), then the network's down and up rates, in that order; a click opens bottom (cpu, ram) or rustnet (network), as on the eww bars; none of the three repeated on the dock (the dock keeps its clipboard applet if the panel has none); no Launcher, App Library or Workspaces button, as on the other bars, the banner opening the App Library and the top-left hot corner the overview |

Two things don't follow the layout:
- **Plasma's hour has no leading zero before 10:00** (`3:16:05`). The clock takes the hour from the locale's short time format, and `en_US` gives `h:mm`. Constraint #31 explains why the locale stays.
- **The panels' own settings pages still work,** but a rebuild puts these settings back.

## Touchpad gestures

One scheme where the compositor lets it be one. Fingers follow the content,
so a left swipe goes to the next workspace on the right.

| Gesture | Action | Where it comes from |
|---|---|---|
| 3-finger left/right | Next / previous workspace | Niri and GNOME under PaperWM (both scroll the column strip instead), Margo (`gesturebind`, `users/mj/margo.nix`) and Plasma Wayland (KWin) natively; Escape Pod on LeftWM and COSMIC |
| 3-finger up | Overview | GNOME natively (Activities) while PaperWM is off. Under PaperWM, an upward 3-finger swipe with the workspace preview closed still opens Activities; otherwise 3-finger vertical switches workspaces, as in Niri; Margo `gesturebind`; Plasma Wayland through the `steelbore-gestures` KWin script (`users/mj/plasma.nix`); Escape Pod (Super+W) on LeftWM. Niri has none (3-finger vertical switches workspaces) |
| 4-finger up/down | Overview (Plasma: down is Grid View) | Niri, Plasma Wayland (KWin) and Margo natively; Escape Pod on LeftWM (up only). COSMIC and GNOME have none |
| 4-finger left/right | Next / previous workspace | COSMIC (`cosmic-comp` handles only 4 fingers) and Plasma Wayland (KWin) natively; Escape Pod on LeftWM |

Niri's gestures are fixed in the compositor; that gap stays until it changes.

KWin's touchpad gestures, built-in and scripted alike, exist only in its
Wayland session, and LeftWM has none. There, and for COSMIC's missing
three-finger swipe, **Escape Pod** supplies them: the same session service
that maps the side buttons reads the touchpad (read-only, never grabbed) and
sends the shared keys (`modules/desktops/mouse-workspace-nav.nix`). Because
the desktop still sees every swipe, the service picks a configuration per
session — all swipes on LeftWM, three-finger left/right only
on COSMIC, none on GNOME or Plasma Wayland — so no swipe acts twice
(constraint #57).

Hardware keys (volume, mute, mic mute, brightness, media, keyboard backlight,
Bluetooth, airplane) work in all five: `swayosd` under Niri and Margo,
`steelbore-osd` under LeftWM, the desktops' own OSDs in GNOME and Plasma.
The F9 gear key (`XF86Tools`) opens the desktop's settings app: GNOME and
Plasma bind it by default, and COSMIC gets it from the custom-shortcut RON in
`users/mj/desktop-theme.nix`. The WMs leave it unbound.

On Plasma, a lone tap of either Super key opens Kickoff in both the X11 and
the Wayland session; KWin handles it natively. No tap remapper runs beside
it, because a second launcher key would close the menu as it opens
(constraint #55). Alt+F1 and Meta+Shift+D open it too.

## Per-session extras

These are kept as they are; they do not collide with the shared keys.

- **GNOME:** Super+S quick settings, Super+M notifications, Super+N focus notification, Super+H minimize,
  Super+PgUp/PgDn and Super+Alt+←/→ (and Ctrl+Alt+←/→) workspaces,
  Super+Home / Super+End first / last workspace, Super+Ctrl+1…9 new window of
  the Nth dock app, Alt+Tab / Super+Tab app switcher, Alt+` an app's windows, Alt+F2 run,
  Super+Ctrl+V clipboard history (Clipboard Indicator, as Plasma's
  Meta+Ctrl+V; its own Ctrl+F9 stays).
  The PaperWM tiling extension (Niri's scrolling model, built from its GitHub
  release and enabled by Bravais on GNOME 50 and 51; on a GNOME newer than
  the pinned release declares, O-Tiling tiles instead) keeps its own keys — Super+,/. neighbours, Super+R widths,
  Super+C centre, Super+T take window, Super+I/O and Super+[/] slurp/barf
  (Niri's consume/expel), Super+Minus / Super+Equal width, Super+Backspace
  close, the 3-finger strip swipe — except those on shared or kept GNOME
  keys: *new window* (Super+Return, Super+N), *focus mode* (Super+Shift+C),
  *toggle bars* (Super+Ctrl+B), *first / last window* (Super+Home / End),
  the *live switcher* (Alt+Tab, Super+Tab), *previous workspace* (Super+`),
  its *workspace switching*, *swap monitor* (Super+Alt+arrows), *move
  space to monitor* (Ctrl+Alt+Shift+arrows), *scratch switcher*
  (Ctrl+Alt+Tab) and *toggle scratch layer* (Super+Shift+Escape, mutter's
  cancel-input-capture) have no key. Because PaperWM drops a whole
  GNOME key when any of its accelerators collides, its Super+←/→ and
  Super+Shift+arrows end GNOME's half-tile and move-to-monitor keys, its
  Super+Up/Down focus ends GNOME's Super+Down unmaximize, and GNOME's
  maximize keeps only Alt+F10.
  When O-Tiling tiles instead: *enter tiling mode* (Super+Return,
  Super+KP_Enter) and *toggle floating* (Super+F) have no key.
- **Plasma:** Meta+W overview, Meta+G desktop grid, Meta+PgDown minimize,
  Meta+arrows quick tile, Meta+Alt+arrows focus, Meta+Ctrl+Shift+←/→ window to
  desktop, Meta+F1–F4 and Ctrl+F1–F4 desktops 1–4, Meta+Ctrl+V clipboard,
  Meta+Shift+S region capture, Alt+Space / Alt+F2 KRunner. *Peek at Desktop*
  gave Meta+D to KRunner and the *Activity Switcher* gave Meta+Q to Close
  Window; both have no key now (Meta+Tab still cycles activities). The
  Karousel tiling script (Niri's scrolling columns) has Niri's keys where
  Niri has the action: Meta+[ / Meta+] move the window into or out of the
  next column (consume / expel), Meta+R / Meta+Shift+R preset widths,
  Meta+Minus / Meta+Equal column width (KWin's zoom moves to
  Meta+Ctrl+Minus / Meta+Ctrl+Equal), and its own Meta+Home / Meta+End
  first / last column, Meta+X stacked column, Meta+Alt+PgUp / PgDown and
  Meta+Alt+A / D scrolling. Karousel's defaults on shared keys moved or
  have no key: toggle floating (Meta+Space) is on Meta+V, focus and move
  (Meta+A/D/W/S, Meta+Shift+A/D/W/S) are on the shared focus and move
  keys, and *column N* (Meta+1…9, Meta+Shift+1…9), *equalize* (Meta+Ctrl+X,
  Klipper's) and *squeeze* (Meta+Ctrl+A/D) have none. KWin's *window to
  next/previous screen* gave Meta+Shift+←/→ to the column move, and *Switch
  to Last-Used Keyboard Layout* gave up Meta+Alt+L (Meta+Space switches
  layouts). Krohnkite, the tiler before Karousel, is installed but
  disabled, with every key it held cleared.
- **Niri:** Mod+O overview (beside the shared Mod+W), Mod+R / Mod+Minus / Mod+Equal column widths,
  Mod+[ / Mod+] consume / expel, Mod+Tab previous workspace, Mod+wheel
  workspaces, Mod+Shift+Minus / Equal output scale.
- **LeftWM:** Mod+Minus / Mod+Equal main width.
- **Margo:** Super+Ctrl+Return drop-down terminal (beside Super+`), Super+T / S / Shift+T / M / Ctrl+G layouts (dwindle, the default; scroller; master-stack tile; monocle; grid),
  Super+R proportion presets, Super+Ctrl+W / E / Ctrl+E groups, Super+Ctrl+H/J/K/L
  move, Super+Ctrl+Shift+H/J/K/L resize, Super+Ctrl+R reload, Super+F10
  monitors off, Super+wheel tags.

## Known gaps

- COSMIC's drop-down terminal does not drop down from the top edge: COSMIC
  gives a client no way to place or size another window, so it shows where
  COSMIC opens a floating window.

- GNOME workspaces are dynamic: Super+5 does nothing until a fifth workspace
  exists.
- Plasma registers keys for desktops that exist; keys for desktops 5–9 are
  inert until those desktops are created. A shifted digit is recorded both as
  its symbol (`Meta+!`, as System Settings writes it) and as `Meta+Shift+1`.
