# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Nix Settings
{
  pkgs,
  rendezvous,
  ...
}:

{
  # Enable flakes and nix-command
  nix.settings.experimental-features = [
    "nix-command"
    "flakes"
  ];

  # Hardlink-deduplicate identical files in /nix/store. Costs a small
  # amount of CPU on every store add (and on the periodic optimise
  # service), saves disk on / which sits at 88 % full on this host.
  nix.settings.auto-optimise-store = true;

  # Silence the "Git tree '…' is dirty" warning that Nix prints on every
  # flake evaluation when this repo has uncommitted changes (the normal
  # state while iterating on the config before a rebuild).
  nix.settings.warn-dirty = false;

  # Garbage collection
  nix.gc = {
    automatic = true;
    dates = "weekly";
    options = "--delete-older-than 30d";
  };

  # Flake-only: the flake (nixos-26.11) is the single source of truth. `<nixpkgs>`
  # and the `nixpkgs` registry entry stay pinned to the flake's nixpkgs via
  # nixpkgs.flake.setNixPath / setFlakeRegistry (both default true on flake
  # systems), so `nix-shell -p` and `nix shell nixpkgs#…` track 26.11. This stops
  # `nix-channel` and retires the stale imperative nixos-25.11 channel, which was
  # independent of the flake and only ever fetched the wrong release.
  nix.channel.enable = false;

  # Allow unfree packages.
  nixpkgs.config.allowUnfree = true;

  # envfs — FUSE filesystem that provides /usr/bin/env so shebang scripts
  # (#!/usr/bin/env python3, etc.) work out of the box on NixOS.
  services.envfs.enable = true;

  # nix-ld — run unpatched dynamic binaries on NixOS by providing a
  # loader and common libraries that FHS binaries expect at build time.
  programs.nix-ld.enable = true;
  programs.nix-ld.libraries = with pkgs; [
    zlib
    openssl
    stdenv.cc.cc.lib
  ];

  # Overlays
  # The claude-code overlay was dropped — claude-code now comes from
  # nixpkgs-unstable via specialArgs (see flake.nix mkBravais and
  # modules/packages/ai.nix). Unstable already tracks recent npm
  # releases without our manual pin.
  nixpkgs.overlays = [
    (final: prev: {
      # Disable failing tests for sequoia-wot
      sequoia-wot = prev.sequoia-wot.overrideAttrs (_old: {
        doCheck = false;
      });

      # (cosmic-comp is no longer patched: COSMIC's three-finger
      # workspace swipe comes from Escape Pod, which reads the touchpad and
      # sends the workspace keys -- modules/desktops/mouse-workspace-nav.nix.
      # The patch and its 22-minute source build are retired; CONSTRAINTS.md
      # #35.)

      # COSMIC's OSD names the radio that was switched: Bluetooth and Wi-Fi get
      # their own icons, and the airplane is left for both going together.
      # Upstream shows only the airplane, and only when every rfkill device is
      # blocked. A local source build, so the patch is tied to the version it
      # was tested on: another version comes stock, with a warning, instead of
      # failing the rebuild. CONSTRAINTS.md #66.
      cosmic-osd =
        if prev.cosmic-osd.version == "1.12.0" then
          prev.cosmic-osd.overrideAttrs (old: {
            patches = (old.patches or [ ]) ++ [ ../../pkgs/cosmic-osd/radio-osd.patch ];
          })
        else
          prev.lib.warn "cosmic-osd ${prev.cosmic-osd.version}: pkgs/cosmic-osd/radio-osd.patch not applied (made for 1.12.0); no Bluetooth or Wi-Fi OSD in COSMIC" prev.cosmic-osd;

      # Silence the "nixfmt-rfc-style is now the same as pkgs.nixfmt" alias
      # warning (nixpkgs 26.05, aliases.nix:1555). `nixfmt-rfc-style` is a
      # `lib.warnOnInstantiate` wrapper around `nixfmt`; any access prints
      # the warning. Bravais uses the canonical `nixfmt` attr everywhere
      # (flake.nix formatter/devShell + development.nix), but a flake input
      # (gitway, following nixpkgs-unstable) still references the old name.
      # This overlay replaces the warned alias with a direct pointer so the
      # warning never fires.
      nixfmt-rfc-style = prev.nixfmt;

      # Rendezvous (flake input) as a plain package, so a default-app catalog
      # entry can name it as `pkgs: pkgs.rendezvous` like any nixpkgs app.
      # Lazy: it is built only while `rendezvous` or `rendezvous-audio` is
      # the active videoPlayer / audioPlayer.
      rendezvous = rendezvous.packages.${final.stdenv.hostPlatform.system}.default;
    })
  ];
}
