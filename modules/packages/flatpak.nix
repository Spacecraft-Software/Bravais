# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Declarative Flatpak Applications (via nix-flatpak)
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # ── Artcraft suite (storytold) ───────────────────────────────────────────
  # Not on Flathub and served from no signed remote: upstream ships each app
  # as a single-file `.flatpak` bundle on its GitHub release. So the bundle is
  # fetched into the store at a pinned version + hash (pkgs/artcraft/
  # sources.nix) and installed with nix-flatpak's `bundle`. Its `sha256` is the
  # pin's hash: when a bump changes it, nix-flatpak uninstalls the app and
  # installs the new bundle. App data in ~/.var/app survives that.
  #
  # Two consequences of bundle delivery:
  #   - The weekly `flatpak update` timer below cannot update these. A bundle
  #     has no remote to update from, so a new release lands only via
  #     `nix run .#update-vendored -- artcraft` plus a rebuild.
  #   - Each bundle is held twice, once as the fetched file in the store
  #     (rooted by the system generation) and once installed (~0.65 GB each).
  #
  # Each bundle names its own org.freedesktop.Platform branch (the apps differ,
  # and a bump can move one) and its runtime-repo, flathub, which supplies it.
  # The Artcraft Launcher is left out on
  # purpose: it installs and updates the apps itself, outside nix-flatpak.
  artcraftBundles = lib.mapAttrsToList (app: pin: {
    appId = "ai.storyteller.${app}";
    bundle = "${pkgs.fetchurl {
      url = "https://github.com/storytold/${app}/releases/download/v${pin.version}/${app}-${pin.version}-linux-x86_64.flatpak";
      inherit (pin) hash;
    }}";
    sha256 = pin.hash;
  }) (import ../../pkgs/artcraft/sources.nix);

  # ── Bitwarden in the Flatpak browsers ────────────────────────────────────
  # The browser extension reaches the desktop client (for unlock with
  # biometrics) through `desktop_proxy`, a native-messaging host the client
  # copies into each browser's NativeMessagingHosts folder and the browser
  # runs INSIDE its sandbox. Built by Nix, that binary loads its libraries
  # from these two store paths, which a sandbox does not have: it failed with
  # `execvp … No such file or directory` and the extension never connected.
  # Exposing them read-only is enough (verified 2026-12-11: the proxy then
  # connects and the client answers). The check below fails the build if
  # the proxy ever needs another path.
  bitwardenProxy = "${pkgs.bitwarden-desktop}/libexec/desktop_proxy";
  bitwardenProxyLibs = [
    pkgs.stdenv.cc.libc # glibc: the loader, libc, libm
    pkgs.stdenv.cc.cc.lib # libgcc_s
  ];
  bitwardenBrowsers = [
    "com.google.Chrome"
    "com.microsoft.Edge"
    "com.brave.Browser"
    "com.opera.Opera"
  ];
in
{
  options.steelbore.packages.flatpak = {
    enable = lib.mkEnableOption "Flatpak application management";
  };

  config = lib.mkIf config.steelbore.packages.flatpak.enable {
    # Enable Flatpak service
    services.flatpak.enable = true;

    # Resilience for the nix-flatpak install service.  Pulling 5+ GB of
    # runtimes through Flathub's CDN routinely trips libostree's hardcoded
    # CURLOPT_LOW_SPEED_TIME=60s / CURLOPT_LOW_SPEED_LIMIT=1KB/s curl
    # timeouts on slow-mirror hops, and the install script exits with
    # `set -eu` on first error.  The unit ships with Restart=on-failure
    # RestartSec=60s — but systemd's default StartLimitBurst=5 in a
    # 10s window means a single 60s-spaced retry exhausts the budget,
    # so the unit gives up after one failure.  Bump the burst budget
    # and uncap the start timeout so a slow first run can finish, and
    # subsequent retries actually fire until the libostree partial-pull
    # cache fills in.
    systemd.services.flatpak-managed-install.serviceConfig = {
      TimeoutStartSec = lib.mkForce "infinity";
      RestartSec = lib.mkForce "30s";
    };
    systemd.services.flatpak-managed-install.unitConfig = {
      StartLimitIntervalSec = "30min";
      StartLimitBurst = 20;
    };

    # Flatpak remotes
    services.flatpak.remotes = [
      {
        name = "flathub";
        location = "https://dl.flathub.org/repo/flathub.flatpakrepo";
      }
      # System 's origin for the COSMIC applets below. Declared as the
      # `.flatpakrepo` rather than the bare repo URL so the GPG key travels
      # with it — a bare URL would need `--no-gpg-verify` to add.
      {
        name = "cosmic";
        location = "https://apt.pop-os.org/cosmic/cosmic.flatpakrepo";
      }
    ];

    # Keep the declared Flatpaks current. Neither update mechanism is on by
    # default, so without this nothing ever refreshes them — the version
    # installed is whatever the remote happened to serve the day the app was
    # first declared, forever. Chrome sat two months stale that way.
    #
    # A timer, deliberately, rather than `update.onActivation = true`: the
    # entries here pin no version (only an appId), so "current" is a property
    # of the remote and not of this flake — a rebuild is not what makes it
    # true. Tying updates to activation would add an unbounded download to
    # every `nixos-rebuild switch` (Chrome alone is ~150 MB, and a runtime bump
    # ~250 MB) and block the switch on it, for a class of package a rebuild
    # cannot make reproducible anyway.
    services.flatpak.update.auto = {
      enable = true;
      onCalendar = "weekly";
    };

    # Declarative Flatpak packages.
    #
    # DELIVERY POLICY (elegance plan 4.1): an app ships from nixpkgs UNLESS it
    # is a huge source build (Chromium-family browsers, VLC, LibreOffice) or
    # sandbox-hostile/self-updating GUI (VS Code, RustRover) — then Flatpak.
    # Never both: nixpkgs Emacs/Vim/Yakuake replaced the Flatpak copies here.
    services.flatpak.packages = [
      # ── COSMIC applets ─────────────────────────────────────────────────────
      # Declared here to collapse a SECOND Flatpak installation. These two were
      # hand-installed into the per-user scope (~/.local/share/flatpak), which
      # brought its own `cosmic` remote along and left flathub configured
      # twice — so every unqualified `flatpak` command became ambiguous
      # ("Remote 'flathub' found in multiple installations"). The user scope
      # held these two apps and 2.4 GB; everything else, all 32 apps, was
      # already system-wide and declarative.
      #
      # System Flatpaks export into /var/lib/flatpak/exports/share, which is on
      # XDG_DATA_DIRS, so the COSMIC panel still discovers them from here.
      {
        appId = "io.github.cosmic_utils.cosmic-ext-applet-clipboard-manager";
        origin = "cosmic";
      }
      {
        appId = "io.github.cosmic_utils.minimon-applet";
        origin = "cosmic";
      }

      # ── Browsers ───────────────────────────────────────────────────────────
      # { appId = "app.zen_browser.zen";               origin = "flathub"; }
      {
        appId = "com.google.Chrome";
        origin = "flathub";
      }
      {
        appId = "com.microsoft.Edge";
        origin = "flathub";
      }
      # org.mozilla.firefox → nixpkgs: `programs.firefox` in browsers.nix
      {
        appId = "com.opera.Opera";
        origin = "flathub";
      }
      {
        appId = "com.brave.Browser";
        origin = "flathub";
      }
      # { appId = "io.gitlab.librewolf-community";      origin = "flathub"; }

      # ── Communication ──────────────────────────────────────────────────────
      {
        appId = "com.discordapp.Discord";
        origin = "flathub";
      }
      {
        appId = "im.riot.Riot";
        origin = "flathub";
      } # Element
      {
        appId = "io.wavebox.Wavebox";
        origin = "flathub";
      }
      {
        appId = "com.slack.Slack";
        origin = "flathub";
      }

      # ── Phone connectivity ─────────────────────────────────────────────────
      # Both come from the `cosmic` remote, and they are NOT two builds of the
      # same thing -- their sandbox permissions say so. Connected has no
      # network access at all (`shared=ipc`) and reads
      # `xdg-cache/kdeconnect.daemon:ro`, i.e. it is a front-end rendering
      # whatever KDE Connect daemon already runs on the HOST -- here nixpkgs'
      # kdePackages.kdeconnect-kde, from modules/desktops/plasma.nix. hepp3n's
      # app carries `shared=network` plus its own `xdg-config/kdeconnect`, so
      # it IS a second, self-contained daemon.
      #
      # That makes the pair a deliberate overlap rather than an oversight, and
      # fixes which one loses if they fight: two daemons cannot both hold the
      # protocol's 1714-1764 range, and a sandboxed one writes its cache under
      # ~/.var/app/ where Connected cannot read it. Keep the host daemon and
      # drop this entry -- never the reverse.
      #
      # The GNOME module installs GSConnect and enables `programs.kdeconnect`, opening
      # 1714-1764/tcp+udp for the protocol across sessions. Without that module,
      # this bare package pair still needs those ports opened separately.
      {
        appId = "io.github.nwxnw.cosmic-ext-connected";
        origin = "cosmic";
      } # Connected -- COSMIC phone applet, 102.3 MB installed
      {
        appId = "io.github.hepp3n.kdeconnect";
        origin = "cosmic";
      } # KDE Connect for COSMIC -- 142.9 MB installed

      # ── Networking / Internet ──────────────────────────────────────────────
      {
        appId = "de.haeckerfelix.Fragments";
        origin = "flathub";
      } # Rust BitTorrent client (GTK4/libadwaita)

      # ── Security & Remote ──────────────────────────────────────────────────
      # Bitwarden moved to the nixpkgs package (modules/packages/security.nix)
      # on 2026-09-15. Same 2026.8.0 — the move is about the credential path,
      # not the version: a Flatpak cannot use the Secret Service for its own
      # store and must go through the Secret portal's encrypted-file backend,
      # whose master key is destroyed by any login-keyring re-key. The full
      # reasoning, and why the polkit action must NOT be declared twice, is in
      # the Password Managers comment in security.nix.
      #
      # `services.flatpak.uninstallUnmanaged` is not set here, so dropping this
      # entry does NOT remove the installed app — run
      # `flatpak uninstall com.bitwarden.desktop` by hand. Its data under
      # ~/.var/app/com.bitwarden.desktop/ survives even that.
      # { appId = "com.bitwarden.desktop";      origin = "flathub"; }  # DISABLED — using pkgs.bitwarden-desktop instead
      {
        appId = "com.rustdesk.RustDesk";
        origin = "flathub";
      }

      # ── Development ────────────────────────────────────────────────────────
      {
        appId = "com.jetbrains.RustRover";
        origin = "flathub";
      }
      {
        appId = "com.visualstudio.code";
        origin = "flathub";
      }
      # VSCodium is ALSO installed from nixpkgs (vscodium-fhs, editors.nix) —
      # the one deliberate exception to "never both" above, by user request.
      # Separate state from that copy; see the note there.
      {
        appId = "com.vscodium.codium";
        origin = "flathub";
      }
      # { appId = "dev.zed.Zed";                       origin = "flathub"; }  # DISABLED — using pkgs.zed-editor instead
      {
        appId = "io.github.shiftey.Desktop";
        origin = "flathub";
      } # GitHub Desktop
      # org.gnu.emacs / org.vim.Vim removed — nixpkgs emacs-pgtk and
      # vim/neovim are the single delivery (policy above).

      # ── System & Utilities ─────────────────────────────────────────────────
      {
        appId = "com.daidouji.oneko";
        origin = "flathub";
      } # Desktop cat
      {
        appId = "com.github.tchx84.Flatseal";
        origin = "flathub";
      }
      {
        appId = "io.github.dvlv.boxbuddyrs";
        origin = "flathub";
      } # BoxBuddy
      {
        appId = "io.github.prateekmedia.appimagepool";
        origin = "flathub";
      }
      {
        appId = "it.mijorus.gearlever";
        origin = "flathub";
      }
      {
        appId = "org.adishatz.Screenshot";
        origin = "flathub";
      }
      {
        appId = "org.flameshot.Flameshot";
        origin = "flathub";
      }
      {
        appId = "org.gnome.baobab";
        origin = "flathub";
      } # Disk Usage Analyzer

      # ── Multimedia ─────────────────────────────────────────────────────────
      {
        appId = "org.gimp.GIMP";
        origin = "flathub";
      }
      {
        appId = "org.inkscape.Inkscape";
        origin = "flathub";
      }
      {
        appId = "org.videolan.VLC";
        origin = "flathub";
      }

      # ── Office ─────────────────────────────────────────────────────────────
      {
        appId = "org.libreoffice.LibreOffice";
        origin = "flathub";
      }
      {
        appId = "org.onlyoffice.desktopeditors";
        origin = "flathub";
      }

      # ── Knowledge & Communication ──────────────────────────────────────────
      # com.affine.AFFiNE — not on Flathub; use web app or check affine.pro for alternative install
      {
        appId = "io.appflowy.AppFlowy";
        origin = "flathub";
      }
      {
        appId = "com.tutanota.Tutanota";
        origin = "flathub";
      }

      # ── Terminals ──────────────────────────────────────────────────────────
      {
        appId = "app.devsuite.Ptyxis";
        origin = "flathub";
      } # Ptyxis terminal (GSettings schema org.gnome.Ptyxis — themed via shared host dconf, org/gnome/Ptyxis/Profiles/steelbore)

      # ── Productivity ───────────────────────────────────────────────────────
      {
        appId = "io.github.Qalculate";
        origin = "flathub";
      }
      # org.kde.yakuake removed — kdePackages.yakuake (nixpkgs) is the single
      # delivery; it inherits the generated Konsole Steelbore profile.

      # ── AI ─────────────────────────────────────────────────────────────────
      # Alpaca — GTK4/libadwaita GUI client for Ollama (GPL-3.0-or-later).
      # Re-enabled now that the Ollama service is back on (hosts/common.nix,
      # `steelbore.services.ollama.enable`); the old "DISABLED with Ollama"
      # note predated that. Flatpak rather than nixpkgs per the delivery
      # policy above — it is a sandbox-friendly GTK app that Flathub ships
      # ahead of the nixpkgs copy.
      #
      # Alpaca can manage its own bundled Ollama instance, but this host
      # already runs one as a system service on the default 127.0.0.1:11434.
      # Point Alpaca at that (Preferences → Instances → add a remote/local
      # instance at http://127.0.0.1:11434) rather than letting it start a
      # second copy — two servers would compete for the same models and RAM.
      {
        appId = "com.jeffser.Alpaca";
        origin = "flathub";
      }

      # ── Gaming ─────────────────────────────────────────────────────────────
      # LibreQuake — a free-content Quake: BSD-3-Clause assets plus a bundled
      # engine, so it needs no commercial pak files at all. Free data for a
      # commercial engine's format, exactly as freedoom is for Doom.
      #
      # The one game here Flatpak is genuinely the RIGHT channel for. It is in
      # NEITHER channel (checked stable and unstable at v0.09-beta), so this is
      # the delivery policy's fallback case rather than a preference — unlike
      # the parked entries below, which are parked precisely because nixpkgs
      # carries them.
      #
      # Complements modules/packages/games.nix rather than duplicating it, and
      # the distinction is worth keeping straight: that bundle ships Quake
      # ENGINES (ironwail, vkquake) which still need id Software's own pak
      # files under ~/Games/quake. This ships the game — data and engine
      # together — and needs nothing supplied. Both can coexist; they share no
      # data directory.
      #
      # Cost: 141.9 MB down, 276.4 MB installed. No new runtime — it targets
      # org.freedesktop.Platform 25.08, which this host already carries.
      {
        appId = "io.github.lavenderdotpet.LibreQuake";
        origin = "flathub";
      }

      # Gods Deluxe -- a remake of the Bitmap Brothers platformer, engine and
      # data in one package. In NEITHER channel (checked unstable), so this is
      # the delivery policy's fallback case like LibreQuake above -- not a
      # parked entry that nixpkgs already covers, which is why it moved up out
      # of the Retro / Classic block rather than being uncommented in place.
      #
      # Cost: 108.5 MB down, 239.6 MB installed. No new runtime -- it targets
      # org.freedesktop.Platform 25.08, which this host already carries.
      {
        appId = "io.github.jotd666.gods-deluxe";
        origin = "flathub";
      }

      # ── Parked (disabled to reclaim disk; re-enable by uncommenting) ──────
      # ── Gaming ─────────────────────────────────────────────────────────────
      # DISABLED — commented out to reclaim disk space; re-enable to restore
      #
      # Steam now ships from nixpkgs via programs.steam — see
      # steelbore.packages.games.steam in modules/packages/games.nix. Do NOT
      # un-park the Flatpak alongside it: the module supplies udev rules for
      # Steam Controller/Deck hardware and the 32-bit graphics stack that the
      # sandboxed copy cannot, and two Steams would mean two libraries
      # (~/.var/app/com.valvesoftware.Steam vs ~/.local/share/Steam).
      # { appId = "com.heroicgameslauncher.hgl";        origin = "flathub"; }  # Heroic
      # { appId = "com.usebottles.bottles";             origin = "flathub"; }
      # { appId = "com.valvesoftware.Steam";            origin = "flathub"; }
      # { appId = "info.beyondallreason.bar";           origin = "flathub"; }
      # { appId = "net.openra.OpenRA";                  origin = "flathub"; }
      # { appId = "net.wz2100.wz2100";                  origin = "flathub"; }  # Warzone 2100
      # { appId = "org.libretro.RetroArch";             origin = "flathub"; }
      # { appId = "org.openttd.OpenTTD";                origin = "flathub"; }

      # ── Retro / Classic Games ──────────────────────────────────────────────
      # DISABLED — commented out to reclaim disk space; re-enable to restore
      #
      # DOSBox and the ZDoom-family ports now ship from nixpkgs — see
      # modules/packages/games.nix. Do NOT un-park those: the delivery policy
      # above says nixpkgs unless huge-source-build or sandbox-hostile, and all
      # of them substitute from cache.nixos.org. Two copies would also mean two
      # separate data directories (~/.var/app/… vs ~/Games/), which is exactly
      # the confusion the policy exists to prevent. (org.libretro.RetroArch is a
      # different product — a multi-system frontend — and is not duplicated.)
      # { appId = "com.dosbox.DOSBox";                  origin = "flathub"; }
      # { appId = "com.dosbox_x.DOSBox-X";              origin = "flathub"; }
      # { appId = "com.play0ad.zeroad";                 origin = "flathub"; }  # 0 A.D.
      # { appId = "com.remnantsoftheprecursors.ROTP";   origin = "flathub"; }
      # { appId = "eu.jumplink.Learn6502";              origin = "flathub"; }
      # { appId = "io.github.dosbox-staging";           origin = "flathub"; }
      # { appId = "io.github.dman95.SASM";              origin = "flathub"; }  # Assembly IDE
      # { appId = "org.seul.crimson";                   origin = "flathub"; }  # Crimson Fields
      # { appId = "org.zdoom.UZDoom";                   origin = "flathub"; }
      # { appId = "rs.ruffle.Ruffle";                   origin = "flathub"; }
    ]
    ++ artcraftBundles;

    # ── Keyring: Chromium credential backend ────────────────────────────────
    # Same root cause as the Nix-side wrappers in modules/packages/editors.nix:
    # Chromium reads XDG_CURRENT_DESKTOP to pick a credential backend, sees
    # "niri"/"leftwm", maps it to DE_OTHER, and falls back to plaintext storage
    # instead of the Secret Service. These apps' Flathub `cobalt` launchers do
    # read an imperative per-app ~/.var/app/<id>/config/<name>-flags.conf, but
    # that file is mutable user state outside Nix — override the variable the
    # detection actually reads instead, which stays declarative.
    #
    # Scoped to the sandbox, so unlike setting this session-wide it cannot
    # perturb host portal-backend selection or GTK app-menu behaviour. These are
    # all Chromium apps that draw their own chrome, so claiming GNOME inside the
    # sandbox costs nothing. Each already carries `org.freedesktop.secrets=talk`
    # in its Flathub manifest, so no extra bus permission is needed.
    services.flatpak.overrides.settings = lib.mkMerge [
      (lib.recursiveUpdate
        (lib.genAttrs
          [
            "com.google.Chrome"
            "com.microsoft.Edge"
            "com.opera.Opera"
            "com.brave.Browser"
            "com.discordapp.Discord"
            "io.wavebox.Wavebox"
            "com.slack.Slack"
            "com.visualstudio.code"
            "com.vscodium.codium"
            "io.github.shiftey.Desktop"
          ]
          (_: {
            Environment.XDG_CURRENT_DESKTOP = "GNOME";
          })
        )
        # ── Desktop Browser Integration (Plasma & GNOME) ───────────────────────
        # Plasma's FlatpakIntegrator grants org.kde.plasma.browser.integration to
        # the browsers it knows (Chrome among them) and writes their host relay;
        # for Brave, Edge and Opera it does neither. GNOME's
        # gnome-browser-connector has no FlatpakIntegrator at all, so none of the
        # four Flatpak browsers get org.gnome.BrowserConnector.FlatpakIntegrator.
        # users/mj/browser-integration.nix writes the relays and D-Bus integrator.
        (
          lib.recursiveUpdate
            (lib.genAttrs [ "com.brave.Browser" "com.microsoft.Edge" "com.opera.Opera" ] (_: {
              "Session Bus Policy"."org.kde.plasma.browser.integration" = "talk";
            }))
            (
              lib.genAttrs
                [
                  "com.google.Chrome"
                  "com.brave.Browser"
                  "com.microsoft.Edge"
                  "com.opera.Opera"
                ]
                (_: {
                  "Session Bus Policy"."org.gnome.BrowserConnector.FlatpakIntegrator" = "talk";
                })
            )
        )
      )
      # ── Bitwarden desktop_proxy (see the let block) ─────────────────────
      # Every browser gets the proxy's libraries. Brave and Opera also get
      # the client's socket folder: Bitwarden serves a socket inside the
      # Chrome, Chromium, Edge and Firefox Flatpaks only, so for these two
      # users/mj/browser-integration.nix links the proxy's first socket
      # path ($XDG_CACHE_HOME/com.bitwarden.desktop) to this folder.
      (lib.recursiveUpdate
        (lib.genAttrs bitwardenBrowsers (_: {
          Context.filesystems = map (p: "${p}:ro") bitwardenProxyLibs;
        }))
        (
          lib.genAttrs [ "com.brave.Browser" "com.opera.Opera" ] (_: {
            Context.filesystems = map (p: "${p}:ro") bitwardenProxyLibs ++ [
              "~/.cache/com.bitwarden.desktop"
            ];
          })
        )
      )
    ];

    # The proxy must load only from the paths exposed above.
    system.checks = [
      (pkgs.runCommand "bitwarden-proxy-sandbox-libs" { nativeBuildInputs = [ pkgs.patchelf ]; } ''
        for p in $(patchelf --print-interpreter ${bitwardenProxy}) \
                 $(patchelf --print-rpath ${bitwardenProxy} | tr : ' '); do
          case "$p" in
            ${lib.concatMapStringsSep "|" (l: "${l}/*") bitwardenProxyLibs}) ;;
            *) echo "desktop_proxy loads from $p, which the Flatpak browsers cannot see;"
               echo "add it to bitwardenProxyLibs in modules/packages/flatpak.nix"
               exit 1 ;;
          esac
        done
        touch $out
      '')
    ];
  };
}
