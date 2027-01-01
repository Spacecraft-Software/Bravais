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
Super+Space, Super+Shift+C, Super+Shift+D, Super+Ctrl+T (touchpad), Super+L (lock), Super+F (fullscreen), Super+Shift+F (maximize), F9, F11 (Keyboard settings), F12 / Shift+F12 (browser), Super+Shift+E
(log out), Super+Shift+U (keyring), Super+Shift+/ (Keyboard settings), Super+Ctrl+A / Super+Ctrl+B (wiremix, bluetui), Super+Shift+A / Super+Shift+B (Sound and Bluetooth settings), and Super+Return for
WezTerm).

## The shared keys

| Action | Key | Notes |
|---|---|---|
| Launcher / search | Super+D | GNOME: overview search. Plasma: KRunner. WMs: anyrun / rlaunch (LeftWM Mod+Shift+D: rofi) |
| App grid / menu | Super alone · Super+A · Super+Shift+D | GNOME (app grid), Plasma (Kickoff) and COSMIC (App Library) take all three; Super+A is GNOME's and COSMIC's stock key. The WMs have Super+A and Super+Shift+D (rofi drun) |
| Audio mixer | Super+Ctrl+A = wiremix · Super+Shift+A = GUI mixer | wiremix in WezTerm everywhere. Super+Shift+A: pavucontrol under the WMs; GNOME, Plasma and COSMIC open their own Sound / Audio settings page. Plasma: KWin's Activate Window Demanding Attention gives up Meta+Ctrl+A, and the hand-set activity keys (Meta+A, Meta+Shift+A) are cleared |
| Bluetooth | Super+Ctrl+B = bluetui · Super+Shift+B = GUI | bluetui in WezTerm everywhere. Super+Shift+B: overskride under the WMs; GNOME, Plasma and COSMIC open their own Bluetooth settings page. Super+B keeps each desktop's stock action (COSMIC: web browser; Plasma: Switch Power Profile) |
| Clipboard history | Super+Ctrl+V | Niri, Margo and LeftWM: Ringboard's history window, floating (`ringboard-tui` is the same history in a terminal; the eww bars' clipboard icon opens it on left click and the window on right click; `lib/clipboard-history.nix`). GNOME: Clipboard Indicator (Ctrl+F9 too). Plasma: Klipper. COSMIC: the panel's clipboard applet, no key |
| Terminal | Super+Return | WezTerm everywhere, COSMIC included. Plasma's Ctrl+Alt+T still opens Konsole; COSMIC's Super+T still opens COSMIC Terminal |
| Drop-down terminal | Super+` | A WezTerm window that slides from the top edge: the full width, the top half (see below). COSMIC places and sizes it itself |
| Close window | Super+Q | Alt+F4 still works in GNOME and Plasma |
| Fullscreen | Super+F | |
| Maximize | Super+Shift+F | Niri: maximize column. Margo: monocle layout (Super+T returns to dwindle). Plasma keeps Meta+PgUp too (Krohnkite's Monocle layout is Meta+M); GNOME keeps Alt+F10 (Super+Up is Pop Shell's focus-up). LeftWM has none |
| Toggle floating | Super+V | Niri, LeftWM, Margo, Plasma (Krohnkite; Klipper's clipboard popup moved to Meta+Ctrl+V) and GNOME (Pop Shell, whose Super+G gives it up; GNOME's notification list keeps only its other stock key, Super+M) |
| Focus | Super+arrows, Super+Alt+H/J/K/L | WMs, GNOME (Pop Shell; GNOME's Super+←/→ half-tile and Super+Up/Down maximize / unmaximize go) and Plasma (Krohnkite; KWin's Meta+arrows quick tile goes). LeftWM has up/down only (lefthk limit). Plain Super+H/J/K/L no longer focus: Super+L locks |
| Move / swap window | Super+Shift+arrows, Super+Shift+H/J/K/L | Left/right move the column, up/down the window within it, in Niri. WMs, Plasma (Krohnkite swaps the window with its neighbour) and GNOME (Pop Shell's global move; its own window-to-workspace keys and GNOME's Super+Shift+arrows move-to-monitor go — Super+Ctrl+Shift+arrows moves between monitors). LeftWM has up/down only |
| Workspace 1–9 | Super+1…9 | GNOME and Plasma give up "open the Nth dock / task-bar app" for this |
| Send window to 1–9 | Super+Shift+1…9 | |
| Previous / next workspace | Super+Ctrl+←/→ | Niri's workspaces are vertical: Mod+PgUp/PgDn there. GNOME keeps its own workspace keys beside it, Super+PgUp/PgDn included |
| Workspace overview | Super+W, top-left hot corner | GNOME: the window overview (Super and Activities open the app grid; `pkgs/steelbore-gnome-overview` binds both). Plasma: Overview. Niri: overview (Mod+O too). COSMIC: workspace overview (its stock key; the hot corner is `pkgs/steelbore-cosmic-hotcorner`, as COSMIC has none). Margo: `toggle_overview` (its window groups moved to Super+Ctrl+W). LeftWM: skippy-xd paging |
| Mouse thumb buttons | column or workspace ←/→ (back goes right) | Niri moves one column. COSMIC, LeftWM, Margo, Plasma and GNOME (dwindle) switch workspaces. Niri and Margo bind them natively, so apps lose back/forward there |
| Keyboard layout (us/ara) | Super+Space | Ctrl+Space too in Plasma, LeftWM and Margo |
| Next tiling layout | Super+Ctrl+Space | LeftWM and Plasma (Krohnkite; Super+Ctrl+Shift+Space: previous) and Margo. Super+T returns to dwindle and Super+Shift+T is master-stack on Margo and Plasma. GNOME (Pop Shell) has one layout, Super+Y turning its tiling off and on. Niri scrolls columns and has no layouts |
| Lock | Super+L | LeftWM keeps Ctrl+Alt+L too; COSMIC keeps Super+Escape |
| Exit session | Super+Shift+E | WMs. GNOME, Plasma and COSMIC open their logout screen (GNOME and Plasma keep Ctrl+Alt+Del, COSMIC Super+Shift+Escape) |
| Caffeine | Super+Shift+C | |
| Touchpad off / on | Super+Ctrl+T | Every session runs `steelbore-touchpad-toggle toggle`, which writes the kernel's input `inhibited` flag, so the touchpad stops below every desktop (Wayland and X11) and the TrackPoint keeps working. GNOME Settings and KDE's touchpad page keep showing it as enabled. A notification says "Touchpad off" or "Touchpad on". Resets to on at boot. `steelbore-touchpad-toggle status --json` reports it |
| Keyring unlock (rescue) | Super+Shift+U | Every session |
| Keyboard settings | F11 (the keyboard key, `XF86KbdLightOnOff`) | GNOME: Settings › Keyboard. Plasma: System Settings › Keyboard (`kcm_keyboard`). COSMIC: Settings › Keyboard. Niri, Margo and LeftWM have no settings app, so the key does nothing there, by choice. GNOME's and Plasma's stock keyboard-backlight toggle gives the key up; the backlight is Fn+Space, handled by the firmware |
| Browser | F12 (the star key, `XF86Favorites`) · Shift+F12 = choose | Every session runs `steelbore-browser open`, which starts the saved browser, or the system default when none is saved. Shift+F12 runs `steelbore-browser pick`: a rofi list of every installed browser (any desktop entry with the `WebBrowser` category or an `https` handler, Flatpak ones included, so BrowserOS neo and Opera appear), "System default" first; the choice is saved to `~/.config/steelbore/browser` at once, with no rebuild, and opens. `steelbore-browser set <name>` and `list --json` do the same from a shell. Plain F12 (with Fn) stays the application's: developer tools, Yakuake on Plasma |
| Cheat-sheet | Super+Shift+/ | WMs and Ratspace. GNOME, Plasma and COSMIC open their keyboard-shortcut settings instead |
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
| GNOME | The Quake Terminal extension (`users/mj/gnome.nix`), above other windows and floated by a Pop Shell rule (`~/.config/pop-shell/config.json`, appended, never replaced). GNOME's switch-windows-of-an-app keeps only Alt+`. The extension declares GNOME 45–51 |
| Niri | `steelbore-dropdown` (`modules/desktops/dropdown-terminal.nix`) over `niri msg`. A window rule floats it at the top. Niri cannot hide a window, so the script parks it on the empty workspace at the bottom of its output; Super+1…9 are unaffected |
| Plasma | `steelbore-dropdown` over kdotool: on top, borderless, off the task bar, on the current desktop. Krohnkite's `ignoreClass` leaves it untiled (`users/mj/desktop-theme.nix`) |
| COSMIC | `steelbore-dropdown` over `steelbore-cosmic-dropdown` (`pkgs/steelbore-cosmic-unmax`), a `zcosmic_toplevel_manager_v1` client: it minimizes the window to hide it, and to show it unminimizes it, pins it to every workspace (which floats it) and focuses it. The protocol cannot move or resize a window, so it opens where COSMIC puts a floating window, at WezTerm's own size; the key is in the custom-shortcut RON (`users/mj/desktop-theme.nix`) |

Pressed while the drop-down has focus, the key hides it; otherwise the key
brings it to the current workspace and focuses it. Clicking another window
leaves it down. Plain F12 is left alone, so applications keep it (a
browser's developer tools, for one); on Plasma it stays Yakuake's stock
key. The star key, which F12 sends without Fn on the ThinkPad
(`XF86Favorites`), is the browser key (see the table above).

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
- **Brightness:** on the eww bars, a left click on the reading opens a popup slider (click it again, or the popup's `x`, to close), a right click opens `steelbore-brightness tui`, and the wheel steps 5 %. `steelbore-brightness` is the same control for a shell or an agent; its floor is 1 %. The desktops keep their own sliders.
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
| 3-finger left/right | Next / previous workspace | GNOME, Margo (`gesturebind`, `users/mj/margo.nix`) and Plasma Wayland (KWin) natively (Niri scrolls the column strip instead); Escape Pod on LeftWM and COSMIC |
| 3-finger up | Overview | GNOME natively (Activities); Margo `gesturebind`; Plasma Wayland through the `steelbore-gestures` KWin script (`users/mj/plasma.nix`); Escape Pod (Super+W) on LeftWM. Niri has none (3-finger vertical switches workspaces) |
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

Hardware keys (volume, mute, mic mute, brightness, media, Bluetooth,
airplane) work in all five: `swayosd` under Niri and Margo,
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
  The Pop Shell tiling extension (COSMIC's ancestor; each new window splits
  the focused one) keeps Super+O (rotate the split, beside the shared
  Super+R) and Super+Y (tiling off / on); its adjust mode (resize and swap
  with the arrows, Return to accept) moves from Super+Return to
  Super+Shift+Return. Its other keys on shared or kept GNOME keys —
  *stacking* (Super+S, quick settings), the *launcher* (Super+/, needs
  pop-launcher) and *window to workspace above / below*
  (Super+Shift+Up/Down) — have no key. PaperWM (the scrolling tiler until
  2026-12-18) and O-Tiling are installed but switched off; their keys stay
  cleared off the shared ones in case either is turned back on.
- **Plasma:** Meta+W overview, Meta+G desktop grid, Meta+PgDown minimize,
  Meta+arrows quick tile, Meta+Alt+arrows focus, Meta+Ctrl+Shift+←/→ window to
  desktop, Meta+F1–F4 and Ctrl+F1–F4 desktops 1–4, Meta+Ctrl+V clipboard,
  Meta+Shift+S region capture, Alt+Space / Alt+F2 KRunner. *Peek at Desktop*
  gave Meta+D to KRunner and the *Activity Switcher* gave Meta+Q to Close
  Window; both have no key now (Meta+Tab still cycles activities). The
  Krohnkite tiling script tiles by dwindle (its Spiral layout) as COSMIC
  does: Meta+R rotates the split, Meta+Minus / Meta+Equal change the
  width (KWin's zoom moves to Meta+Ctrl+Minus / Meta+Ctrl+Equal), Meta+T
  Spiral, Meta+Shift+T Tile, Meta+M Monocle, Meta+Ctrl+Space /
  Meta+Ctrl+Shift+Space next / previous layout. Krohnkite's defaults on
  shared keys have no key: *set master* (Meta+Return), *grow / shrink
  height* (Meta+Ctrl+J/K), *increase / decrease* the master count
  (Meta+I / Meta+D), *rotate part*, *float all* and the plain
  Meta+H/J/K/L focus. KWin's *window to next/previous screen* gave
  Meta+Shift+←/→ to the window move, and *Switch to Last-Used Keyboard
  Layout* gave up Meta+Alt+L (Meta+Space switches layouts). Karousel, the
  scrolling tiler from 2026-12-13, is installed but disabled, with every
  key it held cleared.
- **Niri:** Mod+O overview (beside the shared Mod+W), Mod+R / Mod+Minus / Mod+Equal column widths,
  Mod+[ / Mod+] consume / expel, Mod+Tab previous workspace, Mod+wheel
  workspaces, Mod+Shift+Minus / Equal output scale.
- **LeftWM:** Mod+Minus / Mod+Equal main width.
- **Margo:** Super+Ctrl+Return drop-down terminal (beside Super+`), Super+T / S / Shift+T / M / Ctrl+G layouts (dwindle, the default; scroller; master-stack tile; monocle; grid),
  Super+R proportion presets, Super+Ctrl+W / E / Ctrl+E groups, Super+Ctrl+H/J/K/L
  move, Super+Ctrl+Shift+H/J/K/L resize, Super+Ctrl+R reload, Super+F10
  monitors off, Super+wheel tags.

## Ratspace

Ratspace is not one of the five sessions above. Its list in
`modules/desktops/ratspace.nix` follows the shared keys where Ratspace has the
action. **Super+Shift+/** shows the list in a floating pane; it is generated
from the bindings, so change those and it follows.

Some shared keys act differently there:

- Super+Return opens a terminal pane inside Ratspace, not WezTerm.
- Super+Q closes the app window in the pane first, and the pane on the next
  press. Super+Shift+Q closes the pane and its apps at once.
- Super+` is a floating shell that the same key hides, not a WezTerm window
  that slides from the top.
- Super+Shift+F is fullscreen, as Ratspace has no maximize.

It has no caffeine key (its idle lock takes no inhibitor), no layout keys
beyond the next-layout one, and the mouse thumb buttons are not bound. Its
panes are its own terminal; WezTerm runs in it only as an app.

The tables compare upstream's defaults (v0.6.0) with ours. Keys need Super
unless shown otherwise; "-" means not bound. Update them when a binding or the
pinned Ratspace version changes.

### Panes and windows

| Action | Upstream | Ours |
|---|---|---|
| New pane / in home | N / Shift+N | same |
| New remote pane / in home | Ctrl+N / Ctrl+Shift+N | same |
| New terminal | Enter | same |
| Toggle terminal focus | Shift+Enter | same |
| Close app window | W | Q |
| Close pane | Q, Shift+Q | Q (after the app), Shift+Q |
| Focus left, right, up, down | arrows | arrows, Alt+H/L/K/J |
| Overview (Space) | Space | W (Super+Space switches us/ara) |
| Next tiling layout | \\ | Ctrl+Space |
| Floating pane | F | V |
| Fullscreen | Z | F, Z, Shift+F |
| Move pane | in move mode | Shift+arrows, Shift+H/J/K/L |
| Drop-down shell | - | ` |
| Pin | P | P, Ctrl+S |
| Resize pane | in resize mode | -, =, Ctrl+Shift+H/J/K/L |
| Next / previous pane | H / L | Tab / Shift+Tab, Alt+Tab (no Super) |
| Reload settings | - | Ctrl+R |
| Move mode / resize mode | M / R | same |

### Components and activity

| Action | Upstream | Ours |
|---|---|---|
| Component picker | C | C |
| Launcher (anyrun) | - | D |
| App menu (rofi) | - | A, Shift+D |
| Clipboard / emoji | Y / . | Y or Ctrl+V / . |
| Edit scrollback | E | same |
| Dictate | V | Shift+V |
| Show status bar | Shift | same |
| Next running task | I | same |
| Next alert / return | A / Shift+A | G / Shift+G |
| Wi-Fi popup | Shift+W | - (click the bar) |
| Bluetooth popup | Shift+B | Ctrl+B |
| Volume popup | Shift+V | Ctrl+A |
| Audio / Bluetooth settings (GUI) | - | Shift+A / Shift+B |
| Keyring unlock | - | Shift+U |
| Touchpad off / on | - | Ctrl+T |
| Cheat sheet | - | Shift+/ |

### Tabs and font size

| Action | Upstream | Ours |
|---|---|---|
| New tab / in home / close | T / Shift+T / X | same |
| Previous / next tab | [ / ] | [ / ], Ctrl+Left/Right, PageUp/Down |
| Tabs 1-9, move pane there | 1-9, Shift+1-9 | same |
| Tab 10, move pane there | 0, Shift+0 | - |
| Tabs 11-20 | Ctrl+1-0 | - |
| Pane font bigger, smaller, reset | =, -, Home | Ctrl+=, Ctrl+-, Ctrl+0 |
| All fonts bigger, smaller, reset | Shift with those | Shift with ours |

### Session, screenshots, hardware keys

| Action | Upstream | Ours |
|---|---|---|
| Lock | Shift+L | L |
| Lock and suspend | Shift+S | same |
| Detach | Shift+D | Shift+E |
| Reconnect remote | Shift+R | same |
| Screenshot, whole screen | Print (no Super) | Shift+Print (no Super) |
| Screenshot, region | Shift+Print (no Super) | Print (no Super) |
| Screenshot, pane | Super+Print | same |
| Volume, mute, mic keys | `wpctl` | same keys, SwayOSD popup |
| Brightness keys | `light` | same keys, SwayOSD popup |
| Play, next, previous, stop | - | `playerctl` |
| Star key, Shift+star (no Super) | - | browser: open, choose |
| Bluetooth, airplane, keyboard light keys | - | as on Niri |

### Unchanged from upstream

| Mode | Keys |
|---|---|
| Terminal (no Super) | Ctrl+Alt+C copy, Ctrl+Alt+V paste, Ctrl+Shift+Space Vi mode |
| Overview (Space) | arrows pan; Ctrl+= / Ctrl+- zoom; Ctrl+Home reset; Shift+F fit; O arrange; Shift+H/K/J/Right move pane; Shift+C connect; S snapshot |
| Move and resize modes | H/J/K/L or arrows; Enter or Esc leaves |

In the overview its keys win, so the arrows pan instead of moving focus.

Dictation needs a speech model: the first time, download it from the Voice
pane.

## Known gaps

- COSMIC's drop-down terminal does not drop down from the top edge: COSMIC
  gives a client no way to place or size another window, so it shows where
  COSMIC opens a floating window.

- GNOME workspaces are dynamic: Super+5 does nothing until a fifth workspace
  exists.
- Plasma registers keys for desktops that exist; keys for desktops 5–9 are
  inert until those desktops are created. A shifted digit is recorded both as
  its symbol (`Meta+!`, as System Settings writes it) and as `Meta+Shift+1`.
