# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — ricom, an X11 compositor in Rust: a port of picom's core
# (built from source; not in nixpkgs). LeftWM runs it in place of picom when
# `steelbore.desktops.leftwm.compositor = "ricom"`.
#
# Bumped by hand: upstream tags no releases, so change `rev` and the date in
# `version`, then both hashes.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  libglvnd,
  libx11,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "ricom";
  version = "0.1.0-unstable-2026-10-05";

  src = fetchFromGitHub {
    owner = "tralireza";
    repo = "ricom";
    rev = "2bbf96c2e6a65ec055fef0bd9660718009acf5e9";
    hash = "sha256-DnCGx07tmfwPt0AlDDy4NLrUu2vstnUzFf/w5reVFzo=";
  };

  cargoHash = "sha256-dGsX6/J3lxxJVpf0EPzrp2kXzn1oKFdGrkfWocRlR0I=";

  # The version stamp main.rs embeds. Upstream's ./stamp writes it from git and
  # the wall clock, neither of which belongs in a reproducible build.
  postPatch = ''
    echo ${lib.substring 0 7 finalAttrs.src.rev} > build.info
  '';

  # The root manifest is a package too: without --workspace, ricomctl is not
  # built and the member crates' tests do not run.
  cargoBuildFlags = [ "--workspace" ];
  cargoTestFlags = [ "--workspace" ];

  # libEGL and libX11 are opened at run time. An rpath rather than a wrapper:
  # the theme's stop script recognizes the process by its name, which a wrapper
  # would change to .ricom-wrapped.
  postFixup = ''
    patchelf --add-rpath ${
      lib.makeLibraryPath [
        libglvnd
        libx11
      ]
    } $out/bin/ricom
  '';

  meta = {
    description = "X11 compositor in Rust, a port of picom's core";
    homepage = "https://github.com/tralireza/ricom";
    # Stated in the README only; the repository carries no license text.
    license = lib.licenses.mpl20;
    mainProgram = "ricom";
    platforms = lib.platforms.linux;
  };
})
