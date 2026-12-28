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
  # Update procedure: run `nix run .#update-vendored -- browseros` (plan 5.1) —
  # or by hand: bump version, swap the URL, then refresh the hash with
  #   nix store prefetch-file --hash-type sha256 <url>
  # Since 2026-10 the browser ships as "BrowserOS neo" under `browserclaw/v…`
  # tags, and a tag can carry a newer maintenance build than its name, so the
  # release tag is pinned beside the build's version.
  browserosVersion = "0.54.0.7";
  browserosTag = "browserclaw/v0.54.0.7";
  browserosSrc = pkgs.fetchurl {
    url = "https://github.com/browseros-ai/BrowserOS/releases/download/${browserosTag}/BrowserOS_neo_v${browserosVersion}_x64.AppImage";
    hash = "sha256-/3zvF6rxQK+DLw0PbogfYWs8exCENX+7ezx7xEIkAHM=";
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
    # Qt 6 for Chromium's Qt theme (Settings → Appearance → Mode → Qt). The
    # browser ships libqt6_shim.so, which loads libQt6Core/Gui/Widgets at
    # startup; the FHS environment had none, so the Qt option did nothing.
    # The platform theme and style come from the session's QT_PLUGIN_PATH
    # and QT_QPA_PLATFORMTHEME (users/mj/desktop-theme.nix), which reach the
    # sandbox along with /nix and /run, so this qtbase must stay the same Qt
    # as the session's plugins: take it from the same pkgs, never unstable.
    # GTK needs nothing here: GTK 3 and the adw-gtk3 theme already resolve.
    extraPkgs = p: [
      p.qt6.qtbase
      p.qt6.qtwayland
    ];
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

  # Runs every launch of a native browser in its own scope inside
  # app-browsers.slice, the memory cap modules/core/memory.nix sets for all
  # browsers. A Flatpak gets there by its predictable scope name; a native
  # launch's scope is named by whichever desktop started it (or there is
  # none, under Niri), so the launcher asks for the slice itself. The
  # desktop entries are rewritten to run these launchers, not the
  # originals. Without a user manager (a bare TTY, a container) it runs
  # the browser directly.
  inBrowserSlice =
    browser:
    pkgs.symlinkJoin {
      inherit (browser) name meta;
      paths = [ browser ];
      postBuild = ''
        for bin in $out/bin/*; do
          target=$(readlink -f "$bin")
          rm "$bin"
          cat > "$bin" <<EOF
        #!${pkgs.runtimeShell}
        if [ -S "\''${XDG_RUNTIME_DIR:-/nonexistent}/systemd/private" ]; then
          exec ${pkgs.systemd}/bin/systemd-run --user --scope --quiet --collect \\
            --slice=app-browsers.slice --property=OOMPolicy=continue --expand-environment=no \\
            --unit="app-browser-$(basename "$bin")-\$\$" -- "$target" "\$@"
        fi
        exec "$target" "\$@"
        EOF
          chmod +x "$bin"
        done
        for entry in $out/share/applications/*.desktop; do
          source=$(readlink -f "$entry")
          rm "$entry"
          sed "s|${browser}/bin/|$out/bin/|g" "$source" > "$entry"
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

        # librewolf → Flatpak: io.gitlab.librewolf-community.librewolf (Firefox source build)
      ])
      # Chrome, Brave and Edge come from nixpkgs, not Flathub (moved
      # 2026-12-14). The derivations repack each vendor's own release
      # (`sourceProvenance = binaryNativeCode`), so they substitute from
      # cache.nixos.org and are never built here — the "Chromium source
      # build" reasoning that once sent them to Flatpak was never true of
      # them. Natively they follow the Qt theme on Plasma (`plasmaSupport`
      # adds the Plasma platform theme and Breeze), which a Flatpak cannot,
      # and reach the Plasma, GNOME and Bitwarden hosts without the relays
      # users/mj/browser-integration.nix writes for Opera.
      #
      # From `pkgs` (stable), which carries the same or a newer release than
      # unstable for all three (checked 2026-12-14). Edge in nixpkgs can lag
      # Microsoft's release by a version; Opera stays on Flathub because
      # nixpkgs dropped it.
      #
      # The flag picks the Secret Service for saved passwords, the same as
      # every other Chromium app here (modules/core/keyring.nix).
      ++
        map
          (
            browser:
            inBrowserSlice (
              browser.override {
                plasmaSupport = true;
                commandLineArgs = config.steelbore.keyring.chromiumFlag;
              }
            )
          )
          (
            with pkgs;
            [
              google-chrome # Chromium/binary -- Google Chrome
              brave # Chromium/binary -- Brave
              microsoft-edge # Chromium/binary -- Microsoft Edge
            ]
          )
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
      # `pkgs/update-vendored` package — there is no version/hash pinned in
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
