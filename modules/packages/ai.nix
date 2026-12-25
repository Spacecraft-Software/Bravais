# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — AI Coding Assistants and Tools
{
  config,
  lib,
  pkgs,
  unstablePkgs,
  ...
}:

let
  # Bake the Secret Service flag into an in-tree Electron package's launcher
  # (each takes `extraFlags`). See the Claude Desktop entry for why.
  withKeyringFlag = pkg: pkg.override { extraFlags = [ config.steelbore.keyring.chromiumFlag ]; };

  codexDesktop = withKeyringFlag (import ../../pkgs { inherit pkgs; }).codex-desktop;
in
{
  options.steelbore.packages.ai = {
    enable = lib.mkEnableOption "AI coding assistants and tools";
  };

  config = lib.mkIf config.steelbore.packages.ai.enable {
    environment.systemPackages =
      (with pkgs; [
        # AI Coding Assistants (Rust preferred)
        aichat # Rust — Universal chat REPL
        # gemini-cli                 # DISABLED — re-enable by uncommenting
        # opencode                   # DISABLED — re-enable by uncommenting (Go coding agent)
        # kilocode-cli              # Coding agent (Kilo Code) — not in nixpkgs
        # codex                     # DISABLED — re-enable by uncommenting (OpenAI Codex CLI)
        # github-copilot-cli           # DISABLED — re-enable by uncommenting
        gpt-cli
        gorilla-cli # Python — LLMs for your CLI (Gorilla LLM)
        # llm                      # Python — Simon Willison's universal LLM CLI
        # task-master wrapper DISABLED — re-enable by uncommenting the
        # writeShellApplication block below. Rationale (preserved):
        # task-master-ai npm build is broken in nixpkgs (lockfile omits
        # @biomejs/biome and esbuild platform-specific optionalDependencies,
        # which `npm ci` refuses to ignore even with --omit=optional or
        # fetcher v2). Workaround: ship a `task-master` wrapper that runs
        # the package via npx. First invocation populates ~/.npm/_npx;
        # subsequent ones are near-instant.
        # (writeShellApplication {
        #   name = "task-master";
        #   runtimeInputs = [ nodejs ];
        #   text = ''exec npx -y --package=task-master-ai task-master "$@"'';
        # })
        # claude-code is currently installed out-of-band via the official
        # installer; the unstablePkgs entry below is commented out. See the
        # block under `with unstablePkgs;` for re-enabling.
        # Ollama moved to modules/services/ollama.nix (official prebuilt —
        # nixpkgs' 0.24.0 is too old for current models).
      ])
      # bravais-mcp: locally packaged first-party MCP utility
      ++ [ (import ../../pkgs { inherit pkgs; }).bravais-mcp ]
      # mcp-nixos: always from nixpkgs-unstable via specialArgs threading.

      ++ (with unstablePkgs; [
        # claude-code intentionally disabled — installed out-of-band via the
        # official installer (npm `@anthropic-ai/claude-code` or the curl
        # one-shot) to get same-day upstream releases. Re-enable by
        # uncommenting and rebuilding; see CONSTRAINTS.md #4 for the
        # original rationale.
        # claude-code
        # mcp-nixos DISABLED — pulls fastmcp whose tests hang in Nix sandbox
      ])
      # Claude Desktop — official Anthropic Linux beta, repackaged from the .deb
      # (no nixpkgs package). Derivation + version/hash-bump notes live in
      # pkgs/claude-desktop/. Unfree; allowUnfree is set in modules/core/nix.nix.
      #
      # The keyring flag is not optional under Niri, LeftWM or Margo: Electron
      # picks its credential backend from XDG_CURRENT_DESKTOP, maps "niri" to
      # DE_OTHER and falls back to plaintext, which Claude reports as "No
      # system keyring is available" although gnome-keyring is running and
      # unlocked (modules/core/keyring.nix). Same cause and cure as the editors
      # in editors.nix; the flag goes into the package's own wrapper so the
      # .desktop entry, a launcher and a terminal all get it. The other
      # Electron apps below (OpenCode, Goose, Codex, Grok Bot) get it the same
      # way. GitHub Copilot is Tauri, not Electron, so the flag does not apply.
      ++ [
        (withKeyringFlag (import ../../pkgs { inherit pkgs; }).claude-desktop)
      ]
      # GitHub Copilot Desktop — official GitHub Tauri app, repackaged from the
      # .deb. Derivation + version/hash-bump notes live in pkgs/github-copilot-app/.
      # Unfree; same allowUnfree gate as claude-desktop.
      ++ [ (import ../../pkgs { inherit pkgs; }).github-copilot-app ]
      # OpenCode Desktop — official OpenCode agent app, repackaged from the
      # .deb. Derivation + version/hash-bump notes live in pkgs/opencode-desktop/.
      # MIT license.
      ++ [ (import ../../pkgs { inherit pkgs; }).opencode-desktop ]
      # OpenCode Dev — the Rune app's dev channel, installed beside stable
      # (own binary, own desktop entry). Pinned by hand: see pkgs/opencode-desktop-dev/.
      ++ [ (import ../../pkgs { inherit pkgs; }).opencode-desktop-dev ]
      # Goose Desktop — official Block AI agent app, repackaged from the .deb.
      # Deliberately not upstream's Flatpak (tested 2026-12-09): Flatpak resets
      # the XDG directories after any override, so the app could not share
      # ~/.config/goose and the sessions with the goose CLI, and its agent's
      # shell and npx/uvx extensions would see only the sandbox's
      # /app/bin:/usr/bin, not nix, cargo or node. Derivation + version/hash-bump
      # notes live in pkgs/goose-desktop/. Apache-2.0 license.
      ++ [ (withKeyringFlag (import ../../pkgs { inherit pkgs; }).goose-desktop) ]
      # Codex Desktop — OpenAI's official Codex app, repackaged from the .deb
      # (upstream package name is `chatgpt`). Derivation + bump notes live in
      # pkgs/codex-desktop/. Unfree; same allowUnfree gate as claude-desktop.
      # NOTE: upstream publishes only a `latest` URL with no versioned path, so
      # this pin breaks whenever OpenAI ships a build and the pinned artifact
      # cannot be refetched — see the header of pkgs/codex-desktop/package.nix.
      ++ [ codexDesktop ]
      # Grok Bot — desktop agent, repackaged from the official .deb. Published
      # by Cursor/Anysphere rather than xAI despite the name (Vendor:
      # "SpaceXAI <hi@cursor.com>", Homepage: cursor.com). Not in nixpkgs on
      # either channel — the only `grok` attribute is the unrelated `grok-cli`.
      # Unfree; same allowUnfree gate as claude-desktop.
      # NOTE: deliberately OUTSIDE update-vendored — its URL carries an
      # opaque build hash and upstream publishes no release feed, so a bump is
      # manual. See the header of pkgs/grok-bot/package.nix.
      ++ [ (withKeyringFlag (import ../../pkgs { inherit pkgs; }).grok-bot) ]
      # CodeRabbit CLI — local AI code review before a PR, the gate after the
      # GLM review in docs/ai-delegation.md. Pinned release archive instead of
      # upstream's curl installer; bumped by update-vendored. Unfree.
      ++ [ (import ../../pkgs { inherit pkgs; }).coderabbit-cli ]
      # Agent multiplexer (nixpkgs) and coding-CLI orchestrator (vendored).
      # freemux reads the CLIs' saved sessions and, for quota checks, their
      # login credentials.
      ++ [
        pkgs.herdr # Rust
        (import ../../pkgs { inherit pkgs; }).freemux # Rust
        (import ../../pkgs { inherit pkgs; }).herdr-app # Rust -- Herdr desktop app
        (import ../../pkgs { inherit pkgs; }).herdr-core # Rust -- runs its terminals (`hc`)
      ]
      # Obscura — headless browser for AI agents: fetch, run JS on a real V8
      # isolate, screenshot, scrape, and serve CDP — no Chromium, no Node.
      # Source-built rather than `unstablePkgs.obscura` because nixpkgs carries
      # 0.1.10, which predates the render crate outright; see pkgs/obscura/ for
      # the full rationale and the version/hash-bump procedure.
      #
      # System-wide on purpose: it also ships an MCP server (`obscura mcp`), and
      # mcp-servers/mcp.toml resolves servers by BARE NAME on PATH (constraint
      # #23), so the system profile is where it has to land.
      ++ [ (import ../../pkgs { inherit pkgs; }).obscura ];

    # Keep the pinned Codex .deb alive across garbage collection (#49). Its URL
    # is `…/latest/`, so once OpenAI ships a build the pinned file can never
    # be refetched. Without this root the weekly GC deletes the source, the
    # next nixpkgs bump forces a rebuild, the refetch gets the new upload and
    # the switch dies on a hash mismatch. Rooted, a rebuild reuses the store
    # copy and only `update-vendored codex-desktop` moves the pin.
    system.extraDependencies = [ codexDesktop.src ];
  };
}
