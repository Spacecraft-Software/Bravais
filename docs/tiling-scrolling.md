# Scrolling tiling — the setup as it stood on 2026-12-18

From 2026-12-13 to 2026-12-18, every Bravais session that has a
column strip tiled with **scrolling columns**, Niri's model:

- Each window is a column on a strip that scrolls sideways.
- A new window opens as a column to the right of the focused one, half
  the screen wide.
- Super+R cycles widths of ⅓, ½ and ⅔.
- The mouse thumb buttons move one column.

On 2026-12-18 the maintainer chose COSMIC-style dwindle (BSP) tiling
wherever a session supports it. Niri, which can only scroll, is the
exception. This file records the scrolling setup so it can be brought back.

## Restoring it

The git tag **`tiling/scrolling-2026-12-18`** marks the last commit on
`main` with this setup in full (`f5296ab`). The quickest way back is to
restore the tiling files from that tag, then rebuild:

```sh
git checkout tiling/scrolling-2026-12-18 -- \
  lib/tiling.nix users/mj/gnome.nix users/mj/plasma.nix \
  users/mj/desktop-theme.nix users/mj/margo.nix users/mj/niri.nix \
  modules/desktops/plasma.nix modules/desktops/gnome.nix \
  modules/desktops/leftwm.nix modules/desktops/mouse-workspace-nav.nix
```

Then compare the result with `main`: other changes made in these files
since the tag (bars, keys, themes) must be kept. The sections below say
what each file carried, so the restore can be done by hand as well.

The pull requests that built it, in order: #284 (PaperWM in place of
O-Tiling), #289 (PaperWM shaped like Niri), #301 (PaperWM kept working on
GNOME 51), #357 (scrolling on Plasma and Margo, gaps of 8 everywhere),
#358 (half-screen new columns, and one shared geometry in
`lib/tiling.nix`), #359 (Plasma keeps new columns half-width), #361
(thumb buttons move columns) and #367 (PaperWM's top-bar icons hidden).

## Shared geometry — `lib/tiling.nix`

```nix
{
  gap = 8;                 # screen edge and between windows, every session
  columnProportion = 0.5;  # a new column's share of the screen width
}
```

Niri, Margo, LeftWM, PaperWM, Karousel, `steelbore-plasma-unmax` and
COSMIC all read these values. None of them sets its own.

## GNOME — PaperWM

- **Package.** PaperWM is built from its GitHub release
  (`pkgs/paperwm`, the `paperwmSrc` flake input) and installed by
  `modules/desktops/gnome.nix`. `paperwmLoads` in `users/mj/gnome.nix`
  checks the release's `shell-version` list. When GNOME is newer than
  the pinned PaperWM, it falls back to **O-Tiling**, which is installed
  from `unstablePkgs` and kept switched off.
- **dconf `org/gnome/shell/extensions/paperwm`** (`users/mj/gnome.nix`):
  - `window-gap`, `horizontal-margin`, `vertical-margin` and
    `vertical-margin-bottom` are all `tiling.gap`.
  - `selection-border-size = 2`.
  - `cycle-width-steps` and `cycle-height-steps` are both
    `[ 0.33333 0.5 0.66667 ]`.
  - `default-focus-mode = 0`: focus scrolls only as far as needed, like
    Niri's `center-focused-column "on-overflow"`.
  - `open-window-position = 0`: a new window opens to the right.
  - `workspace-colors`: twelve copies of the palette's `background`.
  - `show-workspace-indicator`, `show-window-position-bar`,
    `show-focus-mode-icon` and `show-open-position-icon` are all `false`.
- **Window rules (winprops), JSON.**
  - The catch-all `{ wm_class = "*"; preferredWidth = "50%"; }` sets the
    width of every new window.
  - The drop-down terminal gets `{ wm_class = <dropdown appId>;
    scratch_layer = true; }`, which keeps it in the floating (scratch)
    layer.
- **Focus border.** `xdg.configFile."paperwm/user.css"` sets
  `.paperwm-selection` to the palette's `focus` role. The file needs
  `force = true`, because PaperWM writes its own copy (constraint #30).
- **Keys** (`org/gnome/shell/extensions/paperwm/keybindings`). Every
  default that collided with a shared key was moved to the shared key or
  cleared; `docs/keybindings.md` has the full scheme. In summary:
  - Super+F toggles fullscreen.
  - Super+Shift+F gives the column the full width.
  - Super+arrows and Super+Alt+H/J/K/L move focus.
  - Super+Shift+arrows and Super+Shift+H/J/K/L move the window.
  - Super+Minus and Super+Equal change the width.
  - Super+[ and Super+] pull a window into the column or push it out
    (PaperWM's slurp and barf).
  - Super+V toggles the floating (scratch) layer.
  - Workspace switching stays with GNOME's own keys, because PaperWM drops
    a whole GNOME key when any of its accelerators collides.
  - Under PaperWM, `toggle-maximized` keeps only Alt+F10.
- **Gestures.** PaperWM's own 3-finger swipe scrolls the strip.

## Plasma — Karousel

- **Packages** (`modules/desktops/plasma.nix`): `kdePackages.karousel` is
  the tiler; `kdePackages.krohnkite` is installed but disabled.
- **kwinrc** (`users/mj/desktop-theme.nix`):
  - `[Plugins]`: `karouselEnabled=true`, `krohnkiteEnabled=false`,
    `steelbore-gesturesEnabled=true`, `steelbore-plasma-unmaxEnabled=true`.
  - `[Script-karousel]`: every `gapsOuter*` and `gapsInner*` key is
    `tiling.gap`; `presetWidths=33.333%, 50%, 66.667%`; `windowRules`
    holds Karousel 0.17's built-in list plus the drop-down terminal, with
    `[.]` written for `\.`.
  - `[Windows]`: `FocusPolicy=FocusFollowsMouse`, `AutoRaise=false`,
    `DelayFocusInterval=0`.
- **`steelbore-plasma-unmax`** (KWin script, `users/mj/plasma.nix`):
  Karousel has no default column width, so this script gives every new
  tiled window `columnProportion` of the screen. It restores a window
  that opened maximized with a maximize-then-restore bounce, because
  Karousel only learns that a window left maximized from
  `maximizedAboutToChange` (#355, #358, #359).
- **Keys.** `karouselPins` in `users/mj/plasma.nix` maps Karousel's
  actions onto the shared scheme, and `krohnkiteCleared` clears every key
  Krohnkite ever held.

## Margo — scroller layout (`users/mj/margo.nix`)

```
default_layout              = scroller
new_is_master               = 0
default_mfact               = 0.55
default_nmaster             = 1
scroller_default_proportion = <tiling.columnProportion>
scroller_focus_center       = 1
scroller_proportion_preset  = 0.333, 0.500, 0.667
```

- Layout keys: Super+T tile, Super+S scroller, Super+M monocle,
  Super+Ctrl+G grid, Super+R cycles the preset widths, and Super+Shift+R
  sets the width to 0.5.
- Gestures: 3-finger left and right switch tags; 3-finger up, and
  4-finger up or down, open the overview.

## Niri (`users/mj/niri.nix`) — unchanged by the switch

- `default-column-width { proportion <tiling.columnProportion>; }`.
- Mod+R runs `switch-preset-column-width`.
- `steelbore-niri-unmax` undoes a self-maximize after a window opens.

## LeftWM (`modules/desktops/leftwm.nix`)

- LeftWM has no column strip. It uses its built-in layouts
  (`layout_mode: Tag`, `insert_behavior: Bottom`), and the `layouts`
  field is left out on purpose because of the lefthk parser clash.
- Mod+Ctrl+Space and Mod+Ctrl+Shift+Space cycle the layouts.

## COSMIC — unchanged by the switch

COSMIC's own auto-tiling is the model the 2026-12-18 decision follows.
`steelbore-cosmic-unmax` undoes a self-maximize after a window opens.

## Mouse thumb buttons — `modules/desktops/mouse-workspace-nav.nix`

- Back (`BTN_SIDE`) goes right and forward (`BTN_EXTRA`) goes left.
- In a scrolling session they move one column (`columnButtons`, sent with
  Super); on COSMIC and LeftWM they switch workspaces
  (`workspaceButtons`) (#361).
- Niri and Margo bind the buttons themselves. GNOME (PaperWM) and Plasma
  (Karousel) get them from Escape Pod.
