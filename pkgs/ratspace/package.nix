# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Ratspace: a terminal-first Wayland desktop (Rust)
#
# Packaged in-tree from our fork's source: Bravais carries no third-party DE
# flakes. Ratspace itself is third-party software (MIT OR Apache-2.0). The
# build follows upstream's flake.
#
# It needs Rust 1.101, newer than either nixpkgs channel, so the caller passes
# a toolchain (stable, from the `fenix` input).
#
# `rev` is upstream v0.6.0 plus one change of ours on the fork: the
# CloseWindowOrPane action (Spacecraft-Software/ratspace#1).
#
# Bumped by hand: change `rev` and `version`, then `hash` and `cargoHash`.
{
  lib,
  makeRustPlatform,
  rustToolchain,
  fetchFromGitHub,
  pkg-config,
  patchelf,
  gitMinimal,
  coreutils,
  runtimeShell,
  systemdMinimal,
  makeFontsConf,
  hack-font,
  fontconfig,
  libdrm,
  libgbm,
  libinput,
  libxkbcommon,
  pam,
  pixman,
  seatd,
  udev,
  wayland,
  libglvnd,
  vulkan-loader,
  libx11,
  libxcb,
  libxcursor,
  libxi,
}:

let
  rustPlatform = makeRustPlatform {
    cargo = rustToolchain;
    rustc = rustToolchain;
  };

  # Libraries the binary opens at run time.
  dlopenPath = lib.makeLibraryPath [
    libglvnd
    vulkan-loader # the lock screen's shaders
    libx11
    libxcb
    libxcursor
    libxi
    libxkbcommon
    wayland
  ];
  systemdRun = lib.getExe' systemdMinimal "systemd-run";
in
rustPlatform.buildRustPackage {
  pname = "ratspace";
  version = "0.6.0";

  src = fetchFromGitHub {
    owner = "Spacecraft-Software";
    repo = "ratspace";
    rev = "273267d1af1a957325de13f8bc8ceb2f8419116e";
    hash = "sha256-IDmtOs4L4/ipluTVTz+GYAnmSanKfwdKkQtvVdXs1Tg=";
  };

  cargoHash = "sha256-uxnZAU5iNYL75v+hCK5DwO8Yh0LH1lMWab7pZUWKQAk=";

  # Direct TTY output beside the nested and headless modes. The default
  # features add remotes and the screen locker.
  buildFeatures = [ "tty" ];

  nativeBuildInputs = [
    pkg-config
    patchelf
  ];
  buildInputs = [
    fontconfig
    libdrm
    libgbm
    libinput
    libxkbcommon
    pam
    pixman
    seatd
    udev
    wayland
  ];
  nativeCheckInputs = [ gitMinimal ];

  postPatch = ''
    # Named sessions get a user scope of their own; NixOS has no /usr/bin.
    substituteInPlace crates/ratspace/src/session/launch.rs \
      --replace-fail '/usr/bin/systemd-run' '${systemdRun}'
    # The recovery test runs sleep under the name "codex": it needs a
    # standalone binary.
    substituteInPlace crates/ratspace/tests/sessions/recovery.rs \
      --replace-fail '"/bin/sleep"' '"${coreutils.override { singleBinary = false; }}/bin/sleep"' \
      --replace-fail '#!/bin/sh' '#!${runtimeShell}'
    substituteInPlace crates/ratspace/tests/{headless,sessions}.rs \
      --replace-fail '"/bin/sh"' '"${runtimeShell}"'
    # The tests below name tools under /usr/bin, which the builder lacks. The
    # costs test links /bin/sh as "codex", and the builder's shell is busybox,
    # which refuses that name.
    substituteInPlace crates/ratspace/tests/sessions/sources.rs \
      --replace-fail '"/usr/bin/cat"' '"${coreutils}/bin/cat"' \
      --replace-fail '"/usr/bin/sh"' '"${runtimeShell}"'
    substituteInPlace crates/ratspace/tests/sessions/streams.rs \
      --replace-fail '"/bin/sh"' '"${runtimeShell}"'
    substituteInPlace crates/ratspace/tests/sessions/ports.rs \
      --replace-fail ':/usr/bin:/bin"' ':${coreutils}/bin:/bin"'
    # A race: the shell prompt can reach the screen before the notification
    # reads its line, and becomes part of the text. Hold the prompt back.
    substituteInPlace crates/ratspace/tests/sessions/viewer/notifications.rs \
      --replace-fail "printf '{events}'" "printf '{events}'; sleep 2"
  '';

  # nixpkgs' cargo hook points these crates at system libraries, even where
  # they ask for the bundled source. Build the bundled ones, as upstream does.
  # The unset lasts into the check phase.
  preBuild = ''
    unset AWS_LC_SYS_USE_SYSTEM LIBSQLITE3_SYS_USE_PKG_CONFIG ZSTD_SYS_USE_PKG_CONFIG
  '';

  preCheck = ''
    export LD_LIBRARY_PATH=${dlopenPath}
    export FONTCONFIG_FILE=${makeFontsConf { fontDirectories = [ hack-font ]; }}
    # Several tests write one SQLite database from threads and give up after a
    # 1 s lock wait. On the builder's scratch disk (constraint #28) two failed
    # every time, so the tests' temporary files go to RAM.
    export TMPDIR=/dev/shm
  '';

  # Adds the run-time libraries without exporting a library path to the shells
  # and apps Ratspace starts.
  postFixup = ''
    patchelf --add-rpath ${dlopenPath} "$out/bin/ratspace"
  '';

  meta = {
    description = "Terminal-first Wayland desktop with a built-in multiplexer";
    homepage = "https://github.com/orhun/ratspace";
    license = with lib.licenses; [
      mit
      asl20
    ];
    mainProgram = "ratspace";
    platforms = lib.platforms.linux;
  };
}
