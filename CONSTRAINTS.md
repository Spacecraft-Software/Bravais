# CONSTRAINTS.md — Bravais known constraints

The long form of the **Known constraints** list in `AGENTS.md`. Every entry
records a trap, the evidence behind it, and how it was diagnosed. `AGENTS.md`
carries a one-line rule for each and is loaded into every agent session; this
file is read on demand. Jump to the entry you need (`### 29.`) rather than
loading the whole file.

Numbers are permanent identifiers, cited from code comments as
"constraint #N". Never renumber. A new constraint takes the next number here
**and** gets a rule line in `AGENTS.md`; a retired one keeps its number and
says so.

### 1. bash cannot be replaced via overlay

`pkgs.bash` is used by stdenv for building every derivation. Overriding it creates an infinite recursion. Workaround: exclude from login shells, assign Nushell/Brush instead.

### 2. `programs.bash.enable` must stay true

Disabling it breaks PAM builds (`userdel.pam`). NixOS activation scripts depend on the bash module.

### 3. task-master-ai

npm build is broken in nixpkgs and unfixable via overlay. Upstream's `package-lock.json` omits the platform-specific optionalDependencies of `@biomejs/biome` (devDep) and `esbuild` (workspace devDep). `npm ci` validates the lockfile against package.json before any `--omit=optional` or fetcher-v2 logic kicks in, so it always fails. Workaround: `modules/packages/ai.nix` ships a `task-master` shell wrapper that runs `npx -y --package=task-master-ai task-master "$@"` against `pkgs.nodejs`. First invocation populates `~/.npm/_npx`; later ones are near-instant. The nixpkgs `task-master-ai` line stays commented out.

### 4. Out-of-band CLIs: claude-code, grok-cli, mimocode, qwen-code

All installed outside Nix. `claude-code` and `grok-cli` live in `~/.local/bin/` and update themselves (`claude update`, `grok update`). `mimocode` and `qwen-code` were curl installs (`~/.mimocode/bin/`, `~/.local/lib/qwen-code/` behind a `~/.local/bin/qwen` wrapper) until 2026-10-13, when their own updaters proved unable to update those installs (`mimo upgrade`: "unsupported update channel: curl"; `qwen update`: registry error); they are now npm globals in `~/.npm-packages` (`@mimo-ai/cli`, `@qwen-code/qwen-code`), updated by `npm update --global`. Kilo and Kimi Code moved the same way for the same reason. `preflight --update-ai-tools` runs every one of these updaters (`pkgs/preflight/src/ai_tools.rs`). The `claude-code` entry in `modules/packages/ai.nix` stays commented out; `unstablePkgs.claude-code` is the re-enable path. Don't move these into Nix without a concrete reason — their release cadence outpaces nixpkgs-unstable pickup.

### 5. Stable/unstable package-name splits

Some packages were promoted from a sub-attr to top-level on unstable while still living under the old path on the previous stable. Now that stable is 26.11, several of these splits no longer apply — but the `or`-fallback idiom remains in the tree as defence in depth. Examples: `(pkgs.xfce4-terminal or pkgs.xfce.xfce4-terminal)`, `(pkgs.xinit or pkgs.xorg.xinit)`, and `(pkgs.gcr_3 or pkgs.gcr)` in `modules/core/keyring.nix` -- that last one (no longer reached since stable 26.11 also carries `gcr_3`) is the ABI-suffix variant of this split and is the one case where the fallback order is not interchangeable, because the retired name throws rather than being absent (constraint #32). The `swww` → `awww` rename also changed binary names, so `wallpaperPkg = pkgs.awww or pkgs.swww;` is paired with `wallpaperBin = if pkgs ? awww then "awww" else "swww";` and spawn-at-startup uses `${wallpaperPkg}/bin/${wallpaperBin}-daemon`. Audit and simplify as channels converge; otherwise leave the fallback in place. New deprecations from a stable→unstable promotion should follow the same pattern.

### 6. `useFetchCargoVendor` warnings

Come from upstream COSMIC packages. Harmless, cannot be suppressed from user config.

### 7. External flakes are threaded via `specialArgs` / `extraSpecialArgs`

`gitway` (`github:Spacecraft-Software/Gitway`, tracks `main`) is the canonical example. Add the input in `flake.nix`, append it to the `outputs = { ... }` arg list, and inject it into both `specialArgs = { inherit steelborePalette gitway ...; }` and `home-manager.extraSpecialArgs = { inherit steelborePalette gitway ...; }` in `mkBravais`. Modules that consume it accept it in their function signature (e.g., `{ config, lib, pkgs, gitway, ... }:`) and reference its package as `gitway.packages.${pkgs.stdenv.hostPlatform.system}.default`. Do this for any future flake-input-derived package -- do NOT use overlays for it.

### 8. `programs.ssh.startAgent` must stay `false`

`gitway-agent` (Home Manager service) owns `$SSH_AUTH_SOCK` at `${XDG_RUNTIME_DIR}/gitway-agent.sock` and conflicts with the system `ssh-agent.service`. Re-enabling `programs.ssh.startAgent` would race gitway-agent for the socket. `openssh_hpn` is still installed for general-purpose `ssh`/`scp`/`sftp`/`rsync -e ssh` against non-GitHub hosts -- those tools talk to `gitway-agent` over the OpenSSH agent wire protocol transparently.

### 9. Package PAM files don't auto-install

Packages that ship `etc/pam.d/<service>` in their Nix store path (gtklock, swaylock, etc.) aren't visible to PAM until declared via `security.pam.services.<service> = {};`. Without the declaration the service is unknown to PAM and authentication fails silently (any password rejected). Declare in `modules/core/security.nix`.

### 10. Path-input NAR hash mismatch (`rapg`)

`rapg` is the only remaining path-flake input (wrapper at `flakes/rapg/`), content-addressed in `flake.lock`. If its source tree changes, `nixos-rebuild` fails with `error: NAR hash mismatch in input 'path:...'`. Fix: `sudo nix flake update rapg` (or `nix flake update rapg` if your daemon allows). The five local Rust-app path inputs that used to live here (`loran`, `doas-rs`, `reel`, `rget`, `whatshell`) were removed — `pkgs.doas` (upstream C doas) covers the doas case.

### 11. Rio close-button hangs at 100% CPU on Wayland

Upstream bug [raphamorim/rio#1589](https://github.com/raphamorim/rio/issues/1589), present since v0.4, still open in v0.4.5 (both stable and unstable). Switching channels won't help. Workaround: type `exit` to close Rio — that exits via the shell and works cleanly. Clicking the X or using a WM close keybind triggers the broken winit path. **Rio's font must use the Mono variant** (proportional renders icons wider than one cell) with `"Symbols Nerd Font Mono"` extras — enforced automatically by the `rioToml` emitter in `lib/terminal-theme.nix` (`"${theme.font} Mono"`).

### 12. `rustup` conflicts with standalone nixpkgs Rust components in buildEnv

`rustup` from nixpkgs ships proxy shim binaries for `rustc`, `cargo`, `rustfmt`, `clippy`, `rust-analyzer`, and more. Installing any of these as separate Nix packages alongside `rustup` in the same HM profile causes a `pkgs.buildEnv` collision (exit code 25). Do not add `rustc`, `cargo`, `rustfmt`, `clippy`, or `rust-analyzer` to `home.packages` or `environment.systemPackages` while `rustup` is present. Get the toolchain via `rustup install stable && rustup default stable && rustup component add rust-analyzer` after rebuild instead.

### 13. nil LSP tests failing

Upstream Nix builtins documentation updates changed docstrings and broke `nil`'s builtins documentation test. Resolved by overriding the `nil` flake input package with `doCheck = false` in `flake.nix`.

### 14. chrome-remote-desktop 404

Google regularly removes old deb releases from their mirror. Rebuilds fail with 404 unless the version is bumped to the latest using `nix run .#update-vendored -- chrome-remote-desktop`.

### 15. opencode-desktop auto-patchelf musl error

The deb package contains unused Alpine Linux/Musl native addons (under `node_modules`). Since `autoPatchelfHook` runs on all libraries recursively, builds fail on glibc systems unless the `.musl.node` files and `*-musl` folders are explicitly removed in `installPhase`.

### 16. Vendored `.deb`/tarball layouts drift silently between upstream releases

A version bump can move files the `installPhase` hardcodes, and the failure only appears at build time. claude-desktop 1.24012.11 renamed its desktop entry `claude-desktop.desktop` -> `com.anthropic.Claude.desktop` (reverse-DNS app ID matching `StartupWMClass`, so docks group windows); binary, icons and `Exec=` were unchanged. Prefer globs over hardcoded filenames when the exact name doesn't matter (`install -Dm644 -t $out/share/applications usr/share/applications/*.desktop`) -- but only after grepping that nothing references the file by name.

### 17. `nix flake check` is not a usable gate here

It builds the full closure of BOTH channels and exceeds 10 minutes. Use the pair that actually covers the ground instead: `nix build .#nixosConfigurations.steelbore-thinkpad.config.system.build.toplevel` (stable, real build) plus `nix eval --raw .#nixosConfigurations.steelbore-thinkpad-unstable.config.system.build.toplevel.drvPath` (unstable, eval only), then `nix build --no-link '.#checks.x86_64-linux.reuse-lint' '.#checks.x86_64-linux.nixfmt' '.#checks.x86_64-linux.niri-config'` for the cheap checks the pair drops. The eval-only form `nix flake check --no-build` (what CI's copilot-setup-steps.yml runs) is fine; it is the bare, building form that is not a gate.

### 18. Alpaca must be pointed at the existing Ollama service

The `com.jeffser.Alpaca` Flatpak can manage its own bundled Ollama, but `steelbore.services.ollama` already runs one on `127.0.0.1:11434`. Configure Alpaca to use that instance (Preferences -> Instances); two servers compete for the same models and RAM.

### 19. AdGuard VPN CLI in TUN mode displaces the encrypted resolver

`adguardvpn-cli` opens `/dev/net/tun` and rewrites `/etc/resolv.conf`, which systemd-resolved owns here while running DoT + DNSSEC (`modules/core/dns.nix`). SOCKS mode (`adguardvpn-cli config set-mode SOCKS`) is unprivileged and leaves resolved alone -- prefer it. TUN mode needs `sudo`, or a `security.wrappers` entry granting `cap_net_admin`, because a Nix store path cannot carry file capabilities. Its built-in `update` / `check-update` cannot write to the read-only store; bump via `update-vendored`. Note `adguardhome` (installed, DNS blocker) is a **different product**.

### 20. Zellij's in-app Configuration screen does not survive a rebuild

`home.activation.zellijConfig` (`users/mj/apps.nix`) re-installs the Nix-rendered `config.kdl` on every activation, so anything zellij persists at runtime is reverted (the displaced file lands in `~/.config/zellij/config.kdl.bak.N`). To keep an in-app change, copy it into `zellijConfigFile`. The keybinds block there is the **Unlock First (non-colliding)** preset -- `Ctrl g` unlocks, single keys then enter modes, `default_mode "locked"` -- held as the *verbatim* `clear-defaults=true` dump zellij's Configuration plugin emits: zellij has no `keybinds preset "..."` directive and `zellij setup --dump-config` only emits the *Default* preset, so re-copy from the plugin's output rather than hand-patching individual binds. `clear-defaults=true` also means new upstream default binds never appear until the block is re-dumped. Validate a rendered config with `ZELLIJ_CONFIG_FILE=<store path> zellij setup --check` (expect "[CONFIG FILE]: Well defined.").

### 21. `services.displayManager.defaultSession` must stay pinned

the five desktops are enabled at once, and upstream modules claim this option at equal priority: `plasma6.nix` sets `mkDefault "plasma"`, and `niri.nix` on nixos-unstable added `mkDefault "niri"`. Two `mkDefault`s with different values collide ("conflicting definition values") and fail evaluation on the unstable channel. `modules/login/default.nix` settles it with a *plain* definition (`= "niri"`, priority 100 > mkDefault's 1000 -- no `mkForce` needed). The option is inert here (the greeter reads the session directories itself and remembers a returning user's session): pinning it left the stable `toplevel` store path byte-identical. Expect more of these as desktop modules gain opinions; the fix is always a plain definition, not `mkForce`.

### 22. An empty file is `application/x-zerosize`, and a `text/plain` default does not cascade to it

`x-zerosize` is not a subclass of `text/plain` (check `share/mime/subclasses`; it has no entry), so binding `text/plain` leaves it unhandled. This is exactly what a file manager's "New file" creates, which is how COSMIC Files opened *gedit* while `text/plain` pointed at cosmic-edit: `com.system76.CosmicEdit.desktop` declares `MimeType=text/plain;` alone, `org.gnome.gedit.desktop` declares `text/plain;application/x-zerosize;`, and the unbound type fell through to desktop-entry cache ordering. The general lesson is that **an app's own `MimeType=` line is not a reliable statement of what it can open** -- so `lib/default-apps.nix` gives every handler *role* the full MIME list and binds it wholesale to whichever app fills the role. Diagnose with `gio info -a standard::content-type <file>` (`xdg-mime query filetype` reports `text/plain` for an empty file and will mislead you) and `gio mime <type>`. Adding a text format = one line in the role's list, never in a consumer.

### 23. Engram's `--db` default is a bare RELATIVE path, and every MCP binary is resolved by bare name

`engram --db` defaults to the string `engram.db` (no XDG fallback), so any invocation without `--db` silently creates a NEW, empty SQLite store in the current directory. Two such strays accumulated, and one mattered: the `skill-description-1000` rule that `/spacecraft-software/AGENTS.md` documents as readable via `engram rule list --scope spacecraft-software` lived only in `/spacecraft-software/engram/engram.db`, so the documented command returned nothing from every other directory. Fixed by `ENGRAM_DB` in `users/mj/shell.nix` (pointing at `${config.xdg.dataHome}/engram/engram.db`), *and* an explicit `--db` in `mcp-servers/mcp.toml` -- both, because the env var only reaches login-session descendants while a harness started from a desktop entry or Flatpak may have a pruned environment. Separately: **`mcp.toml` resolves `engram`, `crates-mcp` and `bravais-cli` by bare name on PATH**, so whatever is in the user profile *is* what every MCP host spawns -- which is why all three are Nix-provided (constraint: never let one drift back to `cargo install`). Note `~/.cargo/bin` is APPENDED to PATH (`outOfBandDirs`), so a Nix copy always wins; a leftover cargo build is confusing but not shadowing. Finally, **do not add a compatibility symlink at an old SQLite path** -- SQLite derives the `-wal` name from the path as opened, not the resolved target, so two writers reach the same inode through different WAL files.

### 24. Obscura cannot come from nixpkgs, and four things about building it are counter-intuitive

`obscura` *is* in nixpkgs-unstable and *is* prebuilt in `cache.nixos.org`, so `unstablePkgs.obscura` looks like the obvious one-line answer. It is not: nixpkgs pins **0.1.10**, which predates the `obscura-render` crate *entirely* -- the crate does not exist in that tree, so there is no `render` feature to enable at any price. Render first ships in **v0.2.0**. Hence the source build in `pkgs/obscura/`, and hence the lost binary cache. The rest, in the order you will hit them: (a) **`pkgs.deno.librusty_v8` is the wrong V8** -- deno and Obscura track different V8 releases (see `pkgs/obscura/librusty_v8.nix` for the current pair), so that file pins its own; check the lock before "simplifying" it away. An Obscura release that moves `deno_core` fails as a **link** error in the `obscura-js` build script (undefined `simdutf__*` symbols), not as a version mismatch -- `update-vendored` bumps obscura but deliberately not this pin, so bump it by hand to the lock's `v8` version. The same symptom also means the wrong archive **variant**: `$RUSTY_V8_ARCHIVE` bypasses the v8 build script's feature-based choice of prebuilt, and `deno_core` 0.412 enables `simdutf`, so the pin must fetch `librusty_v8_simdutf_release_*` (the `features` binding in that file). (b) The tree is a **virtual workspace**, so `cargo` rejects `--features` unless a package is selected -- `cargoBuildFlags = [ "-p" "obscura-cli" "--bins" ]` is load-bearing, not an optimisation, and `--bins` is what keeps `obscura-worker` (required by the parallel `scrape`) alongside `obscura`. (c) **`stealth` needs `git` at build time**: `btls-sys` runs `git init` + `git apply` over the BoringSSL copy vendored in its own crate (nothing is cloned; BoringSSL is fully vendored, and Go is *not* needed because `deps/boringssl/gen` ships pre-generated sources). `BORING_BSSL_ASSUME_PATCHED=1` silences the failure but **skips `boring-pq.patch`**, so the ClientHello loses the post-quantum key exchange modern Chrome offers -- which is precisely the fingerprint `stealth` exists to reproduce. Supply `git`; do not take the shortcut. (d) **`obscura --version` reports `0.1.0` at every tag** -- upstream never bumped `workspace.package.version`, so the crate string and the release tag disagree. Do not "fix" the derivation's `version` to match the binary, and do not add a `testers.testVersion` check expecting them to agree.

### 25. The bar's hardware indicators come from one daemon, and FnLock is not among them

`pkgs/steelbore-beacon` blocks on three kernel event sources and writes one JSON line per change, which both bars read with a single `deflisten`. The three sources, and why each is the one it is: (a) **PulseAudio** via `libpulse-binding`, resolving the default sink/source by name on every event rather than caching an index, because plugging in a headset changes which device is default; (b) **`EV_LED` from `/dev/input/event*`** for Caps/Num Lock -- the kernel emits it whichever process toggled the lock, so it is correct under X11 and Wayland alike, unlike `xset q`, which reports *Xwayland's* keyboard under Niri and will quietly lie. LED-class sysfs (`/sys/class/leds/input0::capslock/brightness`) is fine to *read* for the initial value but does **not** support `poll()` -- the LED core never calls `sysfs_notify` -- so it cannot be an event source; (c) **`POLLPRI` on `/sys/class/backlight/intel_backlight/actual_brightness`**, which the backlight core *does* `sysfs_notify`. Watch `actual_brightness`, not `brightness` (requested vs. achieved), and re-`read()` the attribute to completion each wakeup or `poll` spins forever. **FnLock is deliberately absent and must not be added**: this T490s exposes no `fn_lock` attribute anywhere under `/sys`, and no input device advertises `KEY_FN_ESC` -- the EC swallows Fn+Esc entirely. Any indicator would be inference that desynchronizes after the first resume, which is worse than no indicator. Reading `mj`'s membership in the `input` group is what makes (b) work rootless; `video` covers the backlight.

### 26. A `/* */` comment in the Eww SCSS breaks the bar if it contains any non-ASCII byte

SCSS strips `//` line comments but *preserves* `/* */` block comments into the CSS it hands GTK, and GTK's CSS parser rejects any non-ASCII byte inside one with the thoroughly misleading `error: unknown @ rule`. A single `§` or em dash in a block comment is enough, and nothing in `nixos-rebuild` catches it -- the config evaluates and builds fine, the bar just renders unstyled. **Use `//` for every comment in `eww.scss`**, which is what the surrounding blocks already do. Two related traps in the same file: `:visible beacon.caps` looks for a variable *literally named* `beacon.caps` and errors, so field access must be wrapped as `:visible {beacon.caps}`; and `max-width` (already in the LeftWM `.window-title` rule) is not a GTK CSS property and logs an error at every start -- pre-existing, harmless, and not something a new change introduced. Validate a rendered pair before shipping: `nix eval --raw '.#nixosConfigurations.steelbore-thinkpad.config.home-manager.users.mj.xdg.configFile."eww/eww.yuck".text'` into a scratch dir, then `eww --config <dir> --no-daemonize daemon` and read the log. Remember there are **two** bars to keep in step -- `users/mj/eww.nix` (Niri) and `modules/desktops/leftwm.nix` (LeftWM) -- with no shared fragment between them. Finally, **do not put an icon and its value in one interpolated string and reason about the gap from the `nf-md-*` prefix** -- these glyphs do not share metrics. Measured in JetBrainsMono Nerd Font (advance 600 for all): `md-battery` RSB **+50** (ink inside its advance, hence no literal space), but `md-volume_high` **-150**, `md-brightness_5` **-342** and `md-numeric` **-318** all overflow, while `md-volume_medium` **+19** and `md-volume_low` **+112** do not. Volume therefore *switches* between overflowing and not as the level crosses 66% and 33%, so no fixed choice of space/no-space is right in every state -- with a space the gap visibly jumps, without one the ink runs into the first digit. The fix is to stop letting glyph metrics set the gap at all: put the icon and the value in **separate labels** inside a `(box :spacing N)`, which is measured in pixels. Measure before assuming, with `fontTools`: `TTFont(f)['hmtx'][glyphname]` for the advance and `glyf[glyphname].xMax` for the ink, RSB = advance - xMax.

### 27. `nix flake update antigravity-nix` cannot make Antigravity newer

the Antigravity version is a `version` + `hash` pair inside *that input's* `artifacts/versions.json`, which is the `update-vendored` problem one repo upstream: a flake update moves the input, never the pins inside it. Between 2026-07-21 and 2026-08-19 the input was already at `master` HEAD on every rebuild, so the update was a genuine no-op while the IDE sat four releases behind (2.1.1 vs 2.5.5). Nothing in a rebuild said so. The upstream cause was `update.yml`'s **`Build Antigravity SDK` step being a hard gate**: `google-antigravity` 0.1.12 ships protobuf gencode 7.35.0 against a nixpkgs runtime of 6.33.0, protobuf refuses a runtime older than its gencode, and the workflow died before `Create Pull Request` -- an optional pre-1.0 Python package gating three stable products. Upstream now builds IDE/Desktop/CLI as the hard gate and reports the SDK as a soft check. `rebuild` additionally runs an `antigravity-status` probe after the flake update, comparing the lock's pinned IDE version against Google's releases endpoint and warning (never failing -- a brief Cloud Run outage must not abort a rebuild) when they diverge. **Do not "fix" a stale Antigravity by editing anything in this repo**; the pin lives in `github:UnbreakableMJ/antigravity-nix`, and the fix is `./scripts/update-version.sh` there plus a PR to `master`. **`https://antigravity.google/download` is the source of truth -- check it every time antigravity-nix is touched.** Its Cloud Run `/releases` endpoint is not trustworthy: it served a 2026-05-19 Desktop build for months while the page linked 2.3.1 (2026-07-16) then 2.8.1 (2026-08-13), and trusting it once downgraded the pin by two releases. Read the page carefully -- an artifact URL (`storage.googleapis.com/...`, `edgedl...`) is evidence, a `v1.2.3` link to `/changelog` is marketing copy that lags; the CLI shows `v1.1.14` as a changelog link while linking no CLI artifact at all, and its endpoint's 1.1.15 is genuinely a day newer. **`Last-Modified` on the artifact is the only signal that orders builds**, and the execution id is emphatically not one -- Desktop `2.0.0-6324554176528384` carries a higher id than `2.3.1-5358163105546240` and was built two months earlier. Fetch the page with `curl --compressed` or the body is binary and every grep silently finds nothing. Two traps in that script: its `#!/usr/bin/env nix-shell` shebang is what supplies `jq`, so running it as `bash scripts/check-version.sh` reports `Current version: unknown` and four API errors that look like dead endpoints and are not; and its `is_downgrade` guard deliberately refuses the Desktop app's releases endpoint when that reports older than the pin, which is normal and not a failure.

### 28. `/` is a 16 GiB tmpfs here, so `df -h /` never shows the disk that fills

`/nix`, `/var`, `/home`, `/spacecraft-software` and `/mnt` are all bind-mounted subtrees of `/dev/nvme0n1p5` (203 GiB), while `/` is memory. Any free-space check aimed at `/` reports ~16 GiB free forever, no matter how full the real partition is. This silently defeated two checks at once: `rebuild`'s "disk before/after" banners and `flatpak-status`'s `free` field, whose whole purpose is answering "is there room for a 4.4 GB Flatpak update". Both now target `/nix` and `/var/lib/flatpak`. **Aim any new disk check at a real path, never `/`** -- and when accounting for a full partition, measure every subtree (`du -xsh /nix /var /home ...`) rather than subtracting one from `df`: the bind-mount layout makes "everything I did not measure must be X" a very easy and very wrong inference. Measured 2026-08-19: `/home` 84 GiB, `/nix` 38 GiB, `/var` 28 GiB -- ordinary usage, not a leak. Separately and genuinely: `/mnt/nix-tmp` is meant to be a loop image on the removable Expansion drive, and with that drive unplugged `modules/core/nix-tmp.nix` falls back to the system disk "transparently" -- but a build killed part-way leaves its scratch tree behind and **`nix-collect-garbage` does not touch the builder TMPDIR**, so the rebuild's own GC reports success without clearing it. Thirteen such orphans dating to 2026-06-01 were found and removed; they were small, so this is a slow leak to bound rather than a disk-filling emergency. The tmpfiles rule now carries a `10d` age instead of `-` for exactly that reason.

### 29. Side-button workspace navigation must stay outside native-button sessions and grab only the configured mice

**Updated 2026-11-03:** Escape Pod replaces xremap in
`modules/desktops/mouse-workspace-nav.nix`. Back (`BTN_SIDE`) still goes right
and forward (`BTN_EXTRA`) goes left: through Super+Right/Left (one column) in
the base configuration that GNOME and Plasma use, and through
Super+Ctrl+Right/Left (one workspace) on COSMIC and LeftWM (updated
2026-12-14). GNOME,
Plasma and COSMIC keep their session targets; never use
`graphical-session.target`, because Niri binds the physical buttons natively.
Margo also keeps its native bindings. LeftWM's startx theme hooks use the same
read-only `mouseWorkspaceNav.command` and a PID file; a theme reload retains
the running PID rather than replacing it with a duplicate process that exits
on Escape Pod's instance lock.

`mouseWorkspaceNav.deviceNames` is an explicit list of relative-mouse interface
names. The generated TOML uses `grab = "listed"`, with button shortcuts only
under those devices. The ThinkPad names its UGREEN receiver mouse and BLE
mouse interfaces. A vendor/product pair alone would also match the receiver's
keyboard interfaces. Unlisted keyboards and the TrackPoint remain ungrabbed,
preserving lock LEDs and middle-button scrolling. Unsupported pointers stay
ungrabbed; hotplug is handled by Escape Pod itself. The user service retains
the exit-6 restart exclusion; the mouse-only recovery path is below.

**Recovery in mouse-only mode:** unlisted keyboards are not observed by the
daemon, so its keyboard emergency chord cannot fire here. Keyboard input
remains available. In GNOME, Plasma or COSMIC run
`systemctl --user stop escapepod-mouse-workspace-nav.service`; an explicit
stop does not trigger `Restart=on-failure`. In LeftWM, run
`~/.config/leftwm/themes/current/down`, which sends SIGTERM to the recorded
Escape Pod process and also stops the theme's overview helpers. SIGTERM
releases held output keys and pointer grabs. To resume, start the user
service again, or reload the LeftWM theme.

The live GNOME session migration was checked on 2026-11-03: the maintainer
confirmed both directions, clicking, movement and scrolling. The daemon
reported only the two UGREEN mice grabbed, no held keys and no restarts.
Bravais now supplies the package and config declaratively. A local user-unit
override from that trial must be moved into its backup directory after a
successful system activation to expose the generated unit; keep the old
`steelbore-mouse-workspace-nav` unit masked until the old generation is retired.

The following xremap diagnosis is historical; its ignore-list and variant
instructions describe the replaced implementation:

Mutter's keybinding schemas, KWin's shortcuts and cosmic's RON bindings all take keyboard accelerators only; no nixpkgs GNOME extension binds side buttons (`gnomeExtensions.panel-scroll` is scroll-on-the-panel only), and under Wayland an extension cannot reliably grab pointer buttons over an application window. `modules/desktops/mouse-workspace-nav.nix` therefore remaps `BTN_SIDE`/`BTN_EXTRA` **below the compositor** with `xremap` (Rust) into **Super+Ctrl+Left/Right**. That combo is not arbitrary: it is already the shipped default for this exact action in **Plasma** (`Switch One Desktop to the Left = Meta+Ctrl+Left`) and **COSMIC** (`(modifiers: [Super, Ctrl], key: "Left"): PreviousWorkspace`, in cosmic-comp's own `Shortcuts/v1/defaults`), so only GNOME needed a binding added (`users/mj/gnome.nix`, appended to the stock list rather than replacing it). Emitting GNOME's `Ctrl+Alt+Left/Right` instead would have meant editing Plasma *and* COSMIC -- do not "simplify" it back without re-checking those two defaults. **Niri is deliberately excluded**: it binds `MouseBack`/`MouseForward` natively, and since xremap `EVIOCGRAB`s the device and re-emits, a unit on `graphical-session.target` would consume the buttons before niri saw them and silently kill those binds. The unit is therefore `wantedBy` exactly `gnome-session-initialized.target`, `cosmic-session.target` and `plasma-core.target` -- **never `graphical-session.target`**. **LeftWM is the other exception**: it is startx-based with no systemd graphical session at all, so no unit can fire there; its theme `up` hook starts the same command (exposed as the read-only `steelbore.desktops.mouseWorkspaceNav.command` option so the two cannot drift) and `down` kills it by pidfile, without which a finished leftwm session leaves xremap holding a grab on the mouse. Three further non-obvious points: while the remapper runs, **all** keyboard and mouse input is proxied through it (the kernel releases grabs on process death, `Restart=on-failure` covers a crash); `--watch=device` is required or a Bluetooth mouse that reconnects after suspend is never picked up; and plain `pkgs.xremap` is the *wlroots* variant, which is correct for all four desktops because the variant selects only the lazily-constructed window-detection client, which a keymap without `application:` conditions never consults. The `uinput` group in `users/mj/default.nix` is what lets it create its virtual device -- `input` covers only *reading* the real ones -- and a group change needs a re-login, not just a rebuild. Finally, **xremap must never be allowed to grab a pointing stick**: libinput enables middle-button scrolling by default *only* for devices carrying `INPUT_PROP_POINTING_STICK`, and that default is the whole mechanism behind hold-middle-button-and-push-the-nub scrolling on a ThinkPad. xremap `EVIOCGRAB`s each device it listens to and replays everything through one virtual device whose `PROP=0`, so a grabbed TrackPoint arrives at the compositor as a plain mouse and loses the default silently -- the pointer and all three buttons keep working, which makes it read as a compositor bug rather than as this unit. It presents as "TrackPoint scrolling works in niri but not in COSMIC/GNOME/Plasma", and that split is the tell: niri is the one session with no xremap. `steelbore.desktops.mouseWorkspaceNav.ignoredDevices` is the fix (`--ignore`, set to `[ "Elan TrackPoint" ]` in `hosts/thinkpad/default.nix` because the *name* is per-machine), and it costs nothing because a TrackPoint reports only BTN_LEFT/BTN_RIGHT/BTN_MIDDLE and so could never have driven this module's BTN_SIDE/BTN_EXTRA remap. Use `--ignore` and not `--device` for this: an allowlist re-breaks the moment a different mouse is plugged in, whereas ignoring an absent name is harmless. Diagnose by reading the unit's own startup log, which prints the devices it selected -- do not infer the grab from `/proc/bus/input/devices`, which shows the real device present and healthy either way. **The built-in keyboard belongs on the same list** (`"AT Translated Set 2 keyboard"`). The keymap touches mouse buttons only, yet xremap selects every keyboard by default, and its virtual output device advertises keys and relative axes but no `EV_LED`. With CONFIG_LEDS_TRIGGERS the console drives the lock LEDs only through the `kbd-capslock`/`kbd-numlock` triggers, which `input-leds` turns into `input_inject_event()` on the physical keyboard -- and the input core discards any injected event that does not come from the handle holding the grab. The compositor's own LED writes through evdev are dropped the same way. So while the unit runs, Caps Lock and Num Lock still toggle but their LEDs never change, in the session and on any TTY switched to from it; it was reported as "the Caps Lock indicator does not work in TTY". Niri, again, is unaffected because no xremap runs there. Checked against xremap 0.15.7's `output_device()` in `src/device.rs`.

### 30. A failed `home-manager-mj.service` silently strands EVERY HM change, and one stale `.backup` file is enough to cause it

Home Manager activation is all-or-nothing and runs early-exiting checks (`checkLinkTargets`) before any `home.activation` entry. `home-manager.backupFileExtension = "backup"` (flake.nix) means a real file in the way of an HM-managed path is moved to `<name>.backup` -- but if `<name>.backup` **already exists** activation aborts with `Existing file '...backup' would be clobbered by backing up '...'`, and `nixos-rebuild switch` still reports success because the NixOS half applied fine. Found 2026-08-28: `~/.config/mimeapps.list.backup` had sat there since June, so every HM generation since had been evaluated, built, and never activated -- new modules appeared in `nix eval` output while nothing reached `$HOME`. **When an HM-managed file does not appear, check `systemctl status home-manager-mj.service` FIRST**; a green `nixos-rebuild` proves nothing about it. Recovery is to move the stale backup aside (rename, do not delete -- it is the only copy of whatever it shadowed) and re-run activation. To run it by hand outside the unit, `HOME_MANAGER_BACKUP_EXT=backup <generation>/activate` -- without that variable the script takes the no-backup path and refuses on the *original* file instead, which looks like a different bug.

Recovery is not prevention, and mimeapps.list recurred on 2026-08-31 for the reason the 2026-08-28 fix missed: **desktop apps rewrite `~/.config/mimeapps.list` at runtime through GIO** to self-register their own URL schemes (`x-scheme-handler/claude`, `…/codex`, `…/antigravity`), replacing HM's symlink with a real file. That arms a **two-rebuild fuse** -- rebuild N displaces the file to `.backup`, rebuild N+1 aborts on the clobber -- so the failure always appears a rebuild later than the cause, and the culprit looks like whatever changed most recently. The durable fix is `xdg.configFile."mimeapps.list".force = true` in `users/mj/default-apps.nix`, which overwrites without ever creating a backup. `force` alone would silently drop those three deep-link registrations on every rebuild, so they are declared beside it as `selfRegisteredSchemes` -- **not** as handler roles: a role owns a MIME list several apps could fill, whereas an app-private scheme has exactly one possible handler by construction. **Any HM-managed dotfile an application writes to at runtime needs `force = true`** -- the cosmic-term profiles, the VSCode Flatpak override and `.gtkrc-2.0` already carry it for this same reason.

### 31. Qt does not read glibc locales, so a locale chosen for `date` can silently deform every KDE app

Qt carries its own CLDR database and consults it for formats, while glibc reads the generated locale archive; the two disagree, and `LC_TIME` feeds both. `en_DK` is the trap: glibc's en_DK is the conventional "English with ISO 8601" locale (`d_fmt %Y-%m-%d`, `t_fmt %T`), but **CLDR's en_DK is Danish-conventioned with a short time format of `HH.mm`**, so setting it system-wide rendered the Plasma panel clock as `23.15` with a DOT. `DigitalClock.qml`'s `timeFormatCorrection()` lifts its delimiter straight out of `Qt.locale().timeFormat(Locale.ShortFormat)` and the applet exposes **no key to override it**, so the separator is not configurable -- only the locale changes it. The clock is therefore pinned by applet keys alone (`users/mj/plasma.nix`: `use24hFormat=2`, `dateFormat=isoDate`, the latter going through `Qt.formatDate(d, Qt.ISODate)` and genuinely locale-independent), and `modules/core/locale.nix` stays on `en_US`. Any future locale change must keep a **colon** time separator under CLDR or the clock re-breaks. Separately, do not trust `i18n.supportedLocales` as evidence a locale exists: it evaluated to include `en_DK.UTF-8/UTF-8` while the built `glibc-locales` contained only `en_US`, so `LC_ALL=en_DK.UTF-8 date +%x` fell back to C. **Verify with `LC_ALL=<locale> date '+%x %X'`, never by reading the option.**

### 32. `pkgs.gcr_4` ships no `gcr-prompter`, and a Secret Service `Prompt` dies with its D-Bus connection

two separate traps on the same code path. (a) The keyring unlock dialog is drawn by `gcr-prompter`, D-Bus-activated as `org.gnome.keyring.SystemPrompter`. It exists in **gcr 3 only**; `gcr-4.4.0.1` has no prompter at all. gnome-keyring 50 still links gcr 3, so today it reaches the bus transitively -- `modules/core/keyring.nix` pins `services.dbus.packages = [ gcr3 ]` and asserts `versionOlder gcr3.version "4"` so an upstream migration fails at eval instead of silently removing every keyring dialog. **`gcr3` is a let-bound `pkgs.gcr_3 or pkgs.gcr`, and the order is load-bearing** (constraint #5): stable 26.05 has `gcr` 3.41.2 and NO `gcr_3`, while nixos-unstable has `gcr_3` 3.41.2 and has *removed* `gcr` -- and removed it as a **throwing** attribute ("error: 'gcr' attribute has been removed from nixpkgs. Use a 'gcr_*' attribute with an explicit ABI version instead."), not a missing one, so `or` does not catch it. Naming `gcr_3` first means Nix never evaluates the fallback on unstable, while on stable `gcr_3` is genuinely absent and the fallback resolves. Reversing the two throws on unstable and takes the whole configuration's evaluation with it. Verify a change here by confirming the resolved path still carries `libexec/gcr-prompter` and `share/dbus-1/services/org.gnome.keyring.SystemPrompter.service`, which is the actual requirement the version assertion only approximates. (b) gnome-keyring destroys a `Prompt` object as soon as the D-Bus connection that created it drops, and `busctl`/`gdbus`/`dbus-send` open a fresh connection per invocation -- so a two-call `Unlock()` then `Prompt.Prompt()` sequence **cannot work**, and fails as `Gcr: couldn't find the callback for prompting operation ...` in the journal. Driving the unlock needs a real client holding one connection across `Unlock` -> `Prompt` -> `Completed`; that is why `steelbore-keyring-unlock-helper` is a `writePython3` GIO client rather than shell. Related: `gnome-keyring-daemon --unlock` does NOT hand a password to a running daemon (`discover_other_daemon()` runs only for `--start`/`--replace`) -- it starts a rival daemon; and `--unlock --replace` kills the PAM-seeded daemon and takes over the bus name.

### 33. `programs.adb.enable` is GONE, and every Android-on-NixOS guide still tells you to use it

on this channel the option does not merely warn, it **fails evaluation**: `error: The option 'programs.adb' can no longer be used since it's been removed. This option is no longer needed as systemd 258 handles uaccess rules automatically. Please add 'pkgs.android-tools' to your system packages to get the adb command.` systemd here is **260.1**, so uaccess is automatic — the user logged in at the seat reaches an attached handset with **no group and no re-login**. The `adbusers` group is gone from nixpkgs too (nothing under `nixos/modules/` references it), so adding a user to it creates a group nothing reads while implying a permission fix that is not happening. `modules/hardware/android.nix` therefore installs `pkgs.android-tools` and nothing else. Related trap in the same area: `nixpkgs.config.android_sdk.accept_license` set in a NixOS module covers the **system** pkgs instance ONLY — a flake output such as `devShells.<system>.android` instantiates its own nixpkgs and inherits nothing from a module, so it must set the flag again for itself. Both are required; neither covers the other. And `androidenv.composeAndroidPackages` resolves versions against a pinned `repo.json`: on 26.05 platform API levels **27-36** exist and **37 does not**, despite `latest.platforms = 37.0` in that file (a package revision, not an API level).

### 34. `/run/wrappers/bin` is FIRST in PATH, so no profile can shadow a setuid wrapper -- shell-level binding is the only way to intercept `su`

the session PATH measured on this host begins `/run/wrappers/bin`, then the Flatpak exports, then `~/.nix-profile/bin`, `/etc/profiles/per-user/mj/bin` and only then `/run/current-system/sw/bin`. A wrapper named `su` placed in `home.packages` or `environment.systemPackages` therefore NEVER wins; `/run/wrappers/bin/su` does. `su` here is **sudo-rs's** su, and only the wrappers copy carries setuid -- exec'ing the store path (`…-sudo-rs-*/bin/su`) as a normal user simply fails, so any interceptor must exec `/run/wrappers/bin/su` explicitly. `users/mj/shell.nix` therefore binds `su` per shell (`suGuard`), which is also the more correct scope: it reaches interactive use only and cannot affect a script, a systemd unit, or PAM. Three per-shell facts make that binding work, each measured rather than assumed: **Brush reads `~/.bashrc`** for interactive shells (and `~/.profile` when login), so the bash binding covers Brush too -- three bindings, four shells; **Ion's `fn` is fixed-arity** and rejects a variadic wrapper outright (`ion: function error: invalid number of arguments supplied`), so Ion must use an `alias`, which does forward arguments unchanged; and Nushell needs **`def --wrapped`** plus `^` on the call, or it parses the flags itself and then recurses into its own definition. The guard execs straight through when stdin is not a TTY or `STEELBORE_SU_OK=1` is set -- it is a reminder, not a safety gate, and a non-interactive `su` must behave exactly as before rather than block on a `read` nobody can answer. That is deliberately the OPPOSITE choice from `scripts/rebuild-classic.sh`, which refuses non-interactively because there an unattended full rebuild is the dangerous outcome.

### 35. Patching cosmic-comp costs a 22-minute source build, and `doCheck = false` is required rather than optional

**Retired 2026-11-16.** The patch is gone: COSMIC's three-finger workspace swipe now comes from Escape Pod, which reads the touchpad and sends the workspace keys (constraint #57), so cosmic-comp builds from the binary cache again. Kept for the record, and for anyone who brings the patch back:


`modules/core/nix.nix` patches cosmic-comp so a 3-finger swipe switches workspaces (its 3-finger arm is an unused upstream `// TODO`). That loses the binary cache for a large Rust package, which is the known price. The non-obvious part is the failure mode: **`buildPhase` is not what exhausts the machine -- `checkPhase` is.** Measured twice on 2026-09-09: the release build finishes in ~21m30s, then `cargoCheckHook` starts recompiling the whole crate at `-j 8` to run upstream's test suite and the box runs out of memory. The first attempt let the kernel OOM-kill both running browsers; the second, with browsers closed and 28 GiB free, still had to be stopped. With `doCheck = false` the same build completes in **22 minutes, exit 0**. Do not "fix" this by capping `NIX_BUILD_CORES` -- that slows the phase that works and leaves the phase that does not. Same remedy as `nil` (constraint #13). Two further notes: `--replace-fail` (not `--replace`) is deliberate, so a cosmic-comp bump that moves those source lines fails the build loudly instead of silently reverting to 4-finger-only; and cosmic-comp is the **compositor**, so a rebuild alone changes nothing in a running session -- log out and back in.

### 36. `adguardvpn-cli disconnect` hangs forever under sudo-rs, and the obvious fix strands a root process

`connect` in TUN mode re-launches itself through `sudo -b` and writes the pid of the **sudo shim**, not the tunnel, into `~/.local/share/adguardvpn-cli/vpn.pid`. `disconnect` sends that pid a SIGTERM and then polls `kill(pid, 0)` every 21 ms until it disappears. Measured 2026-09-09: it never does, because **sudo-rs blocks SIGTERM in that shim** -- `SigBlk: 0000000000004003` (bit 15) with `ShdPnd: 0000000000004000`, the signal pending and undeliverable. Every attempt piles another one on. `disconnect` prints nothing while it spins, so it reads as a network hang rather than a signal-delivery bug, and Ctrl+C leaves the whole tree running. AdGuard's teardown assumes C sudo, which relays SIGTERM to the command; standard sudo is disabled here (Security table), so that assumption never holds. **The intuitive fix is a trap**: SIGKILL on the shim is what an unprivileged user is *allowed* to do (the shim's REAL uid is still the invoking user's -- `Uid: 1000 0 0 0` -- which is why the kill succeeds where one against the tunnel gets EPERM), and it does make `disconnect` return "VPN stopped" and delete `vpn.pid`. It also leaves the tunnel reparented to init with `tun0` still up and the client now reporting "disconnected" -- a worse state than the hang, because nothing points at it any more. `--wait-for-parent` does **not** save you; it was observed not to fire. **Signal the tunnel, never the shim**: `sudo steelbore-vpn tunnel stop --yes` does exactly that, and `steelbore-vpn tunnel list` shows the blocked/pending pair that explains the hang. One more subtlety worth keeping: the tunnel's *leader* thread also blocks SIGTERM, so `/proc/<pid>/status` alone says "blocked" and sends you to SIGKILL -- but a sibling thread sits in `sigwait` with it unblocked, so a plain SIGTERM is both sufficient and the only way to get the client's own route teardown. Judge deliverability across `/proc/<pid>/task/*/status`, never from the leader. Two more instances of the same sudo shell-out: `config create-route-script` hangs identically (it shells out to chown the file it just wrote), which is why `modules/services/adguardvpn.nix` installs that script itself.

### 37. TUN routing mode `none` means the VPN carries nothing, and it looks exactly like a working connection

`adguardvpn-cli status` reported "Connected to BOSTON in TUN mode, running on tun0" while `config show` said `Tunnel routing mode: none`. That mode installs no routes and changes no DNS *by design*, so the measured state was: default route still via `wlp0s20f3`, no `ip rule` entries, no non-main routing tables, `/etc/resolv.conf` still systemd-resolved's stub -- a tunnel device with unprotected traffic. It was presumably set to `none` to stop AUTO mode displacing the DoT+DNSSEC resolver (constraint #19), which it does achieve, at the cost of the entire point. **`script` is the mode that satisfies both halves**: the client runs a root-owned script we supply and DNS is left alone. The script's contract, all of it enforced by the client and none of it documented in `--help`: it lives at `$AGVPN_CLI_DATA_PATH/setup_routes.sh`, must be **owned by root with mode 0700** (the client executes it as root, so a user-writable copy is a privilege-escalation primitive), and receives the tunnel interface name as **`$1`** -- there is no "down" invocation, because routes die with the device. Note the split-default `0.0.0.0/1` + `128.0.0.0/1` pair is deliberate and must not be "simplified" to a `default` route: two /1s cover the v4 space while staying less specific than the LAN prefix, so local addresses keep working, and the original default route survives for the client's own endpoint socket.

### 38. `xorg-server` does not contain the `dummy` and `void` drivers, and a headless X server is exactly what needs them

chrome-remote-desktop generates an `xorg.conf` asking for `Driver "dummy"` (video) and `Driver "void"` (input), because it drives no real GPU and no real keyboard. On Debian those arrive as separate packages -- CRD even version-checks `xserver-xorg-video-dummy` through `dpkg-query`, which simply logs and moves on here. In nixpkgs they are `xorg.xf86videodummy` and `xorg.xf86inputvoid`, and pointing the generated `ModulePath` at `${xorg-server}/lib/xorg/modules` alone gives `(EE) Failed to load module "dummy" (module does not exist, 0)` -> `(EE) no screens found` -> `Fatal server error`, and the unit restart-loops forever. **The failure is invisible from `nixos-rebuild`**: a unit that fails to *start* makes `switch-to-configuration` exit **4**, which means "activated, but some unit failed" -- the generation is live and correct, so this looked like a broken rebuild for six days while being nothing of the kind. Read `switch-to-configuration`'s 4 as "check `systemctl --failed`", never as "the rebuild did not apply". The fix is a `buildEnv` unioning the three module trees (`pathsToLink = [ "/lib/xorg/modules" ]`), since a single `ModulePath` cannot name three store paths; `pkgs/chrome-remote-desktop/package.nix` substitutes that union in. Verify by *running* it rather than by listing files -- generate the config with CRD's own `gen_xorg_config()`, start `Xorg -config … :NN`, and connect `xdpyinfo`; the detailed log lands at `~/.local/share/xorg/Xorg.<NN>.log`, not on stderr, which is where the module-load lines actually are.

### 39. Only the fingerprint reader fails to survive S3, and the reason is one sysfs bit -- `power/persist`

fprintd 1.90.9 (the TOD fork, pinned there because TOD support was dropped upstream after it) enumerates devices ONCE at daemon startup and has no hotplug path, so a reader that is torn down and re-created across a suspend leaves every running fprintd holding a dead handle. At the COSMIC lock screen that reads as the fingerprint prompt appearing and being withdrawn about a second later, falling back to the password field. **The reader does not merely "re-enumerate like every USB device does" -- it is the only device on this machine that does.** Measured 2026-09-18 across one resume: `1-6`, `1-8` and `1-10` each log `reset full-speed USB device number N using xhci_hcd` and keep their number, while `1-9` logs `USB disconnect, device number 14` followed by `new full-speed USB device number 15`. One attribute separates them -- `power/persist` is `1` on all four others and `0` on `1-9`. Nothing in this tree or in nixpkgs' udev rules sets that; the kernel does, and `1-9` is the only one of the five with no in-kernel driver bound to its interface (`bDeviceClass ff`, driven entirely from userspace through libusb/usbfs). The fix is therefore a second `06cb:00bd` udev rule in `modules/hardware/fingerprint.nix` setting `ATTR{power/persist}="1"`, which lets the kernel re-probe the returning device in place and verify it against the stored descriptors and the serial number this one does publish (`30e700b28e25`); if that check ever fails the kernel falls back to exactly the old logical disconnect, so the rule cannot leave things worse. **Confirmed empirically 2026-09-18**: with `power/persist = 1`, two back-to-back `rtcwake -m mem -s 20` cycles both logged `usb 1-9: reset full-speed USB device number 15 using xhci_hcd` with the device number unchanged and no `USB disconnect` line, i.e. the reader resumes exactly like the other three. **This is a SECOND, independent cause from the USB-autosuspend one** the neighbouring `power/control` rule addresses; that rule works (`power/control` reads `on`) and is unrelated, because S3 re-enumerates regardless of runtime power policy. Do not re-diagnose the autosuspend rule when this recurs.

**The 2026-09-12 fix -- stopping fprintd in `powerManagement.powerDownCommands` + `resumeCommands` -- was wrong and has been removed; do not reintroduce it.** It never worked, and by 2026-09-18 the resume hook was itself the cause. The journal separates the two eras cleanly because the error text changes with them: 7x `ReleaseDevice failed: ... has been removed from the system` (stale device) up to 2026-09-14, then 5x `ReleaseDevice failed: Object does not exist at path .../Fprint/Device/0` (no daemon at all) from 2026-09-16. Both hooks lose a race against the lock screen, in opposite directions. On the way down, cosmic-greeter arms pam_fprintd as it locks, D-Bus-activating fprintd; **systemd cancels a queued stop the moment a start arrives**, so the hook only reports `Job for fprintd.service canceled` and the daemon enters the freeze anyway -- or, when the greeter is already mid-identify, kills a live attempt (`fprintd name owner changed during operation!`). On the way up, **the greeter does not re-arm: its PAM conversation spans the sleep**, so it gets exactly one attempt. On 2026-09-18 the start job issued at 22:43:04 completed at 06:20:45 and the resume hook stopped it in that same second -- `systemctl status fprintd` shows `Started` immediately followed by `Stopping` -- so the single in-flight attempt lost its daemon. The lesson generalises: **a sleep hook cannot win a race against a lock screen that re-activates the service it stops**, so fix the device, not the daemon. The "but it worked once" report is still the tell for the underlying staleness -- fprintd idle-exits ~30 s after its last client, so an attempt made more than half a minute after resuming gets a fresh daemon and succeeds.

**Update 2026-12-21.** The lock-screen retry (#375) is now two retries, and `modules/hardware/fingerprint.nix` passes `debug` to every pam_fprintd on `cosmic-greeter`. A wake after 22:28 -> 00:21 sleep showed no fingerprint prompt and NO pam_fprintd/fprintd journal line at all (fprintd idle-exited 10 s later), unlike the 18:53 wakes that logged `device was disconnected`. Cause not yet proven; read the `debug` lines from the next failed wake before changing the stack again, and drop `debug` once a resume unlock is confirmed.

### 40. `strip` silently corrupts a large `autoPatchelfHook`'d binary, and the blast radius is 16 bytes

`pkgs/github-copilot-app` ships a 369 MB PIE with 155 677 dynamic relocations. autoPatchelfHook must relocate `.dynstr`, `.rela.dyn` and `.dynamic` into fresh LOAD segments at the end of the file to fit the store RUNPATH, and **it cannot do that correctly on a stripped copy of this binary** -- the result has exactly the first 16 bytes of the moved `.rela.dyn` clobbered, i.e. `r_offset` and `r_info` of entry 0, leaving that entry's addend and all 155 676 following entries intact. **The order is strip-then-patchelf, not the reverse**, which is easy to get backwards: nixpkgs strips in the per-output `fixupOutput` pass, while autoPatchelfHook registers itself in `postFixupHooks`, which runs after it -- so patchelf is the writer and the stripped input is what defeats it. glibc walks the first `DT_RELACOUNT` entries down a fast path asserting every one is `R_X86_64_RELATIVE`, so a single bad entry at index 0 aborts before `main`: `Inconsistency detected by ld.so: ../sysdeps/x86_64/dl-machine.h: 498: elf_machine_rela_relative: Assertion ... failed!`. Launched from the app menu it just does nothing. **Nothing fails at build time and every static check looks clean** -- `readelf -d` is well-formed, RELA lands exactly inside the last LOAD segment, and the damage is 16 bytes in a 369 MB file. `dontStrip = true;` is the fix, at a measured cost of ~634 MB (369 MB stripped -> 1003 MB; upstream ships it unstripped). **Do not try to win that back by stripping earlier in `preFixup`** -- measured 2026-09-12, it reproduces the failure exactly, entry 0 coming out as the same `(0x24, 0x4, 0xe09d9e0)` and aborting in ld.so identically. That negative result is what established the direction above; there is no ordering that yields both a small binary and a working one. Confirm the diagnosis rather than guessing at it: read the RELA table at `DT_RELA` and find the first entry whose type is not 8, then reconstruct entry 0 from its neighbours (the entries step `r_offset += 8`, `r_addend += 0x10`, so the correct values are unambiguous) and patch those 16 bytes in a copy -- if the app then starts, it is this. Note that `strip -S` run on an already-patchelf'd copy ALSO corrupts entry 0, with plainly ASCII symbol-table bytes -- so both orderings are destructive and that observation does **not** by itself identify which one the build performed; the hook registration above is what settles that. **Suspect this for any vendored binary big enough that patchelf has to move sections** -- it is not specific to Copilot, and the failure gives no build-time signal at all.

### 41. An agent's skills directory is never a directory symlink into `~/.agents/skills`

`~/.agents/skills` is the cross-vendor hub, and most harnesses read it natively: Codex, Gemini CLI, Goose, Kimi, OpenCode, Kilo, Mimo, Cursor, Grok, Copilot, Orca. Until 2026-09-25 Bravais made every agent's own skills directory a directory symlink to that hub (`agentPaths`), and two things went wrong. (a) Anything an agent writes under its own skills directory landed in the shared hub: Claude Code's claude.ai sync writes `~/.claude/skills/synced/<bucket>/` (53 copies, rewritten every ten minutes) and Codex writes `~/.codex/skills/.system/`, so the recursive scanners (OpenCode, Kilo, Mimo, Cursor, Goose) ingested both trees, and every agent that reads `~/.claude/skills` **and** `~/.agents/skills` listed each skill twice. (b) Construct's pointer entry still carried a guard from the directory-symlink era -- `[ -d ~/.agents/skills ] && [ ! -L ~/.agents/skills ]` then `mv … skills.pre-pointer.<ts>` -- and under `perSkillLinks` the hub *is* a real directory, so every activation moved the whole hub aside: 42 backups (124 MB; 140 MB with the live hub) between 2026-08-25 and 2026-09-24, Orca's, claude.ai's and Codex's entries evicted at each rebuild until their owners reinstalled them, and `ascii-art` (in the Vercel `skills` lock) lost on 2026-09-08, leaving dangling links in eight agent directories. Neither showed up in a rebuild; the hub looked complete minutes later because its owners kept re-filling it.

Fixed in Construct at 9a7c7bb: the guard is emitted only without `perSkillLinks`, and each `agentPaths` entry carries a `mode`. Bravais uses `per-skill` -- a real directory holding one link per Construct skill, rendered by the same script as the hub, so foreign entries are never clobbered and only Construct's own links are pruned -- for the readers that see only their own directory (Kiro, Qwen, Antigravity via `~/.gemini/config/skills`), and `none` for everyone else. That is the Vercel `skills` CLI's shape (canonical `~/.agents/skills`, per-skill links only for agents it does not class as "universal"), which is why Orca's installs coexist. The one-time `steelboreSkillDirMigration` activation in `users/mj/home.nix` moved `synced/` and `.system/` into their owners' real directories. Do not re-add a `dir-symlink` entry, and do not `ln -s` an agent directory at the hub by hand; the compat scans that would otherwise double-list the hub are switched off in `home.sessionVariables` (`users/mj/shell.nix`).

Claude Code was `per-skill` until 2026-12-22. It also loads the skills claude.ai syncs into `~/.claude/skills/synced`, so every Construct skill enabled in the account was listed twice; the synced copy is the one kept, and `.claude/skills` is now `none`. Two consequences. `none` never prunes, so links from an earlier generation stay until they are deleted by hand (only the ones pointing into `~/.local/state/construct/current`; everything else there has another owner). And `skills-sync` no longer reaches Claude Code: a skill change arrives only once it is uploaded to claude.ai, and `skills-status` lists the synced copies whose `SKILL.md` differs from the one in the current tree (`~/.local/state/construct/current`, which `skills-sync` can move ahead of the lock). It compares nothing else, so a change only to a skill's `references/` or `assets/` still needs uploading but does not show up there.

### 42. `/boot` is a 196 MiB ESP, and without `configurationLimit` it fills on the fourth kernel

systemd-boot copies every kept generation's kernel and initrd onto the ESP (`/dev/nvme0n1p1`, 196 MiB). A XanMod pair measures ~54 MiB (bzImage 14 MiB, initrd 41 MiB), and generations sharing a kernel share the files, so what counts is the number of *distinct* kernels. With no limit the installer kept all of 213-219, which after preflight's one-week GC still spanned 7.2.5, 7.2.6 and 7.2.7 (170.6 MB); on 2026-09-27 copying 7.2.8's bzImage died with `OSError: [Errno 28] No space left on device` and `Failed to install bootloader`. **Freeing `/nix` does nothing here** -- preflight's disk report watches `/nix`, which had 116 GiB free. The system profile link is still bumped, so the new generation exists but is not the boot default. `boot.loader.systemd-boot.configurationLimit = 3` (`modules/core/boot.nix`) is the fix, and it needs no manual cleanup: `remove_old_entries` runs before `write_entry`, deleting every `/boot/EFI/nixos` file the kept generations do not reference -- including a half-written `.tmp` from the failed copy. Do not raise the limit past 3 without measuring `df /boot` against the kernel+initrd size first. The initrd size above predates the Plymouth splash; the current budget is #43.

### 43. The Plymouth splash lives in every initrd, so the initrd has a hard ~49 MiB ceiling

`boot.plymouth` copies the theme (`pkgs/steelbore-plymouth`) and Plymouth's whole rendering stack (glib, cairo, pango, harfbuzz, fonts) into the initrd, and the ESP keeps three of them (#42). The rule is `3 x (bzImage + initrd) <= ~190 MiB` of the 196 MiB partition, which with a 13.4 MiB XanMod bzImage puts the initrd ceiling at about 49 MiB. Measured on 2026-09-28 (kernel 7.2.8): 40.7 MiB without the splash; 58 MiB with the splash, `i915` in the initrd and the default zstd level (3 x 72 MiB -- does not fit); 46.4 MiB as shipped (3 x 59.8 MiB = 179 MiB). The 2026-10-02 replacement clip (frames 3.8 MiB) raised it to 47.5 MiB (3 x 60.9 MiB = 183 MiB) -- about 1.5 MiB of headroom left. The 2026-10-05 clip is busier: at 640 px its frames came to 7.8 MiB and the initrd to 51.6 MiB (3 x 65 MiB = 195 MiB -- does not fit), so the frame width dropped to 480 px (frames 4.8 MiB, initrd 48.5 MiB, 3 x 61.9 MiB = 186 MiB) -- about 0.5 MiB of headroom left. What got it there, and must stay:

- **No `i915` in a Plymouth initrd.** Early KMS pulls in the drm modules plus ~4 MiB of i915 firmware for every Intel GPU generation, already compressed, so ~6 MiB of initrd. The splash does not need it: the XanMod kernel builds `simpledrm` in and brings it up in the first kernel second; `i915` takes the display over in stage 2 (a brief flicker at most).
- **Fairing is the exception, on the ThinkPad.** Fairing's initrd has no Plymouth rendering stack (the no-splash figure above plus one static binary and its theme), so on 2026-12-07 the ThinkPad got `steelbore.fairing.kmsModules = [ "i915" ]` in `hosts/thinkpad/default.nix`. Without it i915 loaded at 5.9 s in stage 2, unbound simpledrm and blanked the screen for ~0.3 s while the splash re-acquired the output; with it the first frame comes ~0.25 s later and goes straight to i915. Measured on 2026-12-07 (kernel 7.3.7): initrd 46.5 MiB with a 13.9 MiB bzImage (3 x 60.3 MiB = 181 MiB) -- about 3 MiB of headroom per initrd. Re-measure the built `initrd` after adding anything to `kmsModules`. Switching back to Plymouth drops the line, since the option only acts while Fairing is enabled.
- **`boot.initrd.compressorArgs = [ "-19" "-T0" ]`** (`modules/core/boot.nix`), ~4 MiB under the default level. Never `--long`: the kernel's zstd decompressor has a bounded window, and an initrd it cannot read builds cleanly and fails only at boot.
- **A small splash.** Through 2026-10-05 the splash was a clip cut into frames (12 fps, 480 px, pngquant-ed: 4.8 MiB). On 2026-10-07 it became one still image, at most 1920 px wide (never upscaled) and palette-quantized: 0.6 MiB (0.53 MiB since 2026-10-08, when `pkgs/steelbore-quantize` replaced pngquant and dropped the PNG row filter), initrd 44.3 MiB (3 x 57.7 MiB = 173 MiB) -- about 4 MiB of headroom per initrd. PNGs do not compress further, so the theme counts at face value. Check a change with `nix path-info -Sh .#steelbore-plymouth` and then the built `initrd` size.
- **Only the moving band is a frame sequence.** On 2026-10-13 the splash became an animation again, at the clip's full 1280x720 and without the old 480 px downscale, because only the progress bar and dots under the logo move: one full frame is the backdrop and 120 crops of a 400x136 band (12 fps, 10 s) are composited over it, plus the shutdown still the same theme shows at poweroff and reboot. Theme 2.1 MiB, initrd 45.9 MiB (3 x 59.3 MiB = 178 MiB) -- about 3 MiB of headroom per initrd. A clip that moves everywhere cannot use this trick and falls back to whole frames and the 2026-10-05 numbers above, which do not fit: find where a new clip moves (`tblend=all_mode=difference,tmix` over it) before choosing.
- **The shutdown screen is a second strip sequence.** On 2026-10-16 the shutdown still became `assets/boot/shutdown.mp4`, cut the same way into one backdrop and 102 crops of the same 400x136 band (12 fps, cut at 8.5 s; per-frame `bbox` over `tblend` showed nothing outside the band before frame 213, where its fade-to-black outro begins). Theme 3.5 MiB, initrd 47.3 MiB (3 x 60.7 MiB = 182 MiB) -- about 1.7 MiB of headroom per initrd. The shutdown frames ride in every initrd though only stage 2 ever shows them; moving them to a sibling theme directory the script reaches with `../` would win that back, untested. On 2026-10-19 the clip was replaced by a red-bar cut of the same layout; per-frame `bbox` again showed nothing outside the band before its outro (frame 209), so the cut stayed at 8.5 s; theme 3.6 MiB (+60 KB), initrd not yet re-measured.

The largest single item is the 14.5 MiB uncompressed `kernel/x86/microcode/GenuineIntel.bin` prepended to every initrd (microcode for every Intel CPU); filtering it to this CPU with `iucode_tool` would free more than all of the above, but a wrong signature silently drops the microcode update, so it is not done here.

### 44. X sessions go to the greeter as X11, never as Wayland sessions

tuigreet stamps every session found under `--sessions` with `XDG_SESSION_TYPE=wayland` (`crates/tuigreet/src/ipc.rs`, `wrap_session_command`); only `--xsessions` entries get `x11`. With `share/xsessions` listed under `--sessions`, Plasma X11 started believing it was on Wayland: `kcminit_startup`, `kded6`, `plasmashell`, `kactivitymanagerd` and the polkit agent each logged `Failed to create wl_display (No such file or directory)` (2026-10-07 23:44), and Orca exited with "Orca needs a usable display server, but the selected X11 or Wayland endpoint is unavailable" -- Electron derives `--ozone-platform` from `XDG_SESSION_TYPE`, and Orca checks that platform's endpoint before starting. Reproduced from a live X session: the same Orca launch fails with `XDG_SESSION_TYPE=wayland` and passes with `x11`. LeftWM had escaped only because `leftwm-xinitrc` re-exports `XDG_SESSION_TYPE=x11` itself.

`modules/login/default.nix` therefore passes the X sessions directory to `--xsessions` together with `--no-xsession-wrapper`: every `Exec` there already runs `startx` (`start-leftwm`; `start-plasma-x11` too until Plasma 6.8 dropped X11), and tuigreet's default wrapper (`startx /usr/bin/env`) would start a second X server around it.

Since Gantry replaced tuigreet, the same rule holds in its terms: the X sessions stay under `share/xsessions`, which Gantry treats as X11, and `settings.general.xsession_wrapper = [ ]` keeps it from wrapping the `startx` already in each `Exec`.

### 45. gtklock cannot lock an X session — LeftWM locks with xsecurelock via xss-lock

gtklock 4.0 is built on `gtk-session-lock`, which speaks Wayland's `ext-session-lock-v1` and nothing else. Run under X it exits 1 straight away with `Your compositor doesn't support ext-session-lock` (reproduced 2026-10-08 on a throwaway Xvfb display). LeftWM bound Ctrl+Alt+L to `gtklock`, so that bind never locked anything, and nothing locked on idle either: the X server only blanked the panel at its 600 s defaults. The Caffeine bar button looked as if it worked (the flag file flipped the icon and dunst said "staying awake") while it SIGSTOPped a `swayidle` that never runs under X.

LeftWM therefore locks with **xsecurelock** (i3lock until 2026-12-08), triggered by **xss-lock** from `leftwm-session-inner`: on the X screensaver event, on logind's `Lock` signal (`loginctl lock-session`, Mod+L and Ctrl+Alt+L) and before sleep (`--transfer-sleep-lock`; xsecurelock releases `XSS_SLEEP_LOCK_FD` once the lock is up). `steelbore-x-idle` (`modules/desktops/shared.nix`) owns the timers — screensaver at 300 s, DPMS off at 360 s, matching Niri's swayidle — and clears both while the Caffeine flag exists; `steelbore-caffeine` calls it whenever xss-lock is running. `XSECURELOCK_BLANK_TIMEOUT=-1` leaves blanking to that DPMS timer. No Rust X11 locker exists in nixpkgs, and `xidlehook` (Rust) cannot lock before sleep.

**Gantry's screensaver inside the lock.** xsecurelock runs a saver program per monitor and lets it draw only into the window it hands over (`$XSCREENSAVER_WINDOW`); every other window stays behind the lock. The saver is `gantry saver run` in **Alacritty with `--embed`**. WezTerm, the default terminal everywhere else, has no option to draw into another window, so it cannot be the saver here. xsecurelock keeps the keyboard and pointer grabbed, so Gantry never sees a key, and it stops the saver on unlock. Stopping it hangs up Gantry's terminal, which made Gantry spin at full CPU until Gantry PR #14 (found on an Xvfb test display, 2026-12-08); keep the `gantry` input at or past that fix.

**PAM.** nixpkgs builds xsecurelock against the `login` service. `modules/login/default.nix` rebuilds it with `--with-pam-service-name=xsecurelock`, `modules/desktops/leftwm.nix` declares that service (with `enableGnomeKeyring`, as gtklock has), and `modules/hardware/fingerprint.nix` denies it fingerprint: xsecurelock opens its PAM conversation when the first key wakes the prompt, so a `sufficient` pam_fprintd ahead of pam_unix would hold the password prompt back until a scan timed out, on every unlock. Check the rebuilt helper with `strings …/libexec/xsecurelock/authproto_pam`: it must name `xsecurelock`, not `login`.

### 46. Every NixOS release either channel builds needs a Steelbore OS codename

Steelbore OS names its releases itself: Arabic-origin star names, one per NixOS release (maintainer decision D3 of `PLAN.md`), listed in `codenames` in `lib/identity.nix` (26.05 = Altair, 26.11 = Aldebaran, 27.05 = Betelgeuse). `modules/core/identity.nix` looks the running release up through `codenameFor` and writes the result into os-release (`VERSION`, `VERSION_CODENAME`, `PRETTY_NAME`), lsb-release (`LSB_VERSION`, `DISTRIB_CODENAME`, `DISTRIB_DESCRIPTION`), the `steelbore` shell banner and the initrd's os-release. A release with no entry is a hard evaluation error on purpose, rather than a silent fallback to NixOS's codename: `nix eval --impure --expr '(import ./lib/identity.nix).codenameFor "27.05"'` fails with `no Steelbore OS codename for NixOS release 27.05` (checked 2026-10-09).

The trap is the channel bump. `nixos-unstable` moves to the next release number around each NixOS branch-off, so a routine `nix flake update nixpkgs-unstable` (or `preflight`'s tracked-input bump) can turn `steelbore-thinkpad-unstable` from evaluating to failing with no change in this repository. Add the next release's star name to `codenames` before the bump lands. Pick from the Arabic-origin entries of Wikipedia's "List of proper names of stars"; skip names already taken by a Spacecraft project (Achernar is one).

Out of scope: `system.nixos.codeName` is `readOnly` upstream, so the bootspec label keeps NixOS's own codename. That is accepted, not a bug. `nixos-version` no longer does: since #47 it is `steelbore-version`'s alias and prints this file's codename.

### 47. `nixos-version` is `steelbore-version`'s alias; upstream's script stays disabled

`pkgs/steelbore-version` installs `bin/nixos-version` as a symlink to its own binary, which answers under that name with NixOS's output contract (`src/compat.rs`) and the Steelbore OS codename. NixOS installs a `nixos-version` of its own through `system.tools.nixos-version.enable`, which defaults to on. With both present, two packages provide `bin/nixos-version` in the system path, and the `buildEnv` that assembles it fails on the collision. `modules/core/identity.nix` therefore sets `system.tools.nixos-version.enable = false` beside installing the package; never re-enable it, and never drop the symlink without re-enabling it, or the command disappears.

The binary reads its facts from a version record that `modules/core/identity.nix` writes to `/run/current-system/sw/share/steelbore/version.json`. That path, not `/etc`, is deliberate: bubblewrap FHS environments (AppImages, the Claude Code shell) mount a tmpfs over `/etc` but bind `/run`, so a record in `/etc` was invisible inside them. The record carries `schema = 1`, which must match `record::SCHEMA` in the binary; change both together.

Compatibility was checked on 2026-10-11 by running both commands against the same system: the bare line differs only in the codename (Altair vs Yarara), and `--hash`, `--revision`, `--json` and the unknown `--configuration-revision` failure are byte-identical.

### 49. The pinned Codex `.deb` must stay rooted in the system closure

`pkgs/codex-desktop` fetches `…/codex-app-prod/linux/deb/latest/chatgpt_amd64.deb`: OpenAI publishes no versioned URL, so once they upload a new build the pinned file is gone for good. The store copy is then the only one left, and a fixed-output source is not in the system closure by default, so the GC `preflight` runs before every switch deletes it. The next rebuild after a nixpkgs bump changes the `codex-desktop` derivation, Nix refetches the source, gets the new upload, and the whole switch fails on a hash mismatch, on OpenAI's schedule rather than ours. This hit on 2026-10-20 right after a GC freed 7.1 GiB.

`modules/packages/ai.nix` therefore puts `codexDesktop.src` in `system.extraDependencies`, which keeps the `.deb` alive for as long as a generation references it (about 378 MB). Never drop that line. With it, an upstream release changes nothing until `nix run .#update-vendored -- codex-desktop` moves the pin. A fresh machine or a store that has already lost the file still has to bump, since the old artifact cannot be fetched from anywhere.

### 50. The console mouse must not open a VT when you switch to it

logind starts `autovt@ttyN.service` (the getty) on a VT you switch to only when `vt_is_busy()` says nothing has that VT open; `VT_GETSTATE`'s `v_state` counts any open descriptor, `O_NOCTTY` and write-only included. `steelbore-reticle` (PR #159) reopened `/dev/ttyN` as soon as the sysfs `active` attribute raised `POLLPRI`, which is the same switch logind is handling, so it won the race on every switch: the consoles came up blank, with no login prompt, under every desktop. `systemctl stop steelbore-reticle` made the prompts appear on 2026-10-20. gpm never hit this because it talks to `/dev/tty0` only.

`pkgs/steelbore-reticle/src/daemon.rs` therefore only closes the old VT on a switch and opens the new one on the first pointer event, by when the getty is already running. Never move the open back into `refresh_vt`, and never pre-open VTs to save the latency of the first event.

### 51. The shutdown ramfs stays off while a boot splash is on

At poweroff and reboot `plymouthd --mode=shutdown` plays the shutdown clip until systemd-shutdown's SIGTERM. Its handler then starts `plymouthd-fd-escrow` (`libexec/plymouth/`), which inherits the DRM fds, marks itself `@` so the killing spree skips it, and keeps the last frame up until `reboot()`. NixOS's `systemd.shutdownRamfs` (on by default) undid that: after its umount loop systemd-shutdown pivots into `/run/initramfs` and calls `make_console_stdio()`, which resets `/dev/console` with `KDSETMODE KD_TEXT` (`src/basic/terminal-util.c`, systemd 260.5). The kernel console takes the screen back, and since systemd-shutdown raises `kernel.printk` to show warnings, its errors from the ramfs pass land on it -- seen 2026-10-19 as `(sd-umount): Failed to unmount /run/shutdown/mounts/<hash>: Device or resource busy` and `shutdown[1]: Unable to finalize remaining file systems, ignoring.` The busy mount is benign: systemd-shutdown moves a busy mount aside under `/run/shutdown/mounts/`, and something still runs from it (the `@` escrow itself, from `/nix/store`, is the likely holder; inferred, not read from a journal). The root was already remounted read-only and synced, so no data is at risk.

`modules/theme/boot-splash.nix` therefore sets `systemd.shutdownRamfs.enable = false`. That is safe only while the root is plain ext4 with nothing to detach after it (no LUKS, LVM, MD or ZFS root); a machine that gains one needs the ramfs back, and the splash then ends in the console for those last seconds. Esc still opens Plymouth's details view while `plymouthd` runs; after SIGTERM only the escrow is left, so the final second or two cannot be toggled.

The rule holds for Fairing too (`steelbore.boot.splash.provider = "fairing"`, 2026-10-21). `fairing-shutdown.service` draws until systemd-shutdown's final kill; the same pivot would then hand the screen to the kernel console and show the same lines, so the setting moved out of the Plymouth branch and applies to either splash.

Second source of text on the splash, 2026-10-26: `systemd.show_status=auto` switches status output on once a job runs slow, so "Stopping ..." and "A stop job is running" lines printed over the shutdown splash. `modules/theme/boot-splash.nix` sets `systemd.show_status=false` (and `rd.systemd.show_status=false`); never set it back to `auto` while a splash is on. Gantry is a greeter and runs only until login, so it cannot draw the shutdown screen -- that is `fairing-shutdown.service` (or Plymouth). If text still shows, read `journalctl -b -1 -u fairing-shutdown` before changing anything else: Fairing failing to take DRM master at that point would look the same.

### 52. The console font is re-applied per VT, never set once at boot

NixOS 26.05 sets no console font (`console.font = null`), so until 2026-10-21 every text console ran on the kernel's built-in 8x16 VGA font. `modules/core/console-font.nix` sets Terminus 24 (`ter-v24n`, from `pkgs.terminus_font`) and, because setting it once does not hold, re-applies it as each getty starts. Seen on the ThinkPad on 2026-10-21 through Gantry's katakana font: `setfont: ERROR kdfontop.c:118 get_font_kdfontop: ioctl(KDFONTOP): Function not implemented`. ENOSYS from `KDFONTOP` means the VT's console driver has no font operations, i.e. it is still the dummy console. Under a quiet boot with a splash (Fairing draws on simpledrm), the kernel defers the framebuffer console's takeover (`FRAMEBUFFER_CONSOLE_DEFERRED_TAKEOVER`) until something is printed, and `systemd-vconsole-setup` runs once in stage 2, before that, so its `setfont` fails and the configured font silently never applies. Gantry's first frame is what triggers the takeover; Gantry PR #3 therefore loads its font after the first frame and retries for three seconds.

The module adds `-systemd-vconsole-setup /dev/%I` as an `ExecStartPre` of `getty@` (logind starts `autovt@ttyN`, an alias of it, when you switch to a VT). By then the greeter has been drawing and fbcon has taken over. It is the same program and the same `/etc/vconsole.conf` as the boot-time unit, so the font and keymap stay single-sourced; the leading `-` keeps a failure from ever stopping a login prompt. Never drop the `ExecStartPre` in favour of `console.font` alone, never add `console.earlySetup` or `i915` to the initrd to "fix" the timing (#43), and never force the fbcon bind (`/sys/class/vtconsole/vtcon1/bind`) before greetd starts: the bind repaints the screen and would blank the Fairing splash. Not run on the machine when written (the cloud thread could only evaluate the unit and the generated `vconsole.conf`); check by switching to tty2 (Ctrl+Alt+F2) after a reboot.

Second edge, seen 2026-10-25: when fbcon binds, udev starts `systemd-vconsole-setup.service` again and this time `setfont` succeeds, so Terminus 24 landed on the greeter VT two seconds after Gantry loaded its katakana font (journal: Gantry at 18:15:31, re-run at 18:15:33). That removed the katakana and shrank the grid from 240x67 to 160x45 under the running UI. `systemd-vconsole-setup` now has an `ExecCondition` that skips it while `greetd.service` is active or activating. Third edge, seen 2026-12-18: fbcon bound at 15:45:07.9 and greetd started at 15:45:08.7, so the re-run found greetd neither active nor activating, set Terminus 24 on tty1, and Gantry copied that font and drew on 160x45. The condition therefore also skips while greetd has a start job queued (`systemctl list-jobs greetd.service`). Never remove it while Gantry patches the console font.

### 53. `preflight` commits its bumps only after a successful switch, on a new branch cut from the default branch

Until 2026-10-24 the flake update and `--update-vendored` left `flake.lock` and the pinned files modified in `/spacecraft-software/bravais`, and nothing recorded them; the next sync had to carry, drop or refuse over them, and the deps commit AGENTS.md asks for was a chore to remember. `pkgs/preflight/src/deps_commit.rs` now commits them in the run that made them, and each part of its order is load-bearing. **After the switch**, because the switch is the gate: a pin that does not build stays uncommitted for the next run to fix, never recorded as good. **After the `/etc/nixos` mirror**, because the commit ends by switching the checkout back to a tree without the bumps, and the mirror must copy the tree that was built. **Only when HEAD is origin's default branch**, because a deps branch cut from a PR branch would carry the PR's commits into the deps PR (AGENTS.md keeps bumps in their own `chore(deps)` PR); on any other branch, or a detached HEAD, the bumps stay uncommitted with a warning. **Never on `main` itself and never pushed**: a new local `chore/deps-bump-<YYYY-MM-DD>` branch (suffixed `-2`, `-3`, … when the name exists locally or on origin) takes a plain `git commit -- <paths>`, so the user's `commit.gpgsign` / `gpg.format=ssh` setup signs it (the key was loaded by `gitway-add` at the start of the run), only the bumped paths go in (anything else staged stays staged), and other uncommitted changes ride to the branch and back untouched. A path that was already modified before the run is not a bump and is never committed. When the lock moves `construct`, `nix run .#sync-skills` runs first and `.github/skills/` joins the commit, or CI's Skills Drift check would fail the PR. The cost of switching back: until the deps branch is merged, the checkout's `flake.lock` is older than the running system, so a `--no-update` run in between builds the older lock. A failed commit (no signing key in the agent, a hook) switches back, deletes the empty branch and leaves the bumps in the tree, exactly as before. Under `--dry` and `--no-commit` nothing is committed. `rebuild-classic.nu` and `rebuild-classic.sh` do not carry this; both are deprecated.

The sync that precedes the commit never refuses over uncommitted edits either (`git_sync::Clash`, 2026-10-24). A pin bump left in the tree that also arrived on `main` aborted the run with `DIRTY_TREE`, and the cure was `git checkout` plus `--branch`. Edits to such files are stashed, the checkout moved, and the stash reapplied (an edit identical to the incoming file reapplies as a no-op; a refused move pops the stash back); a clashing reapply leaves the incoming version built and the edits in `git stash`, named in the report. A local branch with no upstream whose commits are all in the default branch returns to it; one with commits of its own is still refused (`NO_UPSTREAM`).

### 54. Stripping OpenCode Desktop's Bun CLI breaks its embedded application

OpenCode Desktop started with `Desktop IPC handler failed`, caused by
`Server process exited with code 1` and `Script not found "serve"`. Its installed
`resources/opencode-cli --version` reported Bun's version instead of OpenCode's
version from `pkgs/opencode-desktop/package.nix`. The default strip phase removes the trailer Bun needs to locate
its embedded application; autoPatchelf still succeeds. Keep `dontStrip = true` in
`pkgs/opencode-desktop/package.nix`. With stripping disabled, the repackaged CLI
reports the expected OpenCode version and `serve --help` succeeds. The package's
install check runs both commands after fixup with temporary XDG directories.

Desktop copies the CLI into its user-data directory at
`cli/<version>-<arch>/opencode-cli` and reuses any existing executable without
comparing it with the bundled binary. A rebuild of the same version therefore
does not repair an already cached stripped copy. With Desktop closed, back up
that executable and replace it with the rebuilt `resources/opencode-cli`, then
restart Desktop. Leave settings, sessions, credentials and databases in place.

### 55. Plasma's lone Super tap is native on X11 too; a second launcher key closes the menu

KWin 6.6 opens Kickoff on a lone Meta tap in the X11 session as well as on
Wayland. Measured on 2026-11-09 with KWin 6.6.6: taps of 55 to 800 ms each
produced exactly one `activate application launcher` signal from
kglobalaccel. Bravais once ran an Escape Pod X11 tap observer that sent F19,
also bound to the launcher, on a lone Super release. Every tap then fired the
launcher twice, once for Meta and once for F19, and the second toggle closed
the menu the first had opened. Only presses held past the observer's 500 ms
timeout opened it, so the menu seemed to need a longer press.

Keep `Meta` in the launcher binding and run no tap remapper (Escape Pod,
xcape or another) that sends a launcher key alongside it. If a future KWin
drops native modifier-only shortcuts on X11, the remapper must replace the
`Meta` binding, never sit beside it. F13 stays unusable as a spare key: the
default XKB evdev map resolves kernel KEY_F13 (X keycode 191) to
XF86Tools, the ThinkPad's settings key.

### 56. On X11, the X server can skip Escape Pod's virtual keyboard at login

On 2026-11-12 the mouse side buttons did nothing in a Plasma X11 session
although `escapepod-mouse-workspace-nav` was running and had grabbed the
mouse. `xinput list` showed Escape Pod's virtual pointer but not its virtual
keyboard, and `Xorg.0.log` said why: `event20 - not using input device
'/dev/input/event20'` and `Failed to create a device`, logged 14 ms after
`config/udev` offered the device. That is libinput finding no udev input
tags on the node; `udevadm info` afterwards showed `ID_INPUT_KEYBOARD=1`, so
X read the device before udev had finished with it. The daemon kept turning
button presses into Meta+Ctrl+arrow on a keyboard X never opened, so KWin
never saw them, and nothing failed anywhere else. Restarting the service
once the session was up made a new device that X added at once, and the
buttons worked. Wayland compositors read the device themselves and are
unaffected.

The unit's `ExecStartPost` waits up to 10 s for X to list
`Escape Pod virtual keyboard <MainPID>` and otherwise fails the start, so
`Restart=on-failure` makes the device again (five tries a minute). Keep the
check: no session starts the unit on X11 since Plasma X11 was retired
(Plasma 6.8 is Wayland-only), but the check costs nothing and the race
returns with any new X11 session. Look in
`Xorg.0.log`, not the unit's journal, when the buttons go dead on X11.
LeftWM starts the same command from its theme hook without systemd and has
no such retry.

### 57. Escape Pod's swipes go only to sessions whose desktop has none: a desktop sees every swipe

Escape Pod reads the touchpad read-only and never grabs it (it must not: the touchpad has to go on moving the pointer, and the virtual pointer could not carry its multi-touch motion anyway). So the compositor receives every swipe as well. Where the desktop acts on a swipe itself -- GNOME (3 fingers), Plasma Wayland (3 and 4), COSMIC (4) -- a rule for the same swipe would act twice: two workspaces at once, or the overview opening and closing. `modules/desktops/mouse-workspace-nav.nix` therefore renders three configurations and the session unit picks one from `XDG_CURRENT_DESKTOP`: three-finger left/right only on COSMIC, none on GNOME and Plasma Wayland. The third, all swipes, is started by LeftWM's theme hook, not the unit (Plasma X11, its other user, was retired with Plasma 6.8). A session the selector cannot place gets the side buttons alone. The `mouse-workspace-nav` flake check fails if the base configuration gains a gesture, or COSMIC's gains a four-finger or vertical one. Adding a desktop means deciding which swipes it lacks, not reusing a configuration.

### 58. Orca cannot register `orca-ide` itself, because appimage-run swallows `--appimage-extract`

Orca registers its terminal CLI by running `~/Applications/orca.appimage --appimage-extract` in a temp directory, expecting a tree with `resources/bin/orca-ide`, and then points `~/.cache/orca/appimage/launcher/installed` at it; the stub `launcher/orca-ide` (symlinked from `~/.local/bin/orca-ide`) execs that file. Bravais enables `programs.appimage` (`modules/compat/appimage.nix`), so the AppImage is run by appimage-run under bwrap and the flag reaches Orca's own Electron app instead of the AppImage runtime: nothing is extracted, Orca's settings show "Could not extract the Orca AppImage" and "`orca-ide` does not point to the current Orca AppImage payload", and the stub prints "Orca CLI is not ready". Diagnosed 2026-11-30 on the ThinkPad (`installed` absent; `/proc/sys/fs/binfmt_misc` had no type-2 entry for the file, disk was fine). appimage-run has already unpacked the same payload to `~/.cache/appimage-run/<hash>/`, so `users/mj/apps.nix` re-points `installed` there on each activation (only once Orca has made the launcher directory, and only while `installed` is missing, broken or already points into that cache, so a registration Orca managed itself is left alone) and puts a Nix `orca-ide` wrapper on PATH that resolves the newest such tree. Orca's settings still called that registration stale, because its check (`Zme`, read from Orca 1.4.304 on 2026-12-11) accepts only `installed` pointing at its own extraction folder, `~/.cache/orca/appimage/<namespace>/<generation>/resources/bin/orca-ide`: the namespace is the first 24 hex digits of SHA-256 of `generation-lease-v1\0<AppImage path>`, the generation the same of the file's `<dev>\0<ino>\0<size>\0<mtimeMs>`. So `orca-cli-link` (`users/mj/apps.nix`) computes both with Node, makes that folder a link to appimage-run's payload and points `installed` through it; it runs at activation and from the `orca-cli-link.path` user unit, which watches the AppImage (Orca's self-update replaces it, changing the generation) and appimage-run's cache (whose unpack ends with a `chmod` of the finished tree). A real folder there is Orca's own extraction and is never replaced. Do not remove `programs.appimage` for this: the other AppImages need it.

### 59. The build scratch must follow its drive: `nix-tmp-loop` is bound to the drive's mount unit, never triggered by a path unit

`/mnt/nix-tmp` (the Nix `build-dir`, constraint #28) is an ext4 image loop-mounted from the Expansion USB drive. On 2026-12-02 at 23:54 that drive dropped off the bus during a `preflight --full-update`; udisks re-mounted it eight minutes later under a new device name, but the loop stayed attached to the vanished drive's image (`losetup` showed its backing file as `/nix-tmp.img`, a path relative to the detached mount). The running build — `margo`'s cargo-vendor fetch — blocked on it with no CPU and no output for three and a half hours, and the retry failed at once with `Read-only file system`: the kernel had logged I/O errors on `loop0` and remounted the ext4 `emergency_ro`. Nothing in either failure named a drive; it was diagnosed from `findmnt`, `losetup -l` and `USB disconnect` in the kernel log. Recovery: `sudo systemctl restart nix-tmp-loop.service` (its `e2fsck -p` recovered the journal; the image was clean). The old `nix-tmp-loop.path` watched for the mountpoint *directory*, so it could not see the drive leave. Now `modules/core/nix-tmp.nix` makes the service `wantedBy`, `bindsTo` and `after` the drive's own mount unit (`run-media-<user>-Expansion.mount`): systemd starts it when udisks mounts the drive and stops it — `ExecStop` unmounts, lazily if a dying build still holds files — the moment the mount goes away, so builds fall back to the system disk; it is `restartIfChanged = false` so a switch never unmounts the scratch under a running build. `preflight` checks the scratch before the switch (`build-scratch`: read-only, or a loop over a backing file that no longer exists, stops the run; `--repair-scratch` restarts the unit instead) and watches it during the build, stopping `nixos-rebuild` (SIGINT, SIGTERM, then kill) if a mounted scratch breaks or disappears (`pkgs/preflight/src/scratch.rs`); the two deprecated scripts carry the pre-build check. Never go back to a `PathExists` trigger, and keep the `bindsTo`. Also: `max-silent-time` (1800 s) on every rebuild kills any build that prints nothing for 30 minutes, whatever the cause.

### 60. COSMIC's logout must stop `graphical-session.target`, or GNOME cannot start after it

`cosmic-session.target` binds to `graphical-session.target`, but nothing stops the latter when COSMIC logs out: `start-cosmic` (cosmic-session 1.11.0) only clears failed units when a session starts, and binding stops the COSMIC target when the graphical one stops, not the reverse. On 2026-12-07 a logout at 07:38:44 logged "Stopped target Cosmic Session Target" and the pre-target, but no "Stopped target Current graphical user session"; `systemctl --user show graphical-session.target` still reported it active, entered at the COSMIC login. GNOME, started 36 s later, never reached "Starting GNOME Session Manager": `.gnome-session-init-worker` aborted through `g_error` in `main` twice (coredumps at 07:39:18 and 07:39:33, nothing on the journal but the trace). Plasma started over the same stale target a minute later without complaint, which is why it looked like a GNOME problem. The earlier GNOME login that day (05:26) followed a Plasma logout, which does stop the target.

The fix is a drop-in, `PropagatesStopTo=graphical-session.target` on `cosmic-session.target` (`systemd.user.targets.cosmic-session` with `overrideStrategy = "asDropin"`, since the unit ships in the cosmic-session package). Diagnose a session that fails to start after another with `systemctl --user is-active graphical-session.target` from a TTY; `systemctl --user stop graphical-session.target` clears it by hand (it also ends whatever session owns it).

### 61. On Plasma, KWallet must not serve the Secret Service, or every app's logins split by session

Browsers and Electron apps encrypt their cookies and tokens with a "Safe
Storage" key kept in the Secret Service (`org.freedesktop.secrets`). Bravais
means that to be gnome-keyring in every session: the greetd password unlocks
it (`modules/core/keyring.nix`), the Flatpak browsers are pointed at libsecret
by their `XDG_CURRENT_DESKTOP=GNOME` override, and the Nix-built Electron apps
by `steelbore.keyring.chromiumFlag`.

Plasma 6 ships `ksecretd` (kwallet 6.32), KWallet's own Secret Service, and
its session starts it before anything asks for gnome-keyring. On 2026-12-10
the Plasma journal showed `gnome-keyring-daemon: another secret service is
running`, and the default collection answering apps was `"kdewallet"`. Every
app found no key of its own there, made a new one in KWallet
(`kdewallet.kwl` rewritten that morning) and could no longer read what it had
stored under the old key: signed out on Plasma, even with the wallet
unlocked at login, and signed out again on Niri, GNOME, COSMIC or LeftWM
after anything was signed into on Plasma. KDE's portal config also routed
sandboxed apps' Secret portal requests to KWallet (`kde-portals.conf`:
`Secret=kwallet`).

The fix keeps KWallet for KDE's own clients but switches off its Secret
Service API (`kwalletrc`: `[org.freedesktop.secrets] apiEnabled=false`, the
key `ksecretd` reads; `users/mj/desktop-theme.nix`) and routes the KDE
portal's `Secret` interface to `gnome-keyring` (`modules/desktops/plasma.nix`),
as the Niri, LeftWM and Margo configs already do. Check it after a Plasma
login: `busctl --user status org.freedesktop.secrets` must name
`gnome-keyring-daemon`, and the `Label` of
`/org/freedesktop/secrets/aliases/default` must not be `kdewallet`. Logins
made on Plasma while KWallet served were encrypted with KWallet's keys and
need signing into once more.

### 62. The symbolic emblem follows the colour scheme only under an icon theme that says so

Plasma's launcher buttons (Kickoff, the Application Dashboard, Kicker) show
`logoSymbolic`, `steelbore-os-symbolic.svg` from `pkgs/steelbore-branding`:
the emblem with every fill turned into `currentColor` under KDE's
`ColorScheme-Text` class, inside a `<style id="current-color-scheme">` whose
fallback colour is the palette's `foreground`. The plain `logo` it replaces
there is drawn in that pale foreground and all but vanished when Plasma was
switched to a light colour scheme (2026-12-11).

The recolouring is not the SVG's doing. The buttons draw it through
`Kirigami.Icon` and libplasma's `iconFromTheme`, and kiconthemes'
`KIconLoaderPrivate::processSvg` replaces that stylesheet with the active
scheme's text colour, but only when the active icon theme declares
`FollowsColorScheme=true` in its `index.theme`. Breeze (Plasma's default)
and Papirus do. Under an icon theme without it the stylesheet's fallback
wins, and the emblem is pale on a light panel again, with no error.
The `-symbolic` suffix plays no part in this; the style id does.

Check it after changing the icon theme: switch Plasma between a light and a
dark colour scheme and watch the emblem on the panel.

### 63. The touchpad key switches the kernel's `inhibited` flag, not a desktop setting

`steelbore-touchpad-toggle` (Super+Ctrl+T) writes `/sys/class/input/inputN/inhibited`
(Linux 5.6+), which makes the input core drop every event from the device.
That is the only switch every Bravais session shares: GNOME's
`send-events` key, KDE's touchpad KCM, COSMIC's setting and libinput's
`xinput`/`niri` options each cover one session, and some only X11 or only
Wayland. The cost is that none of those settings shows the touchpad as off.

The attribute is root-owned. A udev rule in `modules/hardware/touchpad.nix`
hands it to the `input` group on the touchpad's `event*` node
(`ID_INPUT_TOUCHPAD=1`, set by `60-input-id.rules`) and acts on the parent
`inputN` directory with `/sys%p/../inhibited`. Without the rule the command
exits 4 with the `udevadm trigger` hint. The rule is read at device add or
change, so a rebuild reaches an already-present touchpad only after
`sudo udevadm trigger --subsystem-match=input --action=change` or a reboot.
The flag lives in the kernel, so it resets to on at boot. Keep it that way:
a touchpad that stays off across a reboot is a lock-out on a laptop with no
other pointer.

### 64. OpenCode Desktop 2.6 is a native app, not Electron: no `resources/`, no keyring flag, dlopen()ed libraries

From 2.6 the `.deb` holds `/usr/bin/opencode` (a wgpu GUI), `/usr/share/opencode/opencode-cli` and an `/opt/OpenCode/ai.opencode` symlink. The old package looked for `/opt/OpenCode/<launcher>` in the `.desktop` Exec= line, found `/usr/bin/opencode` instead and failed at 2026-12-20's `preflight` (`no executable launcher named by Exec= (got '')`), which reverted the bump. `pkgs/opencode-desktop/package.nix` now installs the GUI and CLI under `libexec/opencode-desktop/{bin,share/opencode}` (the GUI finds the CLI beside itself) with a wrapper on PATH. Only libc is DT_NEEDED, so the windowing, GPU, font, audio, image and ICU libraries are `runtimeDependencies`. The wrapper sets `OPENCODE_DISABLE_AUTOUPDATE=1`, and `modules/packages/ai.nix` no longer passes `--password-store=gnome-libsecret`, which only Chromium understands. The install check still runs `opencode-cli --version` and `serve --help` (constraint #54: keep `dontStrip`). Built and checked in the Nix sandbox only; the GUI itself is not yet confirmed on the machine.

### 65. OpenCode Dev installs beside stable and is pinned by hand to a build from upstream's update feed

`pkgs/opencode-desktop-dev` packages the Rune app's dev channel. It is published only on `https://opencode.ai/update/api/dev/desktop/opencode` (JSON with the version and file list), not on GitHub releases, and its `.deb` has its own names (`opencode-dev` binary, `/usr/share/opencode-dev/` with `i18n`, `ai.opencode.desktop.dev.desktop`), so it shares no path with stable (#64) and both can be installed. Its launcher is `opencode-desktop-dev`. `update-vendored` does not bump it: builds are numbered `0.0.0-dev-N`, replaced often, and an old URL can 404, so a bump is a manual edit of `version` and `hash`. Built and checked in the Nix sandbox only.

### 66. COSMIC's radio OSD is a patched `cosmic-osd`, tied to one version

Upstream `cosmic-osd` has one radio icon, the airplane, shown when "every rfkill device is blocked" flips. `pkgs/cosmic-osd/radio-osd.patch` (overlay in `modules/core/nix.nix`) replaces that with its own `/dev/rfkill` reader: Bluetooth alone and Wi-Fi alone get their own icons, and the airplane appears only when both switch the same way within 0.7 s. One blocked Bluetooth device counts as Bluetooth off, because the ThinkPad lists both `hci0` and `tpacpi_bluetooth_sw` and COSMIC blocks only `hci0`. The patch makes `cosmic-osd` a local source build, and the overlay applies it only to version 1.12.0. After a COSMIC bump the rebuild warns and installs the stock OSD; refresh the patch (it carries unit tests) and raise the version in the overlay. The dunst popups of `steelbore-bt-toggle` and `steelbore-airplane-toggle` serve only Niri, Margo and LeftWM.

### 67. Plasma's radio popups come from `steelbore-plasma-radio-osd`

plasmashell 6.8 offers `bluetoothEnabledChanged` and `wifiEnabledChanged` on `org.kde.osdService`, but no caller turned up in plasma-workspace, plasma-nm, bluedevil, powerdevil, plasma-desktop, plasma-pa or KWin. The user service (`modules/desktops/plasma.nix`, bound to `plasma-core.target`) watches `/dev/rfkill` and calls them through `busctl`, and uses `showText` for airplane mode. Its rules for telling the three apart are those of #66: change `src/radios.rs` and `pkgs/cosmic-osd/radio-osd.patch` together. If a later Plasma starts calling these itself, popups will double, so drop the service. GNOME is unchanged by choice (Mohamed, 2026-12-22): its own Bluetooth and airplane icons appear for the keys only.

### 68. `steelbore-menu` hides menu entries by overriding them

Most duplicate launchers are read-only (the Nix store, Flatpak exports), so
none can be deleted. The Desktop Entry Specification gives
`$XDG_DATA_HOME/applications` precedence over every `$XDG_DATA_DIRS` directory
for the same file ID, so `steelbore-menu` writes a copy of the entry there with
`NoDisplay=true` and `X-Steelbore-Menu=hidden`. A copy rather than a bare
`Hidden=true` keeps icons, window matching and panel pins working. `MimeType`
is dropped from the copy unless the entry is a default handler, otherwise a
hidden application could still be picked to open a file.

What it relies on, and must keep:

- **A shared name is not proof.** GNOME's and KDE's System Monitor share one.
  `duplicate apply` acts only when the target, the window class or the ID's application
  part agrees, or when the other entry cannot start. `Exec=` existing is all
  "can start" means: the nixpkgs Ion Fury launcher exists but has no game data,
  so that choice needs
  `steelbore-menu entry keep 'Ion Fury.desktop'`.
- **Entries no session shows together are not duplicates** (the two Ringboard
  entries, split by `OnlyShowIn`/`NotShowIn=leftwm`). The session names are
  `DESKTOPS` in `src/entry.rs`; a new session goes there too.
- **An entry is hidden only while the kept one works.** The login service
  lifts the override otherwise, so an uninstall cannot remove the last copy
  from the menu.
- **The search paths are added to, not only read from the environment**: a user
  service has a shorter `XDG_DATA_DIRS`, and a kept entry that merely was not
  found would bring every duplicate back.
- **`src/theme.rs` and `data/themes.json` are links into `pkgs/preflight`**, so
  the palette has one copy; `package.nix` replaces them with the files.
- **Links in the user directory belong to Home Manager** and are never replaced.

The record and the backups of the user's own launchers are in
`~/.local/share/steelbore-menu`. The six sessions were not checked on the
machine yet.

### 69. A type nobody declares opens in the first claimant by name

COSMIC Files opened a PDF in Brave (2026-12-22) although neither `xdg-mime` nor
`gio` named it. It reads only the `mimeapps.list` files, not `mimeinfo.cache`
(`src/mime_app.rs`), and for a type without a default it sorts the applications
that claim it by name and takes the first. Every Chromium browser claims
`application/pdf`. `xdg-mime query default` answers from a different rule, so it
does not show the problem; `steelbore-defaults audit` does.

- **The durable fix is a role** in `lib/default-apps.nix`. `pdfViewer`,
  `mailClient`, `archiveManager`, `videoPlayer` and `audioPlayer` exist for this
  reason alone and drive no environment variable.
- **`~/.config/<desktop>-mimeapps.list` is the user's.** Desktops read it before
  Home Manager's `mimeapps.list`. `steelbore-defaults` writes one per session
  (`DESKTOPS` in `src/store.rs`; a new session goes there too), and COSMIC Files
  writes `cosmic-mimeapps.list` once it exists, dropping comments. So ownership
  is per line, by the record in `~/.local/share/steelbore-defaults`, never by a
  marker in the file, and nothing may delete these files wholesale.
- **COSMIC looks up the whole `XDG_CURRENT_DESKTOP`**, lowercased, not each part
  as the XDG spec says. Margo's is `margo:mango`, hence a file of that name too.
- **The activation runs `type sync`**, which ends temporary choices and those
  whose declaration changed. It must not fail the activation (#30).
- **`output.rs`, `table.rs`, `shaped.rs` and `explore.rs` are links into
  `pkgs/steelbore-menu`**, and the theme files into `pkgs/preflight`;
  `package.nix` replaces them with the files. `cargo fmt` follows the links.
