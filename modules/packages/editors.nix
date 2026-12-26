# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Text Editors and IDEs
{
  config,
  lib,
  pkgs,
  unstablePkgs,
  ...
}:

let
  # Chromium picks its credential backend from XDG_CURRENT_DESKTOP. Under Niri
  # and LeftWM that reads "niri"/"leftwm", which Chromium maps to DE_OTHER — so
  # it skips the Secret Service and falls back to plaintext storage, surfacing
  # as "An OS keyring couldn't be identified…" in Cursor and friends. The
  # keyring daemon itself is fine (see modules/core/keyring.nix); only the
  # auto-detection fails, so name the backend explicitly.
  #
  # Wrapping keeps each package's own .desktop file working: their Exec lines
  # are bare command names (`Exec=grok-build %F`), resolved through PATH, so the
  # wrapper in $out/bin shadows the original.
  withKeyring =
    bins: pkg:
    pkgs.symlinkJoin {
      name = "${lib.getName pkg}-keyring";
      paths = [ pkg ];
      nativeBuildInputs = [ pkgs.makeWrapper ];
      postBuild = lib.concatMapStringsSep "\n" (bin: ''
        wrapProgram $out/bin/${bin} \
          --add-flags "${config.steelbore.keyring.chromiumFlag}"
      '') bins;
    };
in
{
  options.steelbore.packages.editors = {
    enable = lib.mkEnableOption "Text editors and IDEs";
  };

  config = lib.mkIf config.steelbore.packages.editors.enable {
    environment.systemPackages =
      (with pkgs; [
        # Linting
        markdownlint-cli2 # Markdown linter

        # TUI Editors (Rust preferred)
        helix # Rust — Modal editor
        amp # Rust — Vim-like
        msedit # Rust — MS-DOS style

        # TUI Editors (Standard)
        neovim
        vim
        mg # Micro Emacs
        zile # Lightweight Emacs clone
        zee # Rust — Minimal terminal editor
        mc # Midnight Commander

        # GUI Editors (Rust preferred)
        zed-editor # Rust — GPU-accelerated editor
        lapce # Rust — Lightning fast
        neovide # Rust — Neovim GUI
        cosmic-edit # Rust — COSMIC editor
        cosmic-files # Rust — COSMIC file manager

        # GUI Editors (Standard)
        emacs-pgtk # Emacs with pure GTK backend (Wayland-native)
        gedit
      ])
      ++ [
        # GUI Editors (FHS variants). Electron apps: keyring-wrapped.
        # Grok Build, the editor formerly Cursor — the .deb repackaged in an
        # FHS env (pkgs/grok-build/) until nixpkgs' code-cursor follows the
        # rename. `cursor` stays as a second name for the same launcher.
        (withKeyring [
          "grok-build"
          "cursor"
        ] (import ../../pkgs { inherit pkgs; }).grok-build)
        (withKeyring [ "kiro" ] unstablePkgs.kiro-fhs) # Kiro editor
        # vscode-fhs → Flatpak: com.visualstudio.code

        # VSCodium — shipped BOTH here and as the Flatpak com.vscodium.codium
        # (modules/packages/flatpak.nix), at the user's request: a deliberate
        # exception to that file's "never both" delivery policy. The two keep
        # separate state — this one ~/.config/VSCodium + ~/.vscode-oss, the
        # Flatpak ~/.var/app/com.vscodium.codium — and both launchers are
        # named "VSCodium"; the Flatpak's desktop id is com.vscodium.codium.
        # Unstable: VSCodium ships monthly and stable falls behind between
        # releases (ten releases behind on 26.05; level at the 26.11 branch-off).
        (withKeyring [ "codium" ] unstablePkgs.vscodium-fhs) # TypeScript/Electron — VS Code without MS telemetry

        # Antigravity 2.0 Desktop app — the standalone, agent-orchestration
        # app (antigravity-hub), distinct from the IDE below. No IDE required.
        (withKeyring [ "antigravity" ] unstablePkgs.antigravity-hub)

        # Antigravity IDE only — the `agy` CLI is installed out-of-band via the
        # upstream install script and must NOT come from Nix. The data folder is
        # the one the former antigravity-nix flake used; without the flag the
        # IDE would start fresh in ~/.config (constraint #27).
        (withKeyring [ "antigravity-ide" ]
          (unstablePkgs.antigravity-ide.override {
            commandLineArgs = "--user-data-dir=$HOME/.antigravity-ide";
          }).fhs
        )
      ];
  };
}
