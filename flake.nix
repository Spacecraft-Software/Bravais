# SPDX-License-Identifier: GPL-3.0-or-later
{
  description = "Bravais — A Steelbore OS NixOS Distribution";

  inputs = {
    # Core (Stable — 26.11)
    nixpkgs.url = "github:nixos/nixpkgs/nixos-26.11";

    # Home Manager (Stable)
    home-manager = {
      url = "github:nix-community/home-manager/release-26.11";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Core (Unstable — Rolling)
    nixpkgs-unstable.url = "github:nixos/nixpkgs/nixos-unstable";

    # Home Manager (Unstable)
    home-manager-unstable = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs-unstable";
    };

    # Sonora — music streaming client, from upstream's own flake (its README,
    # "Nix"); `stable` is the latest release. Compiled here: upstream's binary
    # cache is deliberately not trusted, since Nix cannot limit a signing key to
    # one package. No `follows`, so an ordinary nixpkgs bump does not recompile
    # it; a new Sonora release does.
    sonora.url = "github:sonorahq/sonora/stable";

    # Declarative Flatpak management
    nix-flatpak.url = "github:gmodena/nix-flatpak";

    # Gitway — Spacecraft Software's SSH transport for Git (tracks main)
    gitway.url = "github:Spacecraft-Software/Gitway";
    gitway.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Gantry — Spacecraft Software's greetd greeter (replaces tuigreet, tracks main)
    gantry.url = "github:Spacecraft-Software/Gantry";
    gantry.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Branding — the current Steelbore OS marks, the umbrella's single source
    # for them. Non-flake: pkgs/steelbore-branding (emblem) and
    # pkgs/steelbore-ksplash (emblem + wordmark) read the SVGs, threaded to
    # them as `brandingSrc`. A new logo arrives by `nix flake update branding`.
    branding.url = "github:Spacecraft-Software/Branding";
    branding.flake = false;

    # rqbit — the BitTorrent client's Tauri desktop app, built from source
    # (pkgs/rqbit-desktop; nixpkgs ships only the CLI). Non-flake, pinned to a
    # release tag so `nix flake update` leaves it alone: a new release is a
    # one-word edit of the tag here, then `nix flake update rqbit`.
    rqbit.url = "github:ikatson/rqbit/v9.1.0";
    rqbit.flake = false;

    # AdGuard CLI — AdGuard's ad blocker as a local filtering proxy
    # (pkgs/adguard-cli). Closed source: the repo holds only releases, so the
    # input is the static x86-64 release tarball itself. Its version is read
    # from this URL (pkgs/default.nix): a new release is an edit of both
    # version numbers here, then `nix flake update adguard-cli`.
    adguard-cli.url = "https://github.com/AdguardTeam/AdGuardCLI/releases/download/v1.5.2/adguard-cli-1.5.2-linux-x86_64.tar.gz";
    adguard-cli.flake = false;

    # AdGuard UI — GTK 4 / libadwaita front end for AdGuard CLI, built from
    # source (pkgs/adguard-ui). Pinned to a release tag so `nix flake update`
    # leaves it alone: a new release is an edit of the tag, then
    # `nix flake update adguard-ui`.
    adguard-ui.url = "github:dominik-najberg/AdGuard-UI-Linux/v1.15.0";
    adguard-ui.flake = false;

    # PaperWM — GNOME's tiler (pkgs/paperwm), built from its GitHub release:
    # extensions.gnome.org, and so nixpkgs, still stops at GNOME 50, and
    # 26.11 ships GNOME 51. Non-flake (upstream's flake pulls a forked
    # nixpkgs for its test VM), pinned to a release tag: a new release is an
    # edit of the tag, then `nix flake update paperwm`.
    paperwm.url = "github:paperwm/PaperWM/v51.0.0";
    paperwm.flake = false;

    # Resource Monitor — the cpu/ram figures on GNOME's bar
    # (pkgs/gnome-resource-monitor). Its GNOME 51 release is only on GitHub,
    # so the input is that release's zip; the release number in the URL is
    # its version (pkgs/default.nix). A new release is an edit of both
    # numbers, then `nix flake update resource-monitor`.
    resource-monitor.url = "https://github.com/Ory0n/Resource_Monitor/releases/download/30/Resource_Monitor%40Ory0n.zip";
    resource-monitor.flake = false;

    # Escape Pod — side-button shortcuts below the compositor, replacing xremap.
    escapepod.url = "github:Spacecraft-Software/Escapepod";
    escapepod.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Adit — Spacecraft Software's universal SSH_ASKPASS helper (GUI/TUI/keyring).
    # Replaces ksshaskpass as the askpass backend for gitway-add under Niri and
    # other non-KDE sessions. Currently in PRD stage (no flake.nix yet).
    # To activate once it ships:
    #   1. Uncomment the two lines below.
    #   2. Add `adit` to the outputs arg list and to specialArgs / extraSpecialArgs
    #      (same pattern as gitway per CONSTRAINTS.md #7).
    #   3. Import adit.nixosModules.default in mkBravais and set
    #      programs.ssh.askPassword = "${adit.packages.${system}.default}/bin/adit"
    #      in modules/core/security.nix (replacing the ksshaskpass references).
    # adit.url = "github:Spacecraft-Software/Adit";
    # adit.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Kimi Code CLI — disabled. Re-enable by uncommenting these two lines,
    # restoring `kimi-cli` to the outputs arg list, specialArgs, and
    # extraSpecialArgs, and un-commenting the package line in modules/packages/ai.nix.
    # kimi-cli.url = "github:MoonshotAI/kimi-cli";
    # kimi-cli.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Construct — Spacecraft Software agent skill catalogue (tracks main).
    # Provides homeManagerModules.default, which renders the skill tree into
    # ~/.agents/skills/ and gives each agent harness either a real directory
    # of per-skill links or nothing (agentPaths modes, CONSTRAINTS.md #41).
    construct.url = "github:Spacecraft-Software/Construct";
    construct.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Spacecraft-Software/Theme — the palette family rendered into every
    # platform's native theme format (VS Code, Zed, Lapce, GTK, KDE, Starship,
    # Nushell, …) by its generator from the SAME steelbore.toml construct
    # ships. Not a flake: it is a static tree consumed by path through
    # lib/theme-assets.nix. Bump it together with construct.
    theme.url = "github:Spacecraft-Software/Theme";
    theme.flake = false;

    # rapg — local-first secret manager for the AI-agent era.
    # Wrapper flake lives at flakes/rapg/flake.nix (upstream has no flake).
    # Populate hashes in flakes/rapg/flake.nix before first build.
    rapg.url = "path:./flakes/rapg";
    rapg.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # nil — Nix language server (Rust). Fork by UnbreakableMJ; flake outputs
    # are identical to upstream oxalica/nil. Installed system-wide via
    # modules/packages/development.nix and used in the devShell below.
    nil.url = "github:UnbreakableMJ/nil";
    nil.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # mcp-servers — `mcpctl`, which generates each MCP host's config from that
    # repo's mcp.toml and deploys it. A git input rather than a `path:` input:
    # a path input is content-addressed and drifts its NAR hash on every source
    # edit (constraint #10, the reason the five local Rust-app path inputs were
    # dropped). A git input is pinned to a rev instead, so the tree can change
    # freely and only `nix flake update mcp-servers` moves it.
    #
    # `github:` rather than `git+file:///spacecraft-software/mcp-servers`. The
    # local URL resolved on this machine and NOWHERE else: a GitHub runner has
    # no such directory, so `nix flake check` failed with `Git repository
    # "/spacecraft-software/mcp-servers" does not exist` and the flake could not
    # be evaluated by CI, by a fresh clone, or by the Copilot coding agent —
    # which is the whole audience .github/skills/ is vendored for. An input
    # reachable from exactly one filesystem is not a dependency, it is a local
    # detail leaking into a published lock file.
    #
    # Consequence: `github:` sees PUSHED content only — one step further than
    # the committed-only rule this replaced. An mcpctl change must be committed
    # AND pushed before `nix flake update mcp-servers` can pick it up.
    mcp-servers.url = "github:Spacecraft-Software/mcp-servers";
    mcp-servers.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # vacuum — disk-space recovery CLI + TUI, first-party, developed at
    # /spacecraft-software/vacuum. `github:` for exactly the reasons spelled
    # out for mcp-servers above, including the same consequence: a vacuum
    # change must be committed AND pushed before `nix flake update vacuum`
    # can see it. (Capital V — the repo is Spacecraft-Software/Vacuum.)
    #
    # Supplies the binary only. The configuration is already declarative and
    # user-owned: users/mj/apps.nix writes ~/.config/vacuum/config.toml.
    # Vacuum's own `nixosModules.default` (programs.vacuum.enable) is
    # deliberately NOT imported — its entire body is
    # `environment.systemPackages`, which would put the binary in the system
    # profile while the `roots = ["~", …]` that bound its deletions stayed in
    # one user's $HOME. Binary and root-list belong in the same module.
    vacuum.url = "github:Spacecraft-Software/Vacuum";
    vacuum.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # engram — shared verbatim chat memory (CLI + MCP server + HTTP API),
    # first-party, developed at /spacecraft-software/engram. Same `github:`
    # rule and same push-before-update consequence as vacuum and mcp-servers.
    #
    # Load-bearing beyond "a tool on PATH": mcp-servers/mcp.toml registers this
    # server as `command = "engram"` — resolved by BARE NAME on PATH — so
    # whatever this input puts in the user profile is literally what every MCP
    # host spawns. Before this it was a `cargo install` build from an
    # uncommitted working tree.
    engram.url = "github:Spacecraft-Software/Engram";
    engram.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # rendezvous — single-instance mpv launcher beside umpv (shares umpv's
    # socket), first-party, developed at /spacecraft-software/rendezvous.
    # Pinned to a RELEASE TAG, never main (maintainer decision 2026-12-26):
    # `nix flake update` must not pull unreleased Rendezvous code, which
    # would still report the last release's version. Move the tag here after
    # each Rendezvous release. Threaded via specialArgs AND extraSpecialArgs (constraint #7, never an
    # overlay); users/mj/default-apps.nix hands it to the `rendezvous` /
    # `rendezvous-audio` catalog entries in lib/default-apps.nix as
    # `pkgs.rendezvous`. modules/packages/multimedia.nix installs it whether
    # or not one of those is selected, and both are the defaults.
    rendezvous.url = "github:Spacecraft-Software/Rendezvous/v0.3.1";
    rendezvous.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # pathfinder — a jq 1.8.1-compatible jq in safe Rust with its own engine
    # (since 0.2.0; no jaq at run time), first-party, developed at
    # /spacecraft-software/pathfinder. Same `github:` rule as engram and vacuum.
    # Follows the stable nixpkgs: it only builds with it.
    pathfinder.url = "github:Spacecraft-Software/Pathfinder";
    pathfinder.inputs.nixpkgs.follows = "nixpkgs";

    # Fairing — Spacecraft Software's Rust boot splash (replaces Plymouth,
    # tracks main). A Fairing change must be pushed before
    # `nix flake update fairing` can see it, as for engram and vacuum.
    #
    # `git+https:`, NOT `github:`. Fairing marks flake.nix, flake.lock and
    # packaging/ `export-ignore` (they stay out of its reproducible release
    # archive), and a `github:` input is GitHub's tarball, which honours
    # export-ignore: the lock fails with "flake.nix does not exist". A git
    # fetch takes the tree as committed.
    #
    # Its nixosModules.default builds the flake's tree with the SYSTEM's own
    # pkgs, so the follows below only spares the lock a third nixpkgs; it does
    # not choose the toolchain. Toggled by steelbore.boot.splash.provider
    # (modules/theme/boot-splash.nix).
    fairing.url = "git+https://github.com/Spacecraft-Software/Fairing?ref=main";
    fairing.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # Calinator — a terminal calendar (Rust) with two-way Google, Outlook,
    # iCloud and CalDAV sync; the eww bars open it from the clock
    # (users/mj/eww.nix, modules/desktops/leftwm.nix). Third-party, MIT, not
    # in nixpkgs; its own flake is the packaging upstream maintains. Tracks
    # main, bumped by `nix flake update` like every other input.
    calinator.url = "github:smanookian/calinator";
    calinator.inputs.nixpkgs.follows = "nixpkgs-unstable";

    # ratspace — a terminal-first Wayland desktop (Rust), our fork of
    # orhun/ratspace, packaged as third-party software (MIT OR Apache-2.0).
    # Pinned to a commit: move it here to update. It needs Rust 1.101, newer
    # than either channel, so it keeps its own fenix toolchain. It follows the
    # stable nixpkgs so its graphics libraries match the host's drivers.
    ratspace.url = "github:Spacecraft-Software/ratspace/d8a62c6c9f464114a1bc768957b9fa317350162e";
    ratspace.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      home-manager,
      nixpkgs-unstable,
      home-manager-unstable,
      nix-flatpak,
      sonora,
      gitway,
      gantry,
      branding,
      adguard-cli,
      adguard-ui,
      rqbit,
      paperwm,
      resource-monitor,
      escapepod,
      construct,
      theme,
      rapg,
      nil,
      mcp-servers,
      vacuum,
      engram,
      rendezvous,
      pathfinder,
      fairing,
      calinator,
      ratspace,
      ...
    }@inputs:
    let
      system = "x86_64-linux";

      # nil — Nix language server. Overridden to disable tests due to upstream
      # Nix builtins documentation updates breaking tests, and to replace
      # upstream's own `CFG_DEFAULT_FORMATTER = lib.getExe nixfmt-rfc-style;`
      # (oxalica/nil flake.nix, built from *its own* unoverlaid nixpkgs input)
      # with canonical nixfmt. That line forces the deprecated alias the
      # moment nil's derivation is instantiated — evaluating ANY nixosConfig
      # that installs nil (dry-build, switch, flake check) always printed
      # "nixfmt-rfc-style is now the same as pkgs.nixfmt which should be used
      # instead.", regardless of the nixfmt-rfc-style overlay in
      # modules/core/nix.nix (that overlay only covers our own pkgs
      # instantiation, not nil's separate one). Overriding the attribute here
      # replaces the lazy thunk before it's ever forced, so the original
      # nixfmt-rfc-style reference is dead code and the warning never fires.
      nil = inputs.nil // {
        packages = builtins.mapAttrs (
          sys: pkgs:
          pkgs
          // (builtins.mapAttrs (
            name: pkg:
            if name == "default" || name == "nil" then
              pkg.overrideAttrs (oldAttrs: {
                doCheck = false;
                CFG_DEFAULT_FORMATTER = "${nixpkgs.legacyPackages.${sys}.nixfmt}/bin/nixfmt";
              })
            else
              pkg
          ) pkgs)
        ) inputs.nil.packages;
      };

      # ── Steelbore palette family (Standard §11) ───────────────────────────
      # §11 is a family of seven adoptable palettes, not one palette. Values
      # are read, never retyped (§11.4) — straight from the canonical TOML
      # shipped by the `construct` input, so an upstream palette fix lands
      # with `nix flake update construct`.
      #
      # The active theme is NOT set here — it lives in ./theme.nix so the one
      # word that re-themes the machine is not buried in build machinery.
      # Local themes live in ./themes/<slug>.nix and may shadow a registered
      # palette of the same name.
      defaultPalette = (import ./theme.nix).active;

      # ./themes/*.nix -> { <slug> = <definition>; }. The directory is optional.
      localThemes =
        let
          dir = ./themes;
          entries = if builtins.pathExists dir then builtins.readDir dir else { };
          isTheme = name: type: type == "regular" && nixpkgs.lib.hasSuffix ".nix" name;
          slugOf = name: builtins.substring 0 (builtins.stringLength name - 4) name;
        in
        builtins.listToAttrs (
          map (name: {
            name = slugOf name;
            value = import (dir + "/${name}");
          }) (builtins.attrNames (nixpkgs.lib.filterAttrs isTheme entries))
        );

      mkPalette =
        slug:
        import ./lib/palette.nix {
          tomlFile = "${construct}/steelbore-color-palette/assets/steelbore.toml";
          inherit slug localThemes;
        };

      # Every selectable theme — the registered palettes and their
      # high-contrast siblings plus every local one. Drives both the per-theme
      # nixosConfigurations and the registry the `theme` command reads.
      allThemes = (mkPalette defaultPalette).meta.family;

      # The Theme repository's generated files for one slug (null-valued for a
      # local theme, which only the role-token path can render).
      mkAssets =
        slug:
        import ./lib/theme-assets.nix {
          themeRoot = theme;
          inherit slug localThemes;
        };

      # ── Theme registry ───────────────────────────────────────────────────
      # Every theme, resolved, as JSON. Two consumers, one definition: the
      # `theme` command reads it via `nix build .#theme-registry` (it
      # evaluates only the palette library, never a system config, so
      # `theme list` is instant where walking nixosConfigurations would take
      # a minute per theme), and modules/theme/declaration.nix installs it at
      # /etc/steelbore/themes.json as the Standard §11.6.4 advisory registry.
      #
      #   nix build --no-link --print-out-paths .#theme-registry
      themeRegistry =
        let
          rp = nixpkgs.legacyPackages.${system};
          basePalette = mkPalette defaultPalette;
          roles = [
            "background"
            "surface"
            "surfaceAlt"
            "foreground"
            "accent"
            "structure"
            "success"
            "error"
            "warning"
            "info"
            "focus"
            "border"
          ];
          entry =
            slug:
            let
              p = mkPalette slug;
            in
            {
              inherit slug;
              source = if localThemes ? ${slug} then "local" else "construct";
              active = slug == defaultPalette;
              hasSurfaceClass = p.meta.hasSurfaceClass;
              # §11.6.2 — canvas polarity and the light/dark counterpart, so a
              # consumer can answer a platform color-scheme preference without
              # reading steelbore.toml itself.
              inherit (p.meta) polarity pair;
              # Hex for display, rgb for truecolor swatches — Nushell's
              # `ansi` builtin takes named colors, not arbitrary hex.
              colors = builtins.listToAttrs (
                map (r: {
                  name = r;
                  value = {
                    hex = p.${r};
                    rgb = p.convert.rgbTriple p.${r};
                    x256 = p.convert.x256.${r};
                  };
                }) roles
              );
            };
        in
        rp.writeText "steelbore-theme-registry.json" (
          builtins.toJSON {
            active = defaultPalette;
            # The pair actually in force, so a reader does not have to look the
            # active slug back up in `themes` to find its counterpart.
            dark = if basePalette.meta.polarity == "dark" then defaultPalette else basePalette.meta.pair;
            light = if basePalette.meta.polarity == "light" then defaultPalette else basePalette.meta.pair;
            standard = "11.6";
            themes = map entry allThemes;
          }
        );

      # ── Default applications ──────────────────────────────────────────────
      # Which program handles what. Same shape as the palette family above and
      # for the same reason: the active choice lives in ./default-apps.nix so
      # the one word that changes your editor is not buried in build
      # machinery, and no consumer ever names an application.
      #
      # Drop-ins live in ./apps/<slug>.nix and may shadow a built-in entry —
      # that is the whole integration cost of an app nixpkgs does not have.
      defaultApps = import ./default-apps.nix;

      # ./apps/*.nix -> { <slug> = <definition>; }. The directory is optional.
      localApps =
        let
          dir = ./apps;
          entries = if builtins.pathExists dir then builtins.readDir dir else { };
          isApp = name: type: type == "regular" && nixpkgs.lib.hasSuffix ".nix" name;
          slugOf = name: builtins.substring 0 (builtins.stringLength name - 4) name;
        in
        builtins.listToAttrs (
          map (name: {
            name = slugOf name;
            value = import (dir + "/${name}");
          }) (builtins.attrNames (nixpkgs.lib.filterAttrs isApp entries))
        );

      steelboreApps = import ./lib/default-apps.nix {
        selection = defaultApps;
        inherit localApps;
      };

      # Primary (single) user of every machine — stated once (elegance plan
      # 3.4) and threaded via specialArgs/extraSpecialArgs. The users/mj/
      # directory name is a stable path, not a duplicate of this fact.
      primaryUser = "mj";

      # The operating system's identity — Steelbore OS, Bravais edition —
      # stated once in lib/identity.nix and threaded like primaryUser. Every
      # surface that names the OS reads it from here (PLAN.md, M0).
      steelboreIdentity = import ./lib/identity.nix;

      # ── Agent skill tree ──────────────────────────────────────────────────
      # THE skill tree, built exactly once and used in two places: the
      # `packages.skills` output below, and `spacecraft.construct.package` in
      # users/mj/home.nix. Both must be the SAME derivation, which is why this
      # is bound here rather than left to the module's default.
      #
      # The reason is not tidiness. `construct` pins its own nixpkgs, this
      # flake overrides it with `follows`, and Home Manager runs under
      # `useGlobalPkgs` with the overlays from modules/core/nix.nix — three
      # nixpkgs instantiations, hence three different store paths for a
      # byte-identical tree. Let the module build its own and the pointer drift
      # probe in `rebuild` would compare two of them and report drift forever.
      # Handing one derivation to both sides makes the comparison exact.
      #
      # A plain instantiation is correct here: mkSkills only needs
      # `runCommandLocal`, so none of the overlays are relevant to its output.
      constructSkills = construct.lib.mkSkills {
        pkgs = nixpkgs.legacyPackages.${system};
      };

      # ── Dev tooling pkgs ──────────────────────────────────────────────────
      # A nixpkgs instance with the nixfmt-rfc-style alias suppressed, used by
      # the flake formatter and devShell below. The alias fires a
      # `warnOnInstantiate` during any access; the overlay replaces it with a
      # direct pointer so the warning never fires from devShell / formatter
      # evaluation.
      devPkgs = nixpkgs.legacyPackages.${system}.extend (
        _final: prev: {
          nixfmt-rfc-style = prev.nixfmt;
        }
      );

      # ── Android SDK ───────────────────────────────────────────────────────
      # A separate nixpkgs instance, not `devPkgs`: androidenv refuses to build
      # unless `android_sdk.accept_license` is set, and that is a *pkgs config*
      # flag. `nixpkgs.config.android_sdk.accept_license` in
      # modules/hardware/android.nix covers the SYSTEM instance only — a flake
      # output instantiates its own nixpkgs and inherits nothing from a NixOS
      # module, so it has to be set again here. Neither setting covers the
      # other; both are required.
      androidPkgs = import nixpkgs {
        inherit system;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };

      # Versions are stated here rather than defaulted, because androidenv
      # resolves them against a pinned repo.json and fails on anything absent.
      # Measured against this nixpkgs (26.11): platform API levels 27-36 exist
      # and 37 does NOT, despite repo.json's `latest.platforms = 37.2` — that
      # field is a package revision, not an API level. Verify before bumping:
      #   nix eval --raw .#nixosConfigurations.steelbore-thinkpad.pkgs.path
      #   then read pkgs/development/mobile/androidenv/repo.json
      androidComposition = androidPkgs.androidenv.composeAndroidPackages {
        platformVersions = [
          "35"
          "36"
        ];
        buildToolsVersions = [ "37.0.0" ];
        # All three default to false and are left off deliberately: the NDK is
        # only needed for native code, and the emulator plus system images add
        # several GB for a machine that has a real handset on USB (see
        # steelbore.hardware.android). Turn them on per project instead.
        includeNDK = false;
        includeEmulator = false;
        includeSystemImages = false;
      };

      androidSdk = androidComposition.androidsdk;
      androidSdkRoot = "${androidSdk}/libexec/android-sdk";

      # ── Channel selector ──────────────────────────────────────────────────
      # Maps a channel name to the correct nixpkgs and home-manager input.
      channels = {
        stable = {
          pkgs = nixpkgs;
          hm = home-manager;
        };
        unstable = {
          pkgs = nixpkgs-unstable;
          hm = home-manager-unstable;
        };
      };

      # ── Machines ───────────────────────────────────────────────────────────
      # One entry per physical machine. Each path is a host module that imports
      # ./hosts/common.nix + its own ./hardware.nix and pins the machine's
      # hostname + steelbore.hardware.* + steelbore.platform.x86_64.marchLevel.
      # Adding a new machine = drop a hosts/<machine>/ dir here + two output
      # lines below.
      hosts = {
        thinkpad = ./hosts/thinkpad; # Intel i7-8665U (Whiskey Lake) — x86-64-v3
      };

      # ── mkBravais ────────────────────────────────────────────────────────
      # Build a Bravais NixOS configuration for a given machine and channel.
      # The x86-64 march level is pinned inside each machine's host config
      # (steelbore.platform.x86_64.marchLevel), not here.
      #
      # Usage:  nixos-rebuild switch --flake .#steelbore-thinkpad
      #         nixos-rebuild switch --flake .#steelbore-thinkpad-unstable
      #
      #   host    — a machine path from `hosts` above
      #   channel — "stable" (26.11) or "unstable" (rolling)
      #   palette — a Steelbore palette slug (see `defaultPalette` above).
      #             Per-machine override; the family default covers every
      #             machine that does not ask for something else.
      mkBravais =
        {
          host,
          channel ? "stable",
          palette ? defaultPalette,
        }:
        let
          ch = channels.${channel};
          steelborePalette = mkPalette palette;
          themeAssets = mkAssets palette;
          # Always-unstable nixpkgs instantiation, threaded into modules
          # via specialArgs. Used for claude-code so even stable variants
          # ship the latest claude-code from nixpkgs-unstable instead of
          # the (often older) channel-stable build. Re-instantiated with
          # config so unfree licenses (claude-code is unfree) are accepted
          # — `nixpkgs.config.allowUnfree` only covers the channel pkgs,
          # not this separate evaluation.
          unstablePkgs = import nixpkgs-unstable {
            inherit system;
            config.allowUnfree = true;
            overlays = [
              (_final: prev: {
                nixfmt-rfc-style = prev.nixfmt;
              })
            ];
          };
        in
        ch.pkgs.lib.nixosSystem {
          inherit system;
          specialArgs = {
            inherit
              steelborePalette
              themeAssets
              themeRegistry
              steelboreApps
              primaryUser
              steelboreIdentity
              gitway
              escapepod
              construct
              rapg
              unstablePkgs
              nil
              mcp-servers
              pathfinder
              calinator
              ratspace
              sonora
              rendezvous
              ;
            brandingSrc = branding;
            paperwmSrc = paperwm;
            resourceMonitorSrc = resource-monitor;
            adguardSrc = {
              cli = adguard-cli;
              ui = adguard-ui;
            };
            rqbitSrc = rqbit;
          };
          modules = [
            # External modules
            ch.hm.nixosModules.home-manager
            nix-flatpak.nixosModules.nix-flatpak
            gitway.nixosModules.default
            gantry.nixosModules.default
            fairing.nixosModules.default

            # Bravais modules
            host
            ./modules/core
            ./modules/theme
            ./modules/hardware
            ./modules/platform
            ./modules/desktops
            ./modules/login
            ./modules/services
            ./modules/compat
            ./modules/packages

            # System user account (mj) — single source of truth. Home Manager
            # session config lives in users/mj/home.nix (wired below).
            ./users/mj/default.nix

            # Home Manager integration (march level is pinned per-machine in
            # the host config, not here).
            {
              home-manager.useGlobalPkgs = true;
              home-manager.useUserPackages = true;
              home-manager.backupFileExtension = "backup";
              home-manager.extraSpecialArgs = {
                inherit
                  steelborePalette
                  themeAssets
                  steelboreApps
                  primaryUser
                  steelboreIdentity
                  gitway
                  escapepod
                  construct
                  constructSkills
                  rapg
                  unstablePkgs
                  nil
                  mcp-servers
                  vacuum
                  engram
                  pathfinder
                  calinator
                  rendezvous
                  ;
                brandingSrc = branding;
                paperwmSrc = paperwm;
                resourceMonitorSrc = resource-monitor;
              };
              home-manager.users.${primaryUser} = import ./users/mj/home.nix;
            }
          ];
        };

    in
    {
      nixosConfigurations = {
        # ── ThinkPad (Intel i7-8665U — x86-64-v3, pinned in hosts/thinkpad) ──
        steelbore-thinkpad = mkBravais { host = hosts.thinkpad; };
        steelbore-thinkpad-unstable = mkBravais {
          host = hosts.thinkpad;
          channel = "unstable";
        };

        # Convenience alias: bare `.#bravais` → the stable ThinkPad build.
        # Points at the attribute rather than calling mkBravais again: an
        # identical second call is a full duplicate evaluation, and
        # `nix flake check` walks every nixosConfigurations entry.
        bravais = self.nixosConfigurations.steelbore-thinkpad;
      };

      # ── Per-theme systems (`theme try`) ───────────────────────────────────
      # A buildable system per selectable theme, so any theme can be applied
      # without editing theme.nix.
      #
      # Deliberately NOT in `nixosConfigurations`: `nix flake check` force-
      # evaluates every entry there, and a full system costs ~1.9 GB for the
      # first plus ~1.3 GB for each additional one held in the same evaluator.
      # Fifteen variants needed ~23 GB and were OOM-killed on this 31 GB
      # machine. As a non-standard output these stay lazy — `nix flake check`
      # skips them with a warning, and you pay only for the theme you build.
      #
      #   theme try tokyonight
      #   nix build .#themeSystems.x86_64-linux.tokyonight
      themeSystems.${system} = builtins.listToAttrs (
        map (slug: {
          name = slug;
          value =
            (mkBravais {
              host = hosts.thinkpad;
              palette = slug;
            }).config.system.build.toplevel;
        }) allThemes
      );

      # ── In-tree packages (elegance plan 3.2) ─────────────────────────────
      # Same index the modules consume (pkgs/default.nix), exposed so each
      # vendored/first-party package can be built and tested standalone:
      #   nix build .#claude-desktop
      # Instantiated with allowUnfree (claude-desktop and chrome-remote-
      # desktop are unfree; legacyPackages carries no config).
      packages.${system} =
        (import ./pkgs {
          pkgs = import nixpkgs {
            inherit system;
            config.allowUnfree = true;
          };
          inherit branding rqbit paperwm;
          resource-monitor = resource-monitor;
          steelboreToml = (mkPalette defaultPalette).tomlFile;
          adguard = {
            cli = adguard-cli;
            ui = adguard-ui;
          };
        })
        // {
          # ── Theme registry ─────────────────────────────────────────────────
          # Defined in the outer `let` because modules/theme/declaration.nix
          # installs the same derivation at /etc/steelbore/themes.json (§11.6.4).
          theme-registry = themeRegistry;

          # ── Default-application registry ───────────────────────────────────
          # Every handler role and every registered app, as JSON. What the
          # `app` command reads. `steelboreApps.registry` is deliberately
          # pkgs-free — the `package` / `exec` / `dbusExec` fields are
          # functions of pkgs and never reach here — so `app list` costs an
          # evaluation of one builtins-only library, not of a system config.
          #
          #   nix build --no-link --print-out-paths .#app-registry
          app-registry = nixpkgs.legacyPackages.${system}.writeText "steelbore-app-registry.json" (
            builtins.toJSON steelboreApps.registry
          );

          # ── Agent skill tree ───────────────────────────────────────────────
          # What `construct skill sync --build` builds and points
          # ~/.local/state/construct/current at. Deliberately a top-level
          # output rather than something reached through a nixosConfiguration:
          # evaluating it touches no NixOS module system, so the whole build is
          # ~0.6 s against ~20 s for a system eval. That gap IS the feature.
          #
          # It is the very derivation home.nix installs as the pinned tree —
          # see `constructSkills` in the outer let for why that identity
          # matters.
          skills = constructSkills;
        };

      # ── Developer tooling ────────────────────────────────────────────────
      # Quality-of-life outputs for `nix fmt`, `nix develop`, `nix flake check`.
      # Uses devPkgs (nixpkgs + nixfmt-rfc-style overlay) so the deprecation
      # alias warning never fires from devShell / formatter evaluation.
      formatter.${system} = devPkgs.nixfmt;

      # `nix develop .#android -c nu` — Nushell is the login shell here, and
      # `nix develop` would otherwise drop into bash. The SDK is NOT in
      # environment.systemPackages on purpose; see modules/hardware/android.nix.
      devShells.${system} = {
        # Nix forbids two dynamic attribute paths sharing a key, so both shells
        # are defined in ONE `devShells.${system}` attrset rather than as
        # separate `devShells.${system}.<name>` assignments.
        android = androidPkgs.mkShell {
          packages = [
            androidSdk
            androidPkgs.jdk17 # AGP 8.x requires JDK 17+
            androidPkgs.gradle
          ];

          ANDROID_HOME = androidSdkRoot;
          ANDROID_SDK_ROOT = androidSdkRoot;
          JAVA_HOME = androidPkgs.jdk17.home;

          # `adb` comes from programs.adb (system-wide, with the udev rules) as
          # well as from the SDK. Putting the SDK's platform-tools first keeps
          # the client and the SDK in step; the udev rules are what actually
          # matter for device access and are independent of which binary runs.
          shellHook = ''
            export PATH="${androidSdkRoot}/platform-tools:${androidSdkRoot}/cmdline-tools/latest/bin:$PATH"
          '';
        };

        default = devPkgs.mkShell {
          packages = [
            nil.packages.${system}.default # Nix language server (from flake input)
            devPkgs.nixfmt # Nix formatter (RFC-style; canonical attr)
            devPkgs.statix # Nix linter / antipattern checker
            devPkgs.deadnix # dead-code (unused binding) finder
          ];
        };
      };

      # `nix flake check` evaluates *and* builds both real machine configs
      # (stable + unstable). The x86-64 march level is pinned per host, so
      # there is no v1–v4 matrix to enumerate here.
      checks.${system} = {
        steelbore-thinkpad = self.nixosConfigurations.steelbore-thinkpad.config.system.build.toplevel;
        steelbore-thinkpad-unstable =
          self.nixosConfigurations.steelbore-thinkpad-unstable.config.system.build.toplevel;

        # Niri config validation (elegance plan 5.5): the user config.kdl is a
        # generated string Nix cannot type-check; run niri's own parser over
        # the rendered file so a KDL/action-name error fails `nix flake check`
        # instead of surfacing at session start.
        niri-config =
          let
            checkPkgs = nixpkgs.legacyPackages.${system};
            rendered =
              self.nixosConfigurations.steelbore-thinkpad.config.home-manager.users.${primaryUser}.xdg.configFile."niri/config.kdl".source;
          in
          checkPkgs.runCommand "niri-config-validate" { } ''
            ${checkPkgs.niri}/bin/niri validate -c ${rendered}
            touch $out
          '';

        # Validate the generated mouse configuration with its actual parser,
        # and keep the remapper outside native-button sessions and keyboards.
        mouse-workspace-nav =
          let
            checkPkgs = nixpkgs.legacyPackages.${system};
            machine = self.nixosConfigurations.steelbore-thinkpad.config;
            service = machine.systemd.user.services.escapepod-mouse-workspace-nav;
            rendered = machine.environment.etc."escapepod/mouse-workspace-nav.toml".source;
            renderedX11 = machine.environment.etc."escapepod/mouse-workspace-nav-x11.toml".source;
            renderedCosmic = machine.environment.etc."escapepod/mouse-workspace-nav-cosmic.toml".source;
            theme = machine.home-manager.users.${primaryUser}.xdg.configFile."leftwm/themes/current".source;
            shortcuts = machine.home-manager.users.${primaryUser}.home.activation.plasmaSharedShortcuts.data;
          in
          assert
            service.wantedBy == [
              "gnome-session-initialized.target"
              "cosmic-session.target"
              "plasma-core.target"
            ];
          assert service.serviceConfig.RestartPreventExitStatus == "6";
          assert !(machine.systemd.user.services ? steelbore-mouse-workspace-nav);
          assert !(builtins.any (p: (p.pname or "") == "xremap") machine.environment.systemPackages);
          # Plasma opens Kickoff on a lone Meta tap itself; a tap remapper sending a
          # second launcher key beside it closes the menu again (constraint #55).
          assert !(machine.systemd.user.services ? escapepod-plasma-super-tap);
          assert nixpkgs.lib.hasInfix "Meta\\tAlt+F1\\tMeta+Shift+D\\tMeta+A,Meta" shortcuts;
          checkPkgs.runCommand "mouse-workspace-nav-validate" { } ''
            ${
              escapepod.packages.${system}.default
            }/bin/escapepod config check --config ${rendered} --json > /dev/null
            for c in ${renderedX11} ${renderedCosmic}; do
              ${
                escapepod.packages.${system}.default
              }/bin/escapepod config check --config "$c" --json > /dev/null
            done
            # Swipes only where the desktop has none of its own: none in the
            # base (GNOME, Plasma) configuration, three-finger
            # left/right only for COSMIC, which swipes on four itself.
            if grep -q gesture ${rendered}; then echo 'base config must carry no gesture' >&2; exit 1; fi
            grep -q gesture ${renderedX11}
            if grep -q 'fingers = 4' ${renderedCosmic}; then echo 'COSMIC config must carry no 4-finger gesture' >&2; exit 1; fi
            if grep -qE 'direction = "(up|down)"' ${renderedCosmic}; then echo 'COSMIC config must carry no vertical gesture' >&2; exit 1; fi
            grep -q 'fingers = 3' ${renderedCosmic}
            # Thumb buttons: workspaces (Super+Ctrl+arrow) in every session
            # the unit serves; none of them scrolls columns any more.
            # Read the button records themselves: the gestures carry
            # Super+Ctrl too, so a whole-file grep would pass on them.
            ${checkPkgs.python3}/bin/python3 - ${rendered} ${renderedX11} ${renderedCosmic} <<'PY'
            import sys, tomllib
            want = {"BTN_SIDE": "KEY_RIGHT", "BTN_EXTRA": "KEY_LEFT"}
            mods = ["KEY_LEFTMETA", "KEY_LEFTCTRL"]
            for path in sys.argv[1:]:
                with open(path, "rb") as f:
                    buttons = [b for d in tomllib.load(f)["device"] for b in d.get("button", [])]
                assert buttons, f"{path}: no thumb-button records"
                for b in buttons:
                    assert b["keys"] == mods + [want[b["button"]]], f"{path}: {b}"
            PY
            ${checkPkgs.runtimeShell} ${./tests/mouse-workspace-nav.sh} ${theme} ${checkPkgs.runtimeShell}
            touch $out
          '';

        # REUSE / SPDX compliance (elegance plan 4.6, Standard §4.3). The
        # flake source copy contains exactly the tracked files, so linting it
        # matches linting the checkout.
        reuse-lint =
          let
            checkPkgs = nixpkgs.legacyPackages.${system};
          in
          checkPkgs.runCommand "reuse-lint" { } ''
            ${checkPkgs.reuse}/bin/reuse --root ${self} lint
            touch $out
          '';

        # Every tracked .nix file is as `nix fmt` leaves it. The formatter is
        # the flake's own, so the check and `nix fmt` cannot disagree on a
        # nixfmt version. The legacy v0 home.nix and system.nix at the root
        # are left out: nothing imports them and they are not edited
        # (AGENTS.md). On failure the log names each unformatted file; run
        # `nix fmt -- <file>` to fix it.
        nixfmt =
          let
            checkPkgs = nixpkgs.legacyPackages.${system};
          in
          checkPkgs.runCommand "nixfmt-check" { } ''
            cd ${self}
            ${checkPkgs.findutils}/bin/find . -name '*.nix' -type f \
              ! -path ./home.nix ! -path ./system.nix -print0 \
              | ${checkPkgs.findutils}/bin/xargs -0 \
                ${nixpkgs.lib.getExe self.formatter.${system}} --check
            touch $out
          '';
      };
    };
}
