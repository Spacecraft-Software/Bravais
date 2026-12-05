# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-cosmic-unmax daemon package
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "steelbore-cosmic-unmax";
  version = "0.1.0";

  # `lib.cleanSource` and not a filtered subset: protocols/*.xml must reach the
  # builder. wayland-scanner reads them at COMPILE time (the `generate_*!`
  # macros expand against the files on disk), so leaving them out of the source
  # closure fails the build rather than the run.
  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  # No buildInputs: wayland-client defaults to wayland-backend's pure-Rust
  # implementation, so neither libwayland nor pkg-config is needed at build or
  # run time. Adding the `client_system` feature would change that.

  meta = {
    # Two binaries from one crate, sharing the vendored protocols:
    # steelbore-cosmic-unmax (the daemon, modules/desktops/cosmic-unmax.nix)
    # and steelbore-cosmic-dropdown (the drop-down terminal's COSMIC toggle,
    # modules/desktops/dropdown-terminal.nix).
    description = "COSMIC window helpers: undo self-maximizing on open, and toggle the drop-down terminal";
    # The Rust is GPL; the vendored protocols/*.xml are HPND-sell-variant
    # (see REUSE.toml). `meta` is not in the .drv, but this file sits inside
    # `src` (cleanSource ./.), so editing it still rebuilds the crate.
    license = with lib.licenses; [
      gpl3Plus
      hpndSellVariant
    ];
    mainProgram = "steelbore-cosmic-unmax";
    platforms = lib.platforms.linux;
  };
}
