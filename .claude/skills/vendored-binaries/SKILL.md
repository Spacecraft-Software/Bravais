---
name: vendored-binaries
description: How to bump the nineteen version+hash-pinned upstream packages in the Bravais NixOS config that nix flake update cannot touch (claude-desktop, chrome-remote-desktop, ollama, goose-desktop, opencode-desktop, codex-desktop, github-copilot-app, adguardvpn-cli, obscura, coderabbit-cli, grok-build, browseros, rmpd, freemux, herdr-app, herdr-core, lap, lightningview, pic) plus the Artcraft Flatpak bundles. Use when asked to update or check a vendored binary, or when a vendored package fails to build. Covers pkgs/update-vendored, per-package failure isolation, and why obscura needs its own bumper with two hashes.
---

Nineteen packages pin an upstream `version` + `hash` that `nix flake update` cannot
touch: `claude-desktop`, `chrome-remote-desktop`, `ollama`, `goose-desktop`,
`opencode-desktop`, `codex-desktop`, `github-copilot-app`, `adguardvpn-cli`, `obscura`,
`coderabbit-cli`, `grok-build`, `rmpd`, `freemux`, `herdr-app`, `herdr-core`, `lap`, `lightningview`, `pic` (all in
`pkgs/`), and `browseros` (inline in `modules/packages/browsers.nix`). The
thirteen Artcraft Flatpak bundles are pinned the same way in one file,
`pkgs/artcraft/sources.nix` (target `artcraft`). `grok-build` also pins the build
`commit` in its download URL, which `up_grok_build` reads from Cursor's API. They are
**declarative, not self-updating** -- never bump one by hand.

```sh
nix run .#update-vendored --              # bump all + nix build each
nix run .#update-vendored -- --check      # report only, change nothing
nix run .#update-vendored -- ollama       # single package
nix run .#update-vendored -- --keep-failed ollama  # keep a failed bump to fix by hand
```

- **Failures are isolated per package** (fixed 2026-08-04). A build failure yields
  `action: "build failed"`; any other error yields `action: "error: …"`; both are
  re-listed in a summary block after the table. Before that fix, `nix build`
  raising propagated out of the `each` in `main`, so the first broken package
  silently skipped every package after it -- the run merely *looked* finished.
- **A failed build reverts the rewrite** (since 2026-12-11): the pin stays where
  it was and the table says `build failed (reverted)`. Left in place, a broken
  bump was built again by the system rebuild that `preflight --update-vendored`
  runs next, which failed hours later (grok-build 3.34.8). To fix the packaging,
  run the one package with `--keep-failed`: the version/hash rewrite then stays,
  as the starting point (`build failed`); check `git diff`.
- The tool exits **zero** even on failure, because `rebuild`'s monthly `--check`
  nag depends on it. Change that only if it is ever wired into CI.
- `up_github` takes a `tag_pattern` regex and a `strip_suffix` (empty when there
  is none) for repos whose tags carry decoration the version string does not
  (AdGuardVPNCLI tags `v1.7.12-release` for version `1.7.12`).
- **`obscura` is the only member built from SOURCE**, so `up_github` cannot bump it
  and `up_obscura` exists instead. It pins *two* hashes, neither a release asset:
  the `fetchFromGitHub` **unpacked-tree** hash (`io::prefetch_github_tree`, since
  `nix store prefetch-file` hashes the tarball and has no `--unpack`), and
  `cargoHash`, which no URL yields -- the vendored tree does not exist until cargo
  resolves the lock, so it is discovered by poisoning the hash, building, and
  parsing the `got:` line back out. `pkgs/obscura/librusty_v8.nix` is deliberately
  **not** bumped by the updater: that pin tracks Obscura's `deno_core` dependency,
  not its release cadence.
- **Never restate a pinned version in prose.** The ollama 0.31.1 -> 0.32.5 bump
  orphaned five hardcoded copies across modules and docs; they now point at
  `pkgs/ollama/package.nix` as the single source of truth. Same rule as §11.4 for
  palette values.
- `adguardvpn-cli` is the odd one out: upstream ships a **fully static** ELF, so it
  needs no `autoPatchelfHook` and no `buildInputs` -- unlike every other entry,
  most of which are a `.deb` needing the Electron/Chromium library chase. Its
  `installCheckPhase` runs `--version` under a scratch `HOME` (first run creates a
  data dir) to prove the static claim at build time.

- **`artcraft` is thirteen pins in one file**, one per storytold app, each on its
  own release cadence, so `up_github` (one `version =` per file) cannot drive it.
  `up_artcraft` parses every entry by app name and rewrites only the stale ones;
  the whole suite reports as one summary row whose `latest` column names what
  moved.
  There is no flake attr to build: nix-flatpak installs the bundle at the next
  switch, and reinstalls an app whose bundle hash changed.
