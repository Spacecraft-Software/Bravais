# AGENTS.md — Bravais (Steelbore OS)

The only agent context file (Standard §5.7). Every agent, Claude Code
included, reads this file; there is no `CLAUDE.md`.

## What this is

A flake-based NixOS configuration implementing **The Spacecraft Software Standard** (renamed from "Steelbore Standard" at Standard v1.7). The `mkBravais { host, channel }` function in `flake.nix` generates **per-machine nixosConfigurations**: `steelbore-thinkpad` (stable 26.11) and `steelbore-thinkpad-unstable` (nixos-unstable), plus a `bravais` alias → stable ThinkPad. The x86-64 march level is pinned inside each machine's host config (the ThinkPad's i7-8665U is x86-64-v3 — no AVX-512), not exploded into a v1–v4 matrix. Adding a machine = drop a `hosts/<machine>/` dir + two output lines in `flake.nix`.

## Build and test commands

```sh
# `nix flake check` builds BOTH channels' full closures and exceeds 10 min —
# not a usable gate. Use the toplevel build + unstable eval (constraint #17).
nix build --no-link '.#nixosConfigurations.steelbore-thinkpad.config.system.build.toplevel'
nix eval --raw '.#nixosConfigurations.steelbore-thinkpad-unstable.config.system.build.toplevel.drvPath'
nix build --no-link '.#checks.x86_64-linux.reuse-lint' '.#checks.x86_64-linux.nixfmt' '.#checks.x86_64-linux.niri-config' '.#checks.x86_64-linux.mouse-workspace-nav'  # SPDX, Nix formatting, KDL, mouse config + LeftWM lifecycle; first run builds Escape Pod
nix fmt -- <file.nix>                                  # Format a Nix file as checks.nixfmt expects
nix build .#<name>                                      # One in-tree pkg (after `git add -A`)
nix flake show                                          # List outputs
nixos-rebuild dry-build --flake .#steelbore-thinkpad      # Dry run
sudo nixos-rebuild switch --flake .#steelbore-thinkpad    # Apply (stable ThinkPad, v3)
sudo nixos-rebuild switch --flake .#steelbore-thinkpad-unstable # Unstable channel
sudo nixos-rebuild switch --flake .#bravais             # Alias → stable ThinkPad
```

## Rebuild

`rebuild` is a shell alias for `preflight` in bash, Nushell and Ion; the older Nushell/POSIX scripts are `rebuild-classic`.

Run as the user, never as root. **`preflight` (Rust, `pkgs/preflight/`) is the supported entry point.** Its sequence: authenticate for privilege escalation using system policy, bring the checkout up to date with `origin` (fetch, fast-forward only; a branch deleted upstream falls back to `main`, and so does a `--branch` whose pull request was merged (asked of `gh`); uncommitted changes are carried along with a warning, and ones the incoming commits also touch are stashed and reapplied around the move; refuses — exit 5 — only on a local-only branch with commits of its own, or on diverged history), bump every flake input (a bare `nix flake update`, so a new input is tracked without touching the three implementations) with `gh auth token` passed to that one command as a `NIX_CONFIG` `extra-access-tokens` entry (never stored; the anonymous GitHub API limit is 60/h), GC keeping a week of generations, vacuum the journal (both moved after the switch unless `/nix` is low, so the build's downloads are still there), build the system **as the user** (`--keep-going`; a build whose only failures are downloads is retried up to three times, then exits `DOWNLOADS_FAILED`) (`nix build`, rooted at `~/.local/state/preflight-system`), hold off suspend until the switch is over (a logind `sleep:handle-lid-switch` lock; `src/sleep_lock.rs`), ask for authorization once more right before the switch (a stop there is exit 4 and `preflight --resume` finishes it), `nixos-rebuild switch --store-path` on exactly that build, then — only after a successful switch — keep the system's downloaded sources as GC roots in `~/.local/state/preflight-sources/` (so an unchanged crate bundle or `.deb` is never fetched twice), `rsync --delete` the tree into `/etc/nixos`, commit what the run bumped on a new local `chore/deps-bump-<date>` branch (on `main` only; signed, never pushed; the checkout switches back — constraint #53), and start the Flatpak update **detached**, never inline (a full Flatpak refresh measured hours). At a terminal the run then **follows** that update with a progress bar parsed from its log (Ctrl-C stops the watching, never the update); off a terminal, or with `--detach-flatpak`, it returns at once. At an interactive terminal the run opens the full-screen TUI (`--cli` for line output; `?` opens its help panel, `src/help.rs`, whose flag list is read from the clap definitions), which leaves a per-step summary — and the failing log tail — in the scrollback when it closes; the whole output goes to `~/.local/state/preflight-last-run.log`. Spinners, bars and the TUI are drawn only for a human at a terminal — never when `AI_AGENT`, `AGENT` or `CI` is set or a stream is not a TTY — so agents and `--json` see the same output as before. `preflight --help` / `schema` / `describe` give the flag surface; `preflight disk report --json` is the free-space surface.

The sequence has **three** implementations: `pkgs/preflight/` (supported), `users/mj/rebuild-classic.nu` (the Nushell `rebuild-classic` — one text serving both the `config.nu` `def` and the `rebuild` binary, so it carries its own helpers) and `scripts/rebuild-classic.sh` (POSIX subset for any other shell; `nix run nixpkgs#shellcheck -- -s sh scripts/rebuild-classic.sh` must stay at zero findings). **Change one and change all three** — except the `preflight`-only flags and steps listed below, which the two deprecated shells deliberately lack. The two older ones open with a deprecation question that aborts unless answered `y`; `--yes` skips it.

Flags shared by all three: `--dry`, `--no-sync` (build the checkout as it is), `--branch <NAME>` / `-b` (switch to origin's branch first, for testing a PR), `--no-update`, `--update-all` (kept for compatibility now that every run bumps every input; conflicts with `--no-update` and `--skills-only`), `--no-gc`, `--trace`, `--skills-only` (bump only `construct`; skip GC, the mirror and the mcpctl probe), `--no-flatpak`, `--detach-flatpak` (start the Flatpak update and return instead of following it). `preflight` only: `--full-update` (alias of `--update-all`, which there implies `--update-vendored`, `--update-ai-tools` and `--update-appimages`), `--update-vendored`, `--update-ai-tools` (run each out-of-band AI tool's own updater — `claude update`, `opencode upgrade`, … — after the switch; the list is `pkgs/preflight/src/ai_tools.rs`), `--update-appimages` / `--no-appimages` (every run asks Gear Lever which AppImages have updates, report-only; the first applies them, the second skips the check; `preflight appimage status` is the check alone), `--no-commit` (leave the bumps uncommitted), `--resume` (finish a run stopped at the switch's password prompt: switch what it built and commit the bumps it recorded in `~/.local/state/preflight-resume.json`; exit 3 when there is none, 5 when the checkout moved), `--reclaim`, `--no-network-wait` (carry on though `cache.nixos.org` is unreachable; by default the run pauses before the update checks and the build until it answers, up to 30 minutes, because the lookups fail offline and nix started offline drops the binary cache), `--repair-scratch` (restart `nix-tmp-loop` when the build scratch is read-only or its drive is gone, instead of stopping before the switch; constraint #59), `--gc-all`, `--journal-days <DAYS>`, `--mcp-deploy`, `--tui` / `-E` (or `--format explore` — full-screen TUI with checklist, overall gauge and scrollable output; the default for a rebuild at an interactive terminal, so the flag only adds a warning when it cannot open), `--cli` (or `--format human` — line output with the bottom status bar instead), `--accessible` / `--no-accessible` (Standard §18.1 linear accessible output; also `SPACECRAFT_A11Y`), `--no-notify` (suppress desktop/TTY/Zellij authorization alerts when waiting on `sudo` or `gitway-add`), `--term-protocols <LIST>` (force OSC 9;4 tab progress, OSC 52 copy (`y` in the TUI) and the kitty keyboard protocol on or off; also `SPACECRAFT_TERM_PROTOCOLS`; `src/term.rs`, detail in `docs/rebuild.md`), `--json` / `--format`. Every `update` flag also takes the word `upgrade`: `--no-upgrade` and `--upgrade-all` in all three; `--full-upgrade`, `--upgrade-vendored`, `--upgrade-ai-tools`, `--upgrade-appimages` and `--upgrade-flatpaks` in `preflight`.

`preflight`'s colours are the Steelbore theme roles in `pkgs/preflight/data/themes.json`, never hex typed in Rust; after the `construct` input moves, regenerate it with `python3 pkgs/preflight/data/gen-themes.py <construct>/steelbore-color-palette/assets/steelbore.toml > pkgs/preflight/data/themes.json`. Its `--format` accepts `human`, `json`, `jsonl`, `yaml`, `csv` and `explore`; `preflight schema` documents every flag.

`preflight` deliberately wraps **none** of the tools it drives onto PATH — pinning `vacuum` and `mcpctl` into its closure would freeze them (same reasoning as constraint #23). The raw command chain, each implementation's deliberate differences, the `flatpak-status` / `flatpak-update` / `flatpak-watch` / `flatpak-log` commands (and `preflight flatpak status|watch`), and the measured costs behind every flag are in **`docs/rebuild.md`** — read it before changing any of the three.

**Startup authorization:** all three authenticate before SSH, git sync or updates
(`sudo -v`, or a privileged `true` with doas/run0). Set
`PREFLIGHT_PRIVILEGE_TOOL=auto|sudo|doas|run0`; auto tries that order, preferring
sudo-rs on this system, and the chosen helper handles every privileged step.
Dry builds and read-only Preflight commands do not authenticate. Refusal stops
Preflight with exit 4 before maintenance starts. Credential caching and expiry
remain the helper's system policy; there is no background refresh. A later step
can prompt again after expiry, or when the helper's policy does not cache access.
The doas/polkit policy must permit the startup `true` probe. doas/run0 suspend
the TUI for each entire privileged command, including a cached rebuild.

## Architecture

- **Flake inputs**: declared in `flake.nix`, one comment each. Bump `theme` together with `construct` (both carry the same `steelbore.toml`). No third-party DE flakes.
- **Module namespace**: All opt-in modules use `steelbore.*` with `lib.mkEnableOption`. Toggled in `hosts/common.nix` (shared) and per-machine `hosts/<machine>/default.nix` (hardware toggles + march pin). `hosts/<machine>/default.nix` carries only what is genuinely per-machine (hostName, `steelbore.hardware.*`, CRD, the march pin); every other toggle goes in `hosts/common.nix`.
- **Color palette**: Standard §11 is a *family* of eleven adoptable palettes (Modern, Classic, and nine alternates — `theme list` names them), plus any local ones in `themes/`. `lib/palette.nix` selects one by slug (`active` in **`theme.nix`**, currently `steelbore` = Steelbore Modern; use `theme set <slug>`, and `theme try <slug>` to build a theme without editing anything) and resolves it to the §11.1 **role** tokens — `background`, `surface`, `surfaceAlt`, `foreground`, `accent`, `structure`, `success`, `error`, `warning`, `info`, `focus`, `border` — threaded as `steelborePalette` via `specialArgs`/`extraSpecialArgs`. **Never name a brand color** (`moltenAmber`, `voidNavy`, …); those identifiers are gone and naming one defeats the whole point — switching palettes is one word in `flake.nix` precisely because no consumer knows which palette is active. Values are read from `steelbore.toml` in the `construct` input, never retyped (§11.4). Roles a palette omits fall back (`info` → `structure` → `accent`, `surface` → `background`, `warning` → `error`, `focus` → `success`). **`surface`/`surfaceAlt` are fills only, never text** (§11.0.1 — Quantum Blue is 1.40:1 on the canvas); putting status-colored text on a surface also drops `structure` and `error` below the 4.5:1 AA floor on Modern, which is why the eww bar and dunst deliberately stay on the canvas.
- **Theme repository assets**: two rendering paths exist, on purpose. Bravais renders terminals, bars, WMs, the TTY and greetd from role tokens (`lib/terminal-theme.nix` and friends) — that path serves LOCAL themes too. For the formats Bravais never rendered — the VS Code / Antigravity extension, Zed and Lapce themes, libadwaita GTK 4 / GTK 3 named colours, KDE colour schemes, the Starship preset and Nushell's `color_config` — `lib/theme-assets.nix` maps the active slug to the Theme repository's generated file (`themeAssets.<x>`, threaded like `steelborePalette`). Each attribute is `null` for a local theme, and every consumer falls back to the token path (Starship, Nushell) or to the toolkit default (GTK, KDE). Editor themes are installed as the whole family (editors keep their own pickers); the active slug only selects the GTK/KDE/prompt rendering. Never copy a value out of a Theme file into Nix — read the file, or read the token.
- **Primary user**: `primaryUser = "mj"` is stated once in `flake.nix` and threaded via `specialArgs`/`extraSpecialArgs`; modules use `users.users.''${primaryUser}` / `home-manager.users.''${primaryUser}` — never a literal `mj`. (The `users/mj/` directory name is a stable path, not a restatement.)
- **Identity**: the OS is **Steelbore OS**, edition (os-release `VARIANT`) **Bravais**, vendor **Spacecraft Software**. Every name, id, URL, display string, logo icon name and release codename is stated once in **`lib/identity.nix`** and threaded as `steelboreIdentity` via `specialArgs` **and** `extraSpecialArgs`; packages (no `specialArgs`) `import ../../lib/identity.nix`. **Never retype the OS name, a URL or a codename in a consumer** — read `steelboreIdentity`. `modules/core/identity.nix` (always on) feeds it to `system.nixos.*` — os-release, lsb-release, the boot-menu titles, the TTY greeting and the initrd all follow. Release codenames are Steelbore OS's own Arabic-origin star names (`codenames`, read through `codenameFor`); **a NixOS release with no entry fails evaluation** (#46). A package argument holding the identity must not be called `identity` — `callPackage` fills it from `pkgs.identity` without error; use `steelboreIdentity`. The logos come from the **Spacecraft-Software/Branding** repo (non-flake `branding` input, threaded as `brandingSrc` to `pkgs/steelbore-branding` and `pkgs/steelbore-ksplash`); Bravais keeps no copy of any mark. **Never copy a mark from Branding into this repo**, and never use an emblem with a thin inner ring around the screw: that is the retired version (Branding's `AGENTS.md` lists how to tell) — a new logo arrives by `nix flake update branding`. They are recoloured at build time from the palette's `foreground` role (`modules/theme/branding.nix`), never from a literal.
- **Overlays**: Defined inline in `modules/core/nix.nix` — the sole location.
- **Home Manager**: Single user `mj`, config at `users/mj/home.nix`. Uses `useGlobalPkgs`, `useUserPackages`, `backupFileExtension = "backup"`. One concern per `users/mj/*.nix`; `home.nix` is identity + imports only.

## File layout

Only the entries that carry a rule; `eza -T --git-ignore` shows the rest, and `flake.nix` names every input.

```
modules/core/nix.nix       # Overlays live here (inline) — the sole location
modules/core/nix-tmp.nix   # Builder TMPDIR is a loop image at /mnt/nix-tmp, never /tmp (system-disk fallback; #28)
users/mj/rebuild-classic.nu        # THE Nushell `rebuild-classic` — one text, used as both the
                           #   config.nu `def` and the `rebuild-classic` binary (shell.nix)
users/mj/default-apps.nix  # THE ONLY xdg.mimeApps block + the FileManager1 D-Bus shadow
pkgs/default.nix           # callPackage index — THE list of in-tree packages; also packages.*
pkgs/<name>/               # One in-tree package each; also a flake output: `nix build .#<name>`
pkgs/update-vendored/      # THE vendored bumper (Rust): `nix run .#update-vendored -- [--check]` (see below)
pkgs/sync-skills/          # Rewrites .github/skills/ from the locked construct rev (Rust): `nix run .#sync-skills -- [--check]`,
                           #   run after skills-sync (CI: Skills Drift)
pkgs/preflight/            # THE supported rebuild orchestrator (Rust) — supersedes
                           #   `rebuild-classic` and scripts/rebuild-classic.sh; both now gate on it
scripts/rebuild-classic.sh         # POSIX/Bash port of `rebuild-classic` (keep ALL THREE in step)
lib/opencode-go.nix        # THE OpenCode Go models Claude delegates to, and what each is for (docs/ai-delegation.md)
lib/dropdown-terminal.nix  # THE drop-down terminal's class + command (Super+`); docs/keybindings.md
lib/tiling.nix             # THE tiling gap and new-column width every session reads
lib/wallpaper.nix          # THE wallpaper Niri, Margo and LeftWM show (a loose file under ~);
                           #   `cyc set` rewrites its `name` (pkgs/cyclorama, docs/cyclorama.md)
lib/identity.nix           # THE OS IDENTITY — name, ids, URLs, codenames; read as `steelboreIdentity`, never retyped
theme.nix                  # THE ACTIVE THEME — one word; `theme set <slug>` rewrites it
themes/<slug>.nix          # local themes (filename = slug); `base` to derive, or bind roles
default-apps.nix           # THE ACTIVE HANDLERS — one word per role; `app set <role> <slug>`
apps/<slug>.nix            # app drop-ins (filename = slug); may shadow a built-in entry
CONSTRAINTS.md             # Long form of "Known constraints" — read one `### N.` entry at a time
docs/                      # Long form of AGENTS.md sections: rebuild, skill-pointer, vendored-binaries, ai-delegation;
                           #   tiling-scrolling.md records the scrolling setup (tag tiling/scrolling-2026-12-18) to switch back to;
                           #   keybindings.md is THE cross-desktop key scheme (PRD §9)
```

**Legacy v0 artifacts at repo root — not part of the flake, do not edit:**
`home.nix`, `system.nix`, `ARCHITECTURE.md`, `BRAVAIS.md`, `USER_MANUAL.md`,
`implementation_plan.md`, `PackagesMissing.md`, `v0.zip`. Nothing imports them;
the *active* equivalents are `users/mj/home.nix` and `modules/packages/system.nix`.
Root `README.md`, `PRD.md`, `TODO.md`, `Packages.md`, `CHANGELOG.md`,
`NOTICE.md`, `CONTRIBUTING.md`, `CONSTRAINTS.md`, `TRADEMARKS.md` are current and tracked per "Documentation
maintenance" below — don't confuse the two sets.

## First-time bootstrap

Skills come from the `construct` flake input via `construct.homeManagerModules.default` (enabled as `spacecraft.construct` in `home.nix`). `agentPaths` in `home.nix` gives each harness a **mode**: `per-skill` (a real directory of one link per Construct skill) for the three that read only their own directory — Kiro, Qwen, Antigravity (`~/.gemini/config/skills`) — and `none` for the rest (hub readers, no reader at all, or Claude Code, which gets the skills from the claude.ai sync in `~/.claude/skills/synced`); never a directory symlink into the hub (#41). `~/.gemini/skills` is omitted because Gemini CLI reads `~/.agents/` directly. No manual clone is needed — a local Construct checkout is only for skill authoring.

`~/.agents/skills` is **a real directory of per-skill symlinks, not a store path** (`perSkillLinks.enable`): each Construct entry points through `~/.local/state/construct/current/<skill>`, and `current` aims at either `pinned` (the Home Manager link, tracking `flake.lock`) or `built` (a `nix build --out-link`, run ahead of the lock). Names Construct does not carry stay free for other installers (Orca's three skills) and are never clobbered or pruned. `skills-sync` bumps `construct`, builds this flake's `.#skills` at the new lock and moves the pointer — no rebuild, no sudo; `skills-status` and `skills-reset` inspect and undo it; `rebuild --skills-only` does it through a full switch. `skills-sync` also moves `flake.lock`: follow it with `nix run .#sync-skills` and commit both, or the Skills Drift workflow fails the next push (`.github/skills/` is the lock-derived copy the Copilot agent reads). Invariants that are easy to break:

- `current` only ever points at `pinned` or `built` — never at a bare `/nix/store/…` path, which has no GC root and is deleted by the next GC out from under every agent.
- Every activation re-points `current` at `pinned`; never make that seed conditional, or a later rebuild leaves agents on stale skills silently.
- `flake.nix` binds `constructSkills` once and hands the same derivation to `packages.skills` and `spacecraft.construct.package`; two separate builds give different store paths for identical trees and report drift forever.
- Moving `current` changes what every existing link resolves to, but a skill the moved-ahead tree **adds** is not linked, and one it **drops** dangles, until the next activation — `skills-sync` swaps the pointer only.

Agents cache skills at session start, so a mid-session sync is invisible until the harness restarts. The link layout, the reasoning behind each rule and the Grok exception are in **`docs/skill-pointer.md`**.

## Adding packages

Add to the appropriate `modules/packages/*.nix` file. Group by category, prefer Rust packages, add a comment with language. Example:

```nix
my-tool                    # Rust -- Description
```

After adding, update `PRD.md` (package inventory section) and `TODO.md` (relevant phase checklist).

## Changing fonts

**These fonts are a deliberate, pinned choice — leave them as configured.** Do **not** swap them out because a skill (e.g. `spacecraft-brand-guidelines`, `spacecraft-theme-factory`) prescribes a different typeface, because the Standard names a brand font, or because some default seems "more on-brand." Only change a font when the **user explicitly asks for that specific font change** — never as a side effect of applying a skill, theme, or brand guideline.

Current values: **UI and sans-serif = Hack Nerd Font**, **serif = DejaVu Serif**, **terminal and monospace = DejaVuSansM Nerd Font** (chosen by the user on 2026-12-28). Both are defined in `modules/theme/fonts.nix`; the terminal font is a one-line edit to `theme.font` in `lib/terminal-theme.nix`. The text consoles (TTYs) use **Terminus 24** (`ter-v24n`, a PSF font, `modules/core/console-font.nix`, constraint #52), a separate setting chosen by the user on 2026-10-21. The `STEELBORE OS` banner on every bar is set in **Black Ops One** (`lib/banner-font.nix`, `pkgs/black-ops-one`), chosen by the user on 2026-12-11 for the banners only.

The full procedure — getting the real fontconfig family with `fc-scan` (the build does NOT catch a wrong family name), the non-generated spots that still need editing by hand, and the verification steps — is in the `changing-fonts` skill (`.claude/skills/changing-fonts/`).

## Changing default applications

Which program handles what is a registry: **one word per role** in `default-apps.nix` at the repo root, with roles and the app catalog in `lib/default-apps.nix` and `users/mj/default-apps.nix` as the only consumer.

**The ROLE owns the MIME list, never the application** — an app's own `MimeType=` line is not a reliable statement of what it can open (constraint #22). **Never hardcode a `.desktop` id, a browser command, or an editor path in a consumer** — thread `steelboreApps` from `specialArgs`/`extraSpecialArgs` instead. Adding a second `xdg.mimeApps` block anywhere is the specific mistake this design replaced: two blocks merge silently until the day both name the same type, which is an eval-time conflict.

**`steelbore-defaults`** (Rust, `pkgs/steelbore-defaults`) shows what opens every type and changes one type or a whole role live, in every session; a choice outlives rebuilds until the declaration for that type changes. `app now` is its `--temporary` form (constraint #69).

The `app` commands, the role list, and how to add an app via `apps/<slug>.nix` are in the `default-apps` skill (`.claude/skills/default-apps/`).

## Key conventions

- **SPDX / REUSE**: every hand-written source (`.nix`, `.rs`, `Cargo.toml`, `build.rs`, `.sh`, `.nu`, a package's build-time `.py`) carries the `GPL-3.0-or-later` license tag inline as its first comment; the copyright tag comes from the copyright-only `aggregate` stanza at the bottom of `REUSE.toml` (globbed over `pkgs/*/`, `scripts/` and `users/mj/`). Header-less files (lockfiles, `.claude/**`, `.github/**`) go in the FIRST stanza, which carries both tags; third-party files keep their own stanza (the vendored protocol XML is HPND-sell-variant). Gate: `nix build --no-link '.#checks.x86_64-linux.reuse-lint'` — the same `reuse` CI builds — must pass (Standard §4.3).
- **Nix formatting**: every tracked `.nix` file is as `nix fmt` (the flake's own nixfmt) leaves it, except the legacy root `home.nix` / `system.nix`. Gate: `nix build --no-link '.#checks.x86_64-linux.nixfmt'`, which CI builds (`.github/workflows/nixfmt.yml`).
- **Rust-first**: Prefer memory-safe alternatives (sudo-rs over sudo, Sequoia over GnuPG, Nushell over bash, etc.)
- **Shells**: User login shell = `mjsh` (Operator, out-of-band at `~/.local/bin/mjsh`, set in `users/mj/default.nix`), root shell = Brush; terminals still launch Nushell explicitly. Bash module stays enabled (PAM requirement) but is not assigned as any user's login shell.
- **Default terminal**: WezTerm (`Mod+Return`) across GNOME, COSMIC, Plasma, Niri, LeftWM and Margo. LeftWM uses WezTerm's X11 backend; Rio stays installed and themed but its wgpu backend renders blank under startx-spawned Xorg.
- **Default editor**: msedit (`EDITOR`/`VISUAL` in home.nix)
- **Terminal configs**: Every terminal in `modules/packages/terminals.nix` is themed from `lib/terminal-theme.nix` — system-level configs in `/etc/` with Nushell as shell where the format allows (Rio at user level; Ptyxis/GNOME Console via dconf). Don't restate a count; WaveTerm is an AppImage outside Nix
- **ISO 8601**: All date/time displays use `%Y-%m-%d %H:%M:%S` 24h format
- **Keybindings**: one scheme across GNOME, Plasma, Niri, LeftWM and Margo, tabled in `docs/keybindings.md` with the file each session writes its keys in. Change one session, change all five, and update the table; GNOME and Plasma get the shared key *beside* their stock one wherever both fit (only their Super+1…9 dock/task-bar keys gave way).
- **Niri binds**: primary binds get `hotkey-overlay-title="..."` so they appear in `show-hotkey-overlay`; silent aliases (vim moves, mouse wheel, individual workspace 2-5 numbers) omit the title to keep the overlay readable.
- **`unstablePkgs` for always-latest / unstable-only packages**: `flake.nix` re-instantiates `nixpkgs-unstable` with `config.allowUnfree = true` and threads it into modules and HM via `specialArgs`/`extraSpecialArgs`. Active uses: `uv` (development.nix), `steam-run` (system.nix), `kiro-fhs` and `vscodium-fhs` (editors.nix), and the `o-tiling` GNOME extension (`modules/desktops/gnome.nix`, its UUID in `users/mj/gnome.nix`). Reach for `unstablePkgs.<name>` whenever a package is unstable-only on 26.11 or whenever stable's version lags meaningfully behind upstream.
- **`home.packages` for user-level packages**: Declared at the top of `users/mj/home.nix` (after `home.stateVersion`), always using `with unstablePkgs;`. Currently hosts the Rust toolchain (`rustup` + cargo subcommands). Use this instead of `environment.systemPackages` for packages that are user-specific rather than system-wide.
- **PATH in shell.nix**: Do **not** use `home.sessionPath` — it always prepends, causing user-local bins to shadow Nix-store ones. The out-of-band bin dirs are single-sourced in the `outOfBandDirs` list in `users/mj/shell.nix` (let block) and rendered into all three managed shells (bash via `posixPathAppend`, Nushell via `nuPathAppend`, Ion via `ionPathAppend`), each appending a dir only when PATH lacks it — every nested shell re-runs its init on an inherited PATH, so a blind append stacks a copy per level. **Adding a new out-of-band CLI bin dir = one edit to `outOfBandDirs`.** Current dirs: `~/.local/bin`, `~/.cargo/bin`, `~/.npm-packages/bin`, `~/.opencode/bin`, `~/Applications` (Gear Lever / hand-installed AppImages).

## Security

| Layer | Implementation |
|-------|---------------|
| Privilege escalation | `sudo-rs` (Rust), `execWheelOnly = true`. Standard `sudo` (C) is disabled. |
| SSH agent | `gitway-agent` owns `$SSH_AUTH_SOCK` at `${XDG_RUNTIME_DIR}/gitway-agent.sock`. `programs.ssh.startAgent` must stay `false` to avoid racing. `openssh_hpn` remains installed for general SSH workflows. |
| Screen lock PAM | `security.pam.services.gtklock = {}` is required — packages shipping `etc/pam.d/<service>` are invisible to PAM without explicit declaration. LeftWM (X11) locks with xsecurelock instead, rebuilt against its own `xsecurelock` PAM service (declared in `modules/desktops/leftwm.nix`; #45). |
| Secure Boot | `sbctl` (Rust) installed; not yet enrolled. |
| Fingerprint | `fprintd` + TOD (`libfprint-2-tod1-vfs0090`, locally patched). **Explicit** allow/deny policy in `modules/hardware/fingerprint.nix` — never for session entry (`greetd`, TTY `login`) or anything needing `PAM_OLDAUTHTOK` (`passwd`). `cosmic-greeter` is allowed only while it is merely the lock screen (the module derives this). Fingerprint authenticates; it cannot decrypt. |
| Keyring | gnome-keyring. Auto-unlocked by the greetd password via `pam_gnome_keyring`; `steelbore-keyring-check` (read-only, runs at session start) and `steelbore-keyring-unlock` (`Mod+Shift+U`, rescue) in `modules/desktops/shared.nix`. The gcr **3** prompter is load-bearing — see constraint #32. |

**Security bug reporting:** do not open public issues. Email
`Mohamed.Hammad@SpacecraftSoftware.org`. Default coordinated-disclosure window is
90 days from acknowledgment.

## Known constraints

One rule per trap. The full entry — the evidence, how it fails, how it was diagnosed — is under the same number in **`CONSTRAINTS.md`**: read that entry (`### N.`) before changing anything a rule touches, rather than loading the whole file. Numbers are permanent IDs cited from code comments; never renumber, and add a new constraint to **both** files.

1. **bash cannot be replaced via overlay** — stdenv builds every derivation with it (infinite recursion); assign Nushell/Brush as login shells instead.
2. **`programs.bash.enable` must stay true** — PAM builds and NixOS activation depend on it.
3. **task-master-ai is unbuildable in nixpkgs** — `ai.nix` ships an `npx` wrapper; keep the nixpkgs line commented out.
4. **claude-code, grok-cli, mimocode and qwen-code are out-of-band** — claude and grok self-update, mimocode and qwen-code are npm globals; `preflight --update-ai-tools` updates all of them; don't move them into Nix without a concrete reason.
5. **Stable/unstable package-name splits use the `or` fallback** (`pkgs.xinit or pkgs.xorg.xinit`) — keep it; for `gcr_3 or gcr` the order is load-bearing (#32).
6. **`useFetchCargoVendor` warnings** come from upstream COSMIC — harmless and not suppressible.
7. **Flake-input packages are threaded via `specialArgs` AND `extraSpecialArgs`** (as `gitway` is), never via overlays.
8. **`programs.ssh.startAgent` must stay `false`** — `gitway-agent` owns `$SSH_AUTH_SOCK`.
9. **A package's `etc/pam.d/<service>` is invisible to PAM** until declared as `security.pam.services.<service> = {}` in `modules/core/security.nix`.
10. **`rapg` NAR hash mismatch** after its source changes — fix with `nix flake update rapg`.
11. **Rio hangs at 100% CPU when closed by the X or a WM keybind on Wayland** — type `exit`; its font must stay the Mono variant (enforced in `lib/terminal-theme.nix`).
12. **Never add `rustc`/`cargo`/`rustfmt`/`clippy`/`rust-analyzer` beside `rustup`** — buildEnv collision; use `rustup component add`.
13. **`nil` is built with `doCheck = false`** in `flake.nix` — its upstream builtins-doc test is broken.
14. **chrome-remote-desktop 404s** when Google drops an old deb — bump it with `nix run .#update-vendored -- chrome-remote-desktop`.
15. **opencode-desktop must delete its `.musl.node` files and `*-musl` dirs** in `installPhase`, or autoPatchelf fails.
16. **Vendored `.deb`/tarball layouts drift between releases** — prefer globs over hardcoded filenames in `installPhase`, after grepping that nothing references the name.
17. **`nix flake check` is not a gate** (over 10 minutes) — use the stable toplevel build plus the unstable `drvPath` eval.
18. **Point Alpaca at the existing Ollama service** on `127.0.0.1:11434`, never its bundled one.
19. **`adguardvpn-cli` in TUN mode can displace the DoT+DNSSEC resolver** — prefer SOCKS, or TUN with `script` routing (#37); bump it via `update-vendored`, never its own `update`.
20. **Zellij's in-app configuration is reverted on every activation** — copy changes into `zellijConfigFile`; re-dump the keybind preset from the plugin, never hand-patch it.
21. **`services.displayManager.defaultSession` stays pinned by a plain definition** — two upstream `mkDefault`s collide on unstable; never `mkForce`.
22. **Handler roles own the MIME list, never the app** — an empty file is `application/x-zerosize`, which `text/plain` does not cover; diagnose with `gio info`, not `xdg-mime`.
23. **Engram needs an explicit `--db`** (its default is a relative path) and MCP binaries resolve by bare name on PATH — keep them Nix-provided; never symlink an old SQLite path.
24. **Obscura is built from source, not `unstablePkgs.obscura`** — keep the simdutf `librusty_v8` pin, `-p obscura-cli --bins` and `git` at build time; never set `BORING_BSSL_ASSUME_PATCHED`.
25. **The bar's hardware indicators come from `steelbore-beacon`** (PulseAudio, `EV_LED`, backlight `POLLPRI`) — never add a FnLock indicator.
26. **Only `//` comments in `eww.scss`** — a non-ASCII byte in `/* */` silently unstyles the bar; write `{beacon.caps}`; icon and value in separate labels; keep both bars in step.
27. **Antigravity Desktop and IDE come from `nixpkgs-unstable`** — a stale version is nixpkgs' to bump; keep the IDE's `--user-data-dir=$HOME/.antigravity-ide`, or it starts with an empty profile.
28. **`/` is a 16 GiB tmpfs** — aim every disk check at a real path (`/nix`, `/var/lib/flatpak`), never `/`.
29. **Escape Pod's side-button unit must never be wanted by `graphical-session.target`** (it would eat Niri's native mouse binds). Use `grab = "listed"` with exact pointer names in `mouseWorkspaceNav.deviceNames`, leaving keyboards and the TrackPoint ungrabbed; keep emergency exit 6 out of the restart policy. LeftWM uses the same command and retains its PID across theme reloads.
30. **A failed `home-manager-mj.service` strands every HM change while `nixos-rebuild` reports success** — check it first; a dotfile an app rewrites at runtime needs `force = true`.
31. **Qt reads CLDR, not glibc locales** — stay on `en_US`; any new locale must keep a colon time separator under CLDR; verify with `LC_ALL=<locale> date`.
32. **gcr-prompter exists only in gcr 3** — keep `pkgs.gcr_3 or pkgs.gcr` in that order; a Secret Service `Prompt` dies with its D-Bus connection, so unlocking needs one long-lived client.
33. **`programs.adb` is removed and fails evaluation** — install `pkgs.android-tools` only, no `adbusers` group; set `android_sdk.accept_license` in every nixpkgs instance that needs it.
34. **`/run/wrappers/bin` is first in PATH** — intercept `su` per shell (`suGuard`), never with a package, and exec `/run/wrappers/bin/su`.
35. **(Retired 2026-11-16)** The cosmic-comp three-finger patch is gone; Escape Pod supplies COSMIC's three-finger swipe (#57). If it ever comes back it needs `doCheck = false` — `checkPhase` exhausts memory.
36. **Never SIGKILL the sudo shim behind a hung `adguardvpn-cli disconnect`** — it strands a root tunnel; use `sudo steelbore-vpn tunnel stop --yes`.
37. **AdGuard TUN routing mode `none` carries no traffic** — use `script` mode with the root-owned `0700` `setup_routes.sh`; keep the split `/1` routes.
38. **Headless Xorg needs the `dummy` and `void` drivers**, which `xorg-server` lacks — the CRD package unions them; `switch-to-configuration` exit 4 means check `systemctl --failed`.
39. **The fingerprint reader survives S3 only with `power/persist=1`** (udev rule) — never stop fprintd from sleep hooks.
40. **Keep `dontStrip = true` on github-copilot-app** — strip plus autoPatchelf corrupts the first RELA entry and ld.so aborts, with no build-time signal.
41. **An agent's skills directory is never a directory symlink into `~/.agents/skills`** — agent-private writes (claude.ai's `synced/`, Codex's `.system/`) land in the shared hub for every other agent to read, and the old pointer guard swept the whole hub aside on every activation; use `agentPaths` modes (`per-skill` / `none`).
42. **`/boot` is a 196 MiB ESP that holds three XanMod kernel+initrd pairs** — keep `systemd-boot.configurationLimit = 3`; an `ENOSPC` in the bootloader step is `/boot`, not `/nix`.
43. **The Plymouth splash puts the initrd under a ~49 MiB ceiling** — never add `i915` to a Plymouth initrd (the splash runs on `simpledrm`); under Fairing the ThinkPad loads it through `steelbore.fairing.kmsModules` within the same ceiling; keep zstd `-19` without `--long`, and re-measure the built initrd after changing either splash clip or the strip geometry.
44. **X sessions stay under `share/xsessions` with Gantry's `xsession_wrapper = [ ]`** — Gantry treats only that directory as X11; under tuigreet's `--sessions` X sessions ran as "Wayland" and Electron apps (Orca) refused to start, and a wrapper would start a second X server.
45. **gtklock is Wayland-only (`ext-session-lock`) and cannot lock an X session** — LeftWM locks with xsecurelock via xss-lock, Gantry's screensaver drawn inside it by Alacritty `--embed` (WezTerm cannot embed); `steelbore-x-idle` owns the X idle timers and Caffeine clears them.
46. **Every NixOS release either channel builds needs a codename in `lib/identity.nix`** — `codenameFor` throws on a missing one, so bumping `nixpkgs-unstable` onto a new release fails evaluation until an Arabic-origin star name is added to `codenames`.
47. **`nixos-version` is `steelbore-version`'s alias** — the package ships `bin/nixos-version`, so `system.tools.nixos-version.enable` stays `false` or the system path collides; its record lives under `/run/current-system/sw/share/steelbore/`, not `/etc`, which sandboxes hide.

<!-- No constraint 48 exists; numbering resumes at 49. -->

49. **The pinned Codex `.deb` stays in `system.extraDependencies`** (`modules/packages/ai.nix`) — its URL is `…/latest/`, so a GC'd copy can only be refetched as the new upload and the rebuild fails on the hash; never drop the root.
50. **`steelbore-reticle` never opens a VT on a console switch** — logind spawns `autovt@ttyN` only on a VT nothing has open, so opening it then leaves it blank with no getty; open it on the first pointer event.
51. **`systemd.shutdownRamfs` stays off while a boot splash (Fairing or Plymouth) is on** — the pivot into it resets the console to text mode and drops the retained shutdown frame for the kernel console; turn it back on for a LUKS, LVM, MD or ZFS root.
52. **The console font is re-applied per VT** (`modules/core/console-font.nix`) — `systemd-vconsole-setup` runs before the framebuffer console takes over under a quiet boot, so its `setfont` fails with ENOSYS and nothing applies the font; keep the getty `ExecStartPre`, never force the fbcon bind before greetd; `systemd-vconsole-setup` stays skipped while greetd is up or queued to start, or its takeover re-run wipes Gantry's katakana font.
53. **`preflight` commits its bumps only after a successful switch and the `/etc/nixos` mirror, only on origin's default branch, on a new `chore/deps-bump-<date>` branch it never pushes** — a broken pin is never recorded as good, the mirror copies the built tree, and a PR branch's commits never ride into the deps PR; `main` is left without the bumps until that branch merges.
54. **Keep `dontStrip = true` on opencode-desktop** — stripping removes the Bun executable's application trailer, so its server becomes bare Bun and fails with `Script not found "serve"`; Desktop also reuses its versioned cached CLI, which needs repair after a broken build.

55. **Plasma opens Kickoff on a lone Super tap natively, on X11 as on Wayland** — keep `Meta` in the launcher binding and run no tap remapper (Escape Pod, xcape) that sends another launcher key: one tap would then toggle the menu open and shut. Never bind F13 to anything: XKB maps it to `XF86Tools` (the settings key).
56. **On X11 the X server can skip Escape Pod's virtual keyboard at login** — libinput reads it before udev tags it and refuses it for good, so the side buttons go dead while the service runs; the unit's `ExecStartPost` waits for `xinput` to list the keyboard and fails the start otherwise. Check `Xorg.0.log`, not the journal.
57. **Escape Pod's swipes go only to sessions whose desktop has none** — the touchpad is never grabbed, so the desktop sees every swipe; the session unit picks a configuration (3-finger left/right on COSMIC, none on GNOME or Plasma Wayland) and LeftWM's theme hook starts the all-swipes one, and the flake check guards it.
58. **Orca's own `orca-ide` registration cannot work under appimage-run** (it swallows `--appimage-extract`) — `users/mj/apps.nix` re-points `~/.cache/orca/appimage/launcher/installed` and ships an `orca-ide` wrapper; keep `programs.appimage` on.
59. **`nix-tmp-loop` is bound to the Expansion drive's mount unit, never a path unit** — a drive that drops off USB otherwise leaves `/mnt/nix-tmp` looping over a vanished image, hanging the build and then failing it read-only; `preflight` checks the scratch first and watches it during the build.
60. **COSMIC's `cosmic-session.target` must propagate its stop to `graphical-session.target`** (`modules/desktops/cosmic.nix`) — COSMIC's logout leaves that target active, and gnome-session's init worker then aborts at the next login, so GNOME does not start while Plasma still does.
61. **On Plasma, KWallet must not serve the Secret Service** — keep `apiEnabled=false` under `[org.freedesktop.secrets]` in `kwalletrc` and the KDE portal's `Secret` on `gnome-keyring`; otherwise `ksecretd` takes `org.freedesktop.secrets` first and every browser and Electron app reads a different Safe Storage key on Plasma than in every other session, and shows signed out.
62. **The symbolic emblem follows the colour scheme only under an icon theme with `FollowsColorScheme=true`** (Breeze, Papirus) — KIconLoader rewrites its `current-color-scheme` stylesheet only then; under any other theme it falls back to the palette's pale `foreground` and vanishes on a light panel again.
63. **The touchpad key writes the kernel's `inhibited` flag, so no desktop's own touchpad setting shows it off** — a udev rule gives the `input` group that one file (`modules/hardware/touchpad.nix`); it resets to on at boot, keep it that way, and run `udevadm trigger --subsystem-match=input --action=change` after the first rebuild.
68. **`steelbore-menu` hides entries by overriding them, so its files in `~/.local/share/applications` (`X-Steelbore-Menu=`) are never edited or deleted by hand** — use `steelbore-menu entry restore`; a shared name alone must never hide anything, and an entry is hidden only while the one kept instead still works.
69. **A file or link type nobody declares is opened by whichever claimant sorts first by name in COSMIC Files** — that is how PDF files opened in Brave. Find such types with `steelbore-defaults audit` and give them a role in `lib/default-apps.nix`; `~/.config/<desktop>-mimeapps.list` holds the user's live choices (`steelbore-defaults`, `app now`, COSMIC Files) and is never declared in Nix or deleted.

## Temporary: Ratspace crate downloads

**Remove this section when a Ratspace rebuild from an empty store succeeds
without it.** On this network, `fetchCargoVendor`'s downloads from
`static.crates.io` can time out while building `pkgs/ratspace`. Garbage
collection (`preflight` runs one) deletes the hand-added copy described below,
so a later rebuild can fail again. The error names
`ratspace-<version>-vendor-staging`.

1. Retry the build first. A retry has been enough before.
2. If it still fails, save the script below as `stage.py` outside the
   repository. Run it on the `Cargo.lock` of the pinned Ratspace revision:
   `python3 stage.py <Cargo.lock> <new-empty-dir>`. It downloads with `curl`
   and checks each crate against the lockfile checksum.
3. Compare `nix hash path <dir>` with `cargoHash` in
   `pkgs/ratspace/package.nix`. They must match, unless `Cargo.lock` changed;
   then the new value is the new `cargoHash`.
4. `nix store add --name ratspace-<version>-vendor-staging <dir>`, then build.

```python
import hashlib, pathlib, shutil, subprocess, sys, tomllib, concurrent.futures as cf
lock, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
(out / "tarballs").mkdir(parents=True, exist_ok=True)
shutil.copy(lock, out / "Cargo.lock")
pk = [p for p in tomllib.loads(lock.read_text())["package"] if p.get("source", "").startswith("registry+")]
def get(p):
    f = out / "tarballs" / f"{p['name']}-{p['version']}.tar.gz"
    for _ in range(8):
        if f.exists() and hashlib.sha256(f.read_bytes()).hexdigest() == p["checksum"]:
            return None
        subprocess.run(["curl", "-sSfL", "--connect-timeout", "20", "--max-time", "600", "--speed-time", "60", "--speed-limit", "200",
                        "-o", str(f), f"https://static.crates.io/crates/{p['name']}/{p['version']}/download"], check=False)
    return f.name
with cf.ThreadPoolExecutor(6) as ex:
    bad = [b for b in ex.map(get, pk) if b]
print(len(pk), "crates,", len(bad), "failed", bad[:10])
sys.exit(bool(bad))
```

**Still open: find a better fix.** Untested ideas: `cargoLock.lockFile`
(`importCargoLock`) fetches and caches each crate separately, so one timeout
costs one crate; a binary cache that keeps the built package; a GC root on the
vendor directory.

## Delegating to OpenCode Go

Claude Code plans and reviews; OpenCode Go models write the code. `lib/opencode-go.nix` is the registry (model id, monthly allowance, Contributor flag, what it is for) and `users/mj/ai-delegation.nix` renders one Claude Code subagent per entry into `~/.claude/agents/oc-<slug>.md`, plus the read-only reviewers `oc-glm-review` (general) and `oc-glm-security` (security only). **Change routing in the registry, never in a rendered agent file.** Contributor models train on prompts: public repos only. The order of a change is delegate → `oc-glm-review` (and `oc-glm-security` when it touches PAM, sudo, units, secrets, network services or downloads) → `coderabbit review` → PR → `@coderabbitai review` on GitHub (`.coderabbit.yaml` carries the review rules). The Go key, `~/.config/opencode/opencode.json` and both CodeRabbit sign-ins stay out of Nix. Long form: **`docs/ai-delegation.md`**.

## Vendored upstream binaries (`pkgs/update-vendored`)

Nineteen packages pin an upstream `version` + `hash` that `nix flake update` cannot touch: `claude-desktop`, `chrome-remote-desktop`, `ollama`, `goose-desktop`, `opencode-desktop`, `codex-desktop`, `github-copilot-app`, `adguardvpn-cli`, `obscura`, `coderabbit-cli`, `grok-build`, `rmpd`, `freemux`, `herdr-app`, `herdr-core`, `lap`, `lightningview`, `pic` (all in `pkgs/`), and `browseros` (inline in `modules/packages/browsers.nix`) — nineteen. The Artcraft suite's Flatpak bundles are pinned the same way, all thirteen in one file (`pkgs/artcraft/sources.nix`, updater target `artcraft`).

They are **declarative, not self-updating — never bump one by hand**; run `nix run .#update-vendored --` (`--check` to report only; a bump whose build fails is reverted, `--keep-failed` keeps it), or `preflight --update-vendored` to bump them as part of a rebuild. **Never restate a pinned version in prose** — point at the package file instead; the ollama 0.31.1 → 0.32.5 bump orphaned five hardcoded copies across modules and docs.

**Commit lock and version bumps without asking.** `preflight` does this itself after a successful switch on `main` (constraint #53); push its `chore/deps-bump-<date>` branch and open the PR. When `flake.lock` or a vendored package's `version` + `hash` shows up modified, commit it as part of the work — don't leave it unstaged or wait for the maintainer's go-ahead. Give it its own `chore(deps): bump …` branch and PR, or add it to a deps PR already open, never to an unrelated feature PR. Run the gates first, add a CHANGELOG `### Changed` bullet naming what moved (no version numbers), and if `construct` moved, commit the `nix run .#sync-skills` output with it.

Three exceptions, each explained in **`docs/vendored-binaries.md`**: `codex-desktop` pins an unversioned `…/deb/latest/` URL, so it breaks whenever OpenAI ships and the old artifact cannot be refetched; `grok-bot` is bumped by hand from a copied download URL with its `?_gl=` analytics parameter stripped; `skyroads` has been frozen since the 1990s. Do not add `grok-bot` or `skyroads` to the updater. Per-package failure isolation, the `up_github` tag options and the two-hash `obscura` bumper are in the `vendored-binaries` skill (`.claude/skills/vendored-binaries/`).

## Documentation maintenance

When making changes, keep these in sync:

- **PRD.md** — product requirements, architecture details, package inventories
- **TODO.md** — implementation checklist with `[✓]` markers, known issues, phase progress table
- **CONSTRAINTS.md** — a new constraint gets its entry there **and** a rule line under Known constraints here
- **`docs/*.md`** — the long form of a section here; change the two together
- **CHANGELOG.md** — a bullet under `[Unreleased]` for every user-visible change, under a Keep-a-Changelog type heading; never two adjacent identical headings

Use `[✓]` (not `[x]`) for completed items in TODO.md.

This file is the single agent-facing source of truth (Standard §5.7). There is no
second copy to keep in sync and no `CLAUDE.md`. It is tracked; `PRD.md` and
`TODO.md` are tracked as well.

## License and contribution policy

- **License:** GPL-3.0-or-later
- **Project posture:** personal hobby project. No warranty, no liability. PR acceptance is at the maintainer's sole discretion.
- **Before opening a PR:** open an issue first for non-trivial changes. Test with a real `toplevel` build (see Build and test commands) — not `nix flake check`, which times out — plus `nixos-rebuild dry-build --flake .#steelbore-thinkpad-unstable --show-trace`.
- **Names and logos** are covered by `TRADEMARKS.md`; the logo art in `assets/boot/` is CC-BY-SA-4.0 through `REUSE.toml`, as is the art in the Branding repo. Do not use the Steelbore marks for a new product or package name without the maintainer's say-so.
- **Commits:** Conventional Commits prefix (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`), subject ≤ 72 chars, imperative mood, body wrapped at 72 columns. **Signed & Verified — mandatory** (Standard §6.3): Ed25519 SSH commit signing (`commit.gpgsign=true`, `gpg.format=ssh`, signing key registered as a *Signing* key on GitHub). Do **not** use `git commit -s` (DCO sign-off) — that is a different mechanism and does not satisfy this requirement.
- **Forking:** encouraged under GPL-3.0-or-later when goals diverge.

---

*Maintainer:* Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
*License:* GPL-3.0-or-later
*Project:* Bravais — a Steelbore OS NixOS distribution
