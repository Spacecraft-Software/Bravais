# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Web Browsers
{
  config,
  lib,
  pkgs,
  unstablePkgs,
  ...
}:

let
  # BrowserOS — agentic, Chromium-based browser shipped only as an x64 AppImage.
  # Wrapped with appimageTools.wrapType2 so it runs reproducibly from the Nix store
  # (FHS env + FUSE) instead of as a loose binfmt AppImage in ~/Applications/.
  # Update procedure: run `nu pkgs/update-vendored.nu browseros` (plan 5.1) —
  # or by hand: bump version, swap the URL, then refresh the hash with
  #   nix store prefetch-file --hash-type sha256 <url>
  # Since 2026-10 the browser ships as "BrowserOS neo" under `browserclaw/v…`
  # tags, and a tag can carry a newer maintenance build than its name, so the
  # release tag is pinned beside the build's version.
  browserosVersion = "0.52.1.1";
  browserosTag = "browserclaw/v0.52.0";
  browserosSrc = pkgs.fetchurl {
    url = "https://github.com/browseros-ai/BrowserOS/releases/download/${browserosTag}/BrowserOS_neo_v${browserosVersion}_x64.AppImage";
    hash = "sha256-xiwFDB/Wdih7EbIDKUqwXI7mrYrvojaarb2gs34aE3k=";
  };
  browserosContents = pkgs.appimageTools.extract {
    pname = "browseros";
    version = browserosVersion;
    src = browserosSrc;
  };
  browseros = pkgs.appimageTools.wrapType2 {
    pname = "browseros";
    version = browserosVersion;
    src = browserosSrc;
    # The menu entry and icons, which wrapType2 does not install on its own.
    # Without them the launcher only knew a hand-installed AppImage, and
    # `browseros.desktop` (the default-apps registry's id, lib/default-apps.nix)
    # resolved to that stale copy too. Neo ships them as `browserclaw`; they
    # are installed under `browseros`, the name the registry, the window rules
    # and the command use, with Exec pointed at the wrapper.
    extraInstallCommands = ''
      install -Dm644 ${browserosContents}/browserclaw.desktop \
        $out/share/applications/browseros.desktop
      substituteInPlace $out/share/applications/browseros.desktop \
        --replace-fail 'Exec=AppRun' 'Exec=browseros' \
        --replace-fail 'Icon=browserclaw' 'Icon=browseros'
      for icon in ${browserosContents}/usr/share/icons/hicolor/*/apps/browserclaw.png; do
        size=$(basename "$(dirname "$(dirname "$icon")")")
        install -Dm644 "$icon" "$out/share/icons/hicolor/$size/apps/browseros.png"
      done
    '';
  };
in
{
  options.steelbore.packages.browsers = {
    enable = lib.mkEnableOption "Web browsers";
  };

  config = lib.mkIf config.steelbore.packages.browsers.enable {
    # Firefox comes from nixpkgs, not Flathub. The "Firefox source build, too
    # large for march configs" reasoning that sent the other browsers to
    # Flatpak does not bind here: the march level only exports CFLAGS/RUSTFLAGS
    # for user-driven builds (modules/platform/x86-64.nix) and leaves the
    # system nixpkgs untouched, so `firefox` substitutes from cache.nixos.org
    # (verified 2026-09-22). `programs.firefox` is used rather than a bare
    # `environment.systemPackages` entry because it also carries the NixOS
    # policy and native-messaging-host plumbing.
    programs.firefox.enable = true;

    environment.systemPackages =
      (with pkgs; [
        browseros # Chromium/AppImage -- Agentic browser (appimageTools.wrapType2)

        # google-chrome → Flatpak: com.google.Chrome
        # brave → Flatpak: com.brave.Browser (Chromium source build, too large for march configs)
        # librewolf → Flatpak: io.gitlab.librewolf-community.librewolf (Firefox source build)
      ])
      # Tor Browser is the one browser here that stays in nixpkgs rather than
      # going to Flatpak: the derivation repacks the Tor Project's official
      # prebuilt `tor-browser-linux-x86_64-*.tar.xz`, so it is not a Firefox
      # source build and substitutes from cache.nixos.org — the "too large for
      # march configs" exception simply does not apply.
      #
      # From `unstablePkgs` deliberately. Point releases carry the Firefox-ESR
      # security patches, and an out-of-date Tor Browser is an anonymity
      # problem, not just a stale app — so the usual "stable lags meaningfully"
      # rule binds harder here than anywhere else in this file.
      #
      # The bundled updater is off (`policies.DisableAppUpdate = true` upstream,
      # unavoidable for a read-only store), so `nix flake update
      # nixpkgs-unstable` is the ONLY thing that moves this version. It is not a
      # `pkgs/update-vendored.nu` package — there is no version/hash pinned in
      # this tree to bump.
      #
      # Not wired into `default-apps.nix`: making it the `webBrowser` role would
      # push every link click through Tor, which is a different product than
      # having Tor Browser installed.
      ++ (with unstablePkgs; [
        tor-browser # Firefox/bundle -- Anonymity browser over the Tor network
      ]);
  };
}
