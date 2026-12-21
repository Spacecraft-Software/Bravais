# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — OpenCode Dev (the Rune app's dev channel, repackaged .deb)
#
# Installs beside stable OpenCode Desktop (pkgs/opencode-desktop): own binary
# (`opencode-desktop-dev`), own share dir and own desktop entry. Upstream
# publishes it on its update feed, not on GitHub releases:
#   https://opencode.ai/update/api/dev/desktop/opencode   (JSON; version + files)
# To bump: read that feed, set `version` to its "version" and `buildId` below,
# then refresh the hash. Dev builds are replaced often; an old URL can 404.
#
# Same layout and reasoning as stable since 2.6 the app is a native (wgpu/Wayland/X11) program, no longer Electron:
# the .deb holds /usr/bin/opencode-dev (the GUI), /usr/share/opencode-dev/
# (the Bun-compiled opencode-cli it spawns, plus i18n) and an /opt/OpenCode Dev
# symlink. It dlopen()s its GUI libraries, so autoPatchelfHook only sees libc;
# the rest go in runtimeDependencies (constraint #56).
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  makeWrapper,
  alsa-lib,
  dav1d,
  fontconfig,
  icu,
  libGL,
  libheif,
  libpulseaudio,
  libxkbcommon,
  vulkan-loader,
  wayland,
  libx11,
  libxcb,
  # Extra launcher flags. Empty by default. Not the Electron keyring flag: this
  # app is not Chromium, so modules/packages/ai.nix no longer passes one.
  extraFlags ? [ ],
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "opencode-desktop-dev";
  version = "0.0.0-dev-1550";

  src = fetchurl {
    url = "https://opencode.ai/files/bin/${finalAttrs.version}/opencode-desktop-linux-amd64.deb";
    hash = "sha256-1vbtJEy9w956lDdaqtyLLik0Q8RkzIVfQlV5p5awDEI=";
  };

  nativeBuildInputs = [
    dpkg
    autoPatchelfHook
    makeWrapper
  ];

  # Only the libc family is DT_NEEDED; autoPatchelfHook finds it in stdenv.
  buildInputs = [ (lib.getLib stdenv.cc.cc) ];

  # dlopen()ed at runtime (found with `strings`): windowing, GPU, fonts, audio,
  # image decoding and ICU. Listed here so the binary's RUNPATH carries them.
  runtimeDependencies = [
    alsa-lib
    dav1d
    fontconfig
    icu
    libGL
    libheif
    libpulseaudio
    libxkbcommon
    vulkan-loader
    wayland
    libx11
    libxcb
  ];

  dontConfigure = true;
  dontBuild = true;

  # The Bun-compiled opencode-cli carries its application payload beyond the
  # ELF sections. Stripping removes its trailer (constraint #54).
  dontStrip = true;

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    opencodeCheckRoot=$(mktemp -d)
    export XDG_DATA_HOME="$opencodeCheckRoot/data"
    export XDG_STATE_HOME="$opencodeCheckRoot/state"
    export XDG_CACHE_HOME="$opencodeCheckRoot/cache"
    export XDG_CONFIG_HOME="$opencodeCheckRoot/config"
    cli="$out/libexec/opencode-desktop-dev/share/opencode-dev/opencode-cli"
    test "$("$cli" --version)" = "${finalAttrs.version}" \
      || test "$("$cli" --version)" = "opencode v${finalAttrs.version}"
    "$cli" serve --help > /dev/null
    runHook postInstallCheck
  '';

  sourceRoot = ".";
  unpackPhase = ''
    runHook preUnpack
    dpkg-deb --fsys-tarfile $src | tar -x --no-same-permissions --no-same-owner
    runHook postUnpack
  '';

  # The GUI finds the CLI next to itself (`../share/opencode-dev/opencode-cli`), so
  # both live under libexec in the .deb's own layout and only a wrapper is on PATH.
  installPhase = ''
    runHook preInstall

    root=$out/libexec/opencode-desktop-dev
    install -Dm755 usr/bin/opencode-dev $root/bin/opencode-dev
    install -Dm755 usr/share/opencode-dev/opencode-cli $root/share/opencode-dev/opencode-cli
    install -Dm644 usr/share/opencode-dev/opencode-cli.version \
      $root/share/opencode-dev/opencode-cli.version

    mkdir -p $out/share
    cp -r usr/share/icons $out/share/
    install -Dm644 usr/share/applications/ai.opencode.desktop.dev.desktop \
      $out/share/applications/opencode-desktop-dev.desktop

    runHook postInstall
  '';

  postFixup = ''
    # Fail loudly if a release renames the launcher again (constraint #16).
    exec_path=$(sed -n 's|^Exec=\([^ ]*\).*|\1|p' \
      $out/share/applications/opencode-desktop-dev.desktop | head -n 1)
    if [ "$exec_path" != /usr/bin/opencode-dev ]; then
      echo "opencode-desktop-dev: unexpected Exec= in the .desktop file (got '$exec_path')" >&2
      exit 1
    fi

    # GLVND/Vulkan dispatch libs on LD_LIBRARY_PATH; the vendor driver itself
    # keeps coming from /run/opengl-driver. OPENCODE_DISABLE_AUTOUPDATE: the
    # app would otherwise try to replace a binary in /nix/store.
    makeWrapper $out/libexec/opencode-desktop-dev/bin/opencode-dev $out/bin/opencode-desktop-dev \
      --set OPENCODE_DISABLE_AUTOUPDATE 1 \
      --prefix LD_LIBRARY_PATH : "${
        lib.makeLibraryPath [
          libGL
          vulkan-loader
        ]
      }" \
      ${lib.concatMapStringsSep " " (f: "--add-flags ${lib.escapeShellArg f}") extraFlags}

    substituteInPlace $out/share/applications/opencode-desktop-dev.desktop \
      --replace-fail "Exec=/usr/bin/opencode-dev" "Exec=$out/bin/opencode-desktop-dev"
  '';

  meta = {
    description = "OpenCode Dev — the dev channel of the official OpenCode agent app for Linux, repackaged from the .deb; installs beside stable";
    homepage = "https://opencode.ai/";
    license = lib.licenses.mit;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "opencode-desktop-dev";
    platforms = [ "x86_64-linux" ];
  };
})
