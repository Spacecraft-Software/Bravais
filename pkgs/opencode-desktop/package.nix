# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — OpenCode Desktop (official OpenCode app, repackaged .deb)
#
# Since 2.6 the app is a native (wgpu/Wayland/X11) program, no longer Electron:
# the .deb holds /usr/bin/opencode (the GUI), /usr/share/opencode/opencode-cli
# (the Bun-compiled CLI server it spawns) and an /opt/OpenCode/ai.opencode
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
  pname = "opencode-desktop";
  version = "2.6.7";

  src = fetchurl {
    url = "https://github.com/anomalyco/opencode/releases/download/v${finalAttrs.version}/opencode-desktop-linux-amd64.deb";
    hash = "sha256-8yjzycZlOgNwX14uuWLpgZgYPzMggWq+EzzZyLlLDQ4=";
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
    cli="$out/libexec/opencode-desktop/share/opencode/opencode-cli"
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

  # The GUI finds the CLI next to itself (`../share/opencode/opencode-cli`), so
  # both live under libexec in the .deb's own layout and only a wrapper is on PATH.
  installPhase = ''
    runHook preInstall

    root=$out/libexec/opencode-desktop
    install -Dm755 usr/bin/opencode $root/bin/opencode
    install -Dm755 usr/share/opencode/opencode-cli $root/share/opencode/opencode-cli
    install -Dm644 usr/share/opencode/opencode-cli.version \
      $root/share/opencode/opencode-cli.version

    mkdir -p $out/share
    cp -r usr/share/icons $out/share/
    install -Dm644 usr/share/applications/opencode-desktop.desktop \
      $out/share/applications/opencode-desktop.desktop
    install -Dm644 usr/share/applications/ai.opencode.desktop.desktop \
      $out/share/applications/ai.opencode.desktop.desktop

    runHook postInstall
  '';

  postFixup = ''
    # Fail loudly if a release renames the launcher again (constraint #16).
    exec_path=$(sed -n 's|^Exec=\([^ ]*\).*|\1|p' \
      $out/share/applications/opencode-desktop.desktop | head -n 1)
    if [ "$exec_path" != /usr/bin/opencode ]; then
      echo "opencode-desktop: unexpected Exec= in the .desktop file (got '$exec_path')" >&2
      exit 1
    fi

    # GLVND/Vulkan dispatch libs on LD_LIBRARY_PATH; the vendor driver itself
    # keeps coming from /run/opengl-driver. OPENCODE_DISABLE_AUTOUPDATE: the
    # app would otherwise try to replace a binary in /nix/store.
    makeWrapper $out/libexec/opencode-desktop/bin/opencode $out/bin/opencode-desktop \
      --set OPENCODE_DISABLE_AUTOUPDATE 1 \
      --prefix LD_LIBRARY_PATH : "${
        lib.makeLibraryPath [
          libGL
          vulkan-loader
        ]
      }" \
      ${lib.concatMapStringsSep " " (f: "--add-flags ${lib.escapeShellArg f}") extraFlags}

    for f in opencode-desktop ai.opencode.desktop; do
      substituteInPlace $out/share/applications/$f.desktop \
        --replace-fail "Exec=/usr/bin/opencode" "Exec=$out/bin/opencode-desktop"
    done
  '';

  meta = {
    description = "OpenCode Desktop — official OpenCode agent app for Linux, repackaged from the .deb";
    homepage = "https://opencode.ai/";
    license = lib.licenses.mit;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "opencode-desktop";
    platforms = [ "x86_64-linux" ];
  };
})
