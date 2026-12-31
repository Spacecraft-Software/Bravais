# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — in-tree package index (elegance plan 3.2).
# Single callPackage surface for every vendored/first-party package; consumed
# by the modules AND exposed as the flake's `packages.x86_64-linux` output so
# each can be built/tested standalone via `nix build .#<name>`.
#
# `branding` is the Spacecraft-Software/Branding source (flake input). Only
# steelbore-branding and steelbore-ksplash read it, so it is optional here:
# the other call sites leave it out, and those two packages fail with a clear
# message if they are built without it. `adguard` ({ cli, ui }, the two
# AdGuard source inputs) and `rqbit` (the rqbit source) are optional the
# same way: only the packages built from them read them. `steelboreToml` (the
# palette contract, `steelborePalette.tomlFile`) is optional the same way;
# only cyclorama embeds it. `rustToolchain` (a fenix stable toolchain) is
# optional the same way: only ratspace, which needs a newer Rust, reads it.
{
  pkgs,
  branding ? null,
  adguard ? null,
  rqbit ? null,
  paperwm ? null,
  resource-monitor ? null,
  steelboreToml ? null,
  rustToolchain ? null,
}:
let
  # AdGuard CLI's input is a release tarball; its version is the one in the
  # URL flake.lock records, so flake.nix states it once.
  # A release input's version, from the URL flake.lock records for it.
  lockedUrl = node: (builtins.fromJSON (builtins.readFile ../flake.lock)).nodes.${node}.original.url;
  adguardCliVersion = builtins.head (
    builtins.match ".*/adguard-cli-([^/]+)-linux-x86_64\\.tar\\.gz" (lockedUrl "adguard-cli")
  );
  resourceMonitorVersion = builtins.head (
    builtins.match ".*/releases/download/([^/]+)/.*" (lockedUrl "resource-monitor")
  );
  adguard-cli = pkgs.callPackage ./adguard-cli/package.nix {
    adguardCliSrc = if adguard == null then null else adguard.cli;
    version = adguardCliVersion;
  };
  # Bound once so steelbore-plymouth builds with the same derivation the
  # flake exports, rather than a second callPackage of it.
  steelbore-quantize = pkgs.callPackage ./steelbore-quantize/package.nix { };
  steelbore-plymouth = pkgs.callPackage ./steelbore-plymouth/package.nix {
    inherit steelbore-quantize;
  };
in
{
  inherit steelbore-quantize steelbore-plymouth adguard-cli;
  adguard-ui = pkgs.callPackage ./adguard-ui/package.nix {
    adguardUiSrc = if adguard == null then null else adguard.ui;
    inherit adguard-cli;
  };
  steelbore-audio-led = pkgs.callPackage ./steelbore-audio-led/package.nix { };
  steelbore-beacon = pkgs.callPackage ./steelbore-beacon/package.nix { };
  steelbore-cosmic-banner = pkgs.callPackage ./steelbore-cosmic-banner/package.nix { };
  steelbore-cosmic-hotcorner = pkgs.callPackage ./steelbore-cosmic-hotcorner/package.nix { };
  steelbore-cosmic-monitor = pkgs.callPackage ./steelbore-cosmic-monitor/package.nix { };
  steelbore-cosmic-theme = pkgs.callPackage ./steelbore-cosmic-theme/package.nix { };
  steelbore-defaults = pkgs.callPackage ./steelbore-defaults/package.nix { };
  steelbore-gnome-banner = pkgs.callPackage ./steelbore-gnome-banner/package.nix { };
  steelbore-gnome-overview = pkgs.callPackage ./steelbore-gnome-overview/package.nix { };
  steelbore-menu = pkgs.callPackage ./steelbore-menu/package.nix { };
  steelbore-plasma-radio-osd = pkgs.callPackage ./steelbore-plasma-radio-osd/package.nix { };
  steelbore-reticle = pkgs.callPackage ./steelbore-reticle/package.nix { };
  steelbore-touchpad-toggle = pkgs.callPackage ./steelbore-touchpad-toggle/package.nix { };
  steelbore-brightness = pkgs.callPackage ./steelbore-brightness/package.nix { };
  steelbore-browser = pkgs.callPackage ./steelbore-browser/package.nix { };
  steelbore-niri-unmax = pkgs.callPackage ./steelbore-niri-unmax/package.nix { };
  steelbore-cosmic-unmax = pkgs.callPackage ./steelbore-cosmic-unmax/package.nix { };
  steelbore-idle-saver = pkgs.callPackage ./steelbore-idle-saver/package.nix { };
  black-ops-one = pkgs.callPackage ./black-ops-one/package.nix { };
  sync-skills = pkgs.callPackage ./sync-skills/package.nix { };
  update-vendored = pkgs.callPackage ./update-vendored/package.nix { };
  cyclorama = pkgs.callPackage ./cyclorama/package.nix { inherit steelboreToml; };
  steelbore-plasma-banner = pkgs.callPackage ./steelbore-plasma-banner/package.nix { };
  steelbore-bar-icons = pkgs.callPackage ./steelbore-bar-icons/package.nix { };
  steelbore-ksplash = pkgs.callPackage ./steelbore-ksplash/package.nix { brandingSrc = branding; };
  steelbore-branding = pkgs.callPackage ./steelbore-branding/package.nix { brandingSrc = branding; };
  paperwm = pkgs.callPackage ./paperwm/package.nix { paperwmSrc = paperwm; };
  gnome-resource-monitor = pkgs.callPackage ./gnome-resource-monitor/package.nix {
    resourceMonitorSrc = resource-monitor;
    version = resourceMonitorVersion;
  };
  rqbit-desktop = pkgs.callPackage ./rqbit-desktop/package.nix { rqbitSrc = rqbit; };
  claude-desktop = pkgs.callPackage ./claude-desktop/package.nix { };
  chrome-remote-desktop = pkgs.callPackage ./chrome-remote-desktop/package.nix { };
  ollama = pkgs.callPackage ./ollama/package.nix { };
  github-copilot-app = pkgs.callPackage ./github-copilot-app/package.nix { };
  grok-bot = pkgs.callPackage ./grok-bot/package.nix { };
  bravais-mcp = pkgs.callPackage ./bravais-mcp/package.nix { };
  opencode-desktop = pkgs.callPackage ./opencode-desktop/package.nix { };
  opencode-desktop-dev = pkgs.callPackage ./opencode-desktop-dev/package.nix { };
  goose-desktop = pkgs.callPackage ./goose-desktop/package.nix { };
  grok-build = pkgs.callPackage ./grok-build/package.nix { };
  codex-desktop = pkgs.callPackage ./codex-desktop/package.nix { };
  adguardvpn-cli = pkgs.callPackage ./adguardvpn-cli/package.nix { };
  coderabbit-cli = pkgs.callPackage ./coderabbit-cli/package.nix { };
  crates-mcp = pkgs.callPackage ./crates-mcp/package.nix { };
  obscura = pkgs.callPackage ./obscura/package.nix { };
  bluetui = pkgs.callPackage ./bluetui/package.nix { };
  wiremix = pkgs.callPackage ./wiremix/package.nix { };
  ricom = pkgs.callPackage ./ricom/package.nix { };
  rmpd = pkgs.callPackage ./rmpd/package.nix { };
  freemux = pkgs.callPackage ./freemux/package.nix { };
  herdr-app = pkgs.callPackage ./herdr-app/package.nix { };
  herdr-core = pkgs.callPackage ./herdr-core/package.nix { };
  lap = pkgs.callPackage ./lap/package.nix { };
  lightningview = pkgs.callPackage ./lightningview/package.nix { };
  pic = pkgs.callPackage ./pic/package.nix { };
  muse-laptop-bridge = pkgs.callPackage ./muse-laptop-bridge/package.nix { };
  youtui = pkgs.callPackage ./youtui/package.nix { };
  skyroads = pkgs.callPackage ./skyroads/package.nix { };
  preflight = pkgs.callPackage ./preflight/package.nix { };
  steelbore-version = pkgs.callPackage ./steelbore-version/package.nix { };
  steelbore-vpn = pkgs.callPackage ./steelbore-vpn/package.nix { };
  browser-cap = pkgs.callPackage ./browser-cap/package.nix { };
  margo = pkgs.callPackage ./margo/package.nix { };
  ratspace = pkgs.callPackage ./ratspace/package.nix { inherit rustToolchain; };
}
