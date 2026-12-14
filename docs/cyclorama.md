# Cyclorama — the wallpaper on every desktop

Cyclorama — `cyc` (also installed as `cyclorama` and `wallpaper`; source in
`pkgs/cyclorama/`) sets the wallpaper on all six Bravais sessions from one
command. A cyclorama is the curved painted backdrop at the back of a stage;
its picker, opened by `cyc deco` (or bare `cyc` at a terminal), is called
**Deco-R**.

## Where a wallpaper lives

| Session | Read from | Cyclorama writes |
|---------|-----------|---------------|
| Niri, Margo, LeftWM | `lib/wallpaper.nix` (`dir` + `name`), baked into each login line by the rebuild | the `name` literal, nothing else |
| GNOME | dconf `org.gnome.desktop.background` | `picture-uri`, `picture-uri-dark`, `picture-options` via `gsettings` |
| Plasma | `~/.config/plasma-org.kde.plasma.desktop-appletsrc` | `plasma-apply-wallpaperimage` while plasmashell runs (it owns the file then), else `Image=` in every `[Containments][N][Wallpaper][org.kde.image][General]` group |
| COSMIC | `~/.config/cosmic/com.system76.CosmicBackground/v1/all` | the `source: Path("…")` line, plus `same-on-all = true` |

Images are loose files in the library, `~/Pictures/Wallpapers/Steelbore`
(`lib/wallpaper.nix` `dir`, compiled into the binary). `set` copies an
outside image there first, so every desktop points at one stable path; a
different file already holding the same name is a conflict (exit 5), never
overwritten.

## Commands

```sh
cyc                         # Deco-R, the picker (at a terminal); JSON list otherwise
cyc list --json             # the library
cyc get                     # what every desktop is set to
cyc set ~/Downloads/x.png               # everywhere
cyc set x.png --desktop gnome           # lib/wallpaper.nix + GNOME only
cyc set x.png --no-repo --dry-run       # report, change nothing
cyc apply                   # show lib/wallpaper.nix's image in this session
cyc apply --fill 000027 x.png           # what the WM login lines run
cyc schema | cyc describe
```

`set` changes `lib/wallpaper.nix` in the checkout (`--repo`, then
`BRAVAIS_CHECKOUT`, then `/spacecraft-software/bravais`), so Niri, Margo and
LeftWM show the image at login only after `rebuild`; the running session is
updated at once by `apply`. Commit the one-line change like a `theme set`.

## `apply`, per session

The session is detected from the environment, never chosen by a flag:
`XDG_CURRENT_DESKTOP` naming GNOME, KDE or COSMIC selects that desktop's
writer; otherwise `WAYLAND_DISPLAY` selects awww (or swww: `--awww <PATH>`,
else whichever is on PATH; the login lines pass the channel's own) and
`DISPLAY` the X11 root window. A missing image is a warning, not an error:
`apply` then paints the fill colour, which is what the login lines rely on.

The Niri and Margo login lines run a generated `cyc-login` store script,
so the image path is quoted once (`lib.escapeShellArg`) and never passes
through KDL or `sh -c` quoting.

- **awww:** Cyclorama polls `awww query` for up to five seconds, so the login
  line no longer needs a `sleep`; then `awww img`, or `awww clear <fill>`
  when the image cannot be shown.
- **X11 root:** x11rb's pure-Rust connection; the image is decoded once,
  scaled to cover each RandR monitor (Lanczos3) and uploaded into one
  root-sized pixmap, kept with `RetainPermanent`. Its id goes into
  `_XROOTPMAP_ID` and `ESETROOT_PMAP_ID`. Every request is checked, and only
  once the new pixmap is on the root is the previous setter's retained one
  freed (`KillClient`, as feh and hsetroot do — never id 0, and only when both
  properties agree). Only 24/32-bit TrueColor roots are supported, which is
  every modern X server; a 32-bit root gets an opaque alpha channel.

## Colours and modes

Cyclorama's own colours (diagnostic tags, the picker) come from the §11.6 system
theme: `--theme`, the per-user declaration, `SPACECRAFT_THEME`,
`/etc/steelbore/theme.toml`, then the palette default; `NO_COLOR` selects
`steelbore-mono`, accessible mode the high-contrast sibling. Values are read
from the `construct` input's `steelbore.toml`, embedded at build time
(`steelborePalette.tomlFile`). `--accessible` (or `SPACECRAFT_A11Y=1`)
replaces the picker with a numbered list and one prompt.

Agents (`AI_AGENT`, `AGENT`, truthy `CI`) and pipes get the JSON envelope and
never the picker; errors are structured on stderr with a runnable `hint`.
Exit codes: 0 success, 1 failure (including a partial `set`), 2 usage,
3 not found (image, library, or no graphical session), 5 conflict.

## Not wrapped

awww/swww, `gsettings` and `plasma-apply-wallpaperimage` are resolved at run
time, not pinned into the closure: each belongs to a desktop that may be
disabled. A missing one is reported as a skipped desktop.
