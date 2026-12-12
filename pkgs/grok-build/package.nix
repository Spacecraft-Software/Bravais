# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Grok Build, the AI code editor formerly Cursor (official .deb, repackaged)
#
# From 3.33 Cursor ships under the name Grok Build: the menu entry reads
# "Grok Build", the command is
# `grok-build`. The package, its install directory (/usr/share/cursor), the
# `cursor` command, the icon (co.anysphere.cursor), the settings in
# ~/.config/Cursor and the extensions in ~/.cursor are unchanged, so an
# existing Cursor profile carries straight over. The WM_CLASS is still
# "Cursor".
#
# Repackaged here instead of taken from nixpkgs because nixpkgs' code-cursor
# runs a release behind and its recipe launches an Electron binary named
# `cursor`, which 3.33 no longer ships. Revisit when nixpkgs catches up.
#
# Two layers, as nixpkgs' code-cursor-fhs has:
#   unwrapped  the .deb tree with its ELF files patched for NixOS;
#   top level  a buildFHSEnv around it, so the native binaries extensions
#              download at run time (language servers, debuggers) find a
#              normal /usr/lib.
#
# Vendored pin: `nix run .#update-vendored -- grok-build` rewrites `version`,
# `commit` and `hash` from Cursor's download API. Never bump it by hand.
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  makeWrapper,
  wrapGAppsHook3,
  buildFHSEnv,
  # Chromium/Electron runtime libraries
  alsa-lib,
  at-spi2-atk,
  at-spi2-core,
  atk,
  cairo,
  cups,
  curl,
  dbus,
  expat,
  fontconfig,
  freetype,
  gdk-pixbuf,
  glib,
  gtk3,
  krb5,
  libdrm,
  libGL,
  libgbm,
  libnotify,
  libpulseaudio,
  libsecret,
  libuuid,
  libxkbcommon,
  mesa,
  nspr,
  nss,
  openssl,
  pango,
  systemd,
  vulkan-loader,
  wayland,
  libx11,
  libxcb,
  libxcomposite,
  libxdamage,
  libxext,
  libxfixes,
  libxkbfile,
  libxrandr,
  libxrender,
  libxscrnsaver,
  libxshmfence,
  libxtst,
  zlib,
  # For the FHS environment the launcher script runs in.
  gnugrep,
  which,
}:

let
  version = "3.34.14";
  # The download path carries the build's commit, which the version does not
  # determine, so the updater rewrites it alongside version and hash.
  commit = "7150af14776f93fecc5aa6e07b0ad37930f6e921";

  libs = [
    alsa-lib
    at-spi2-atk
    at-spi2-core
    atk
    cairo
    cups
    curl
    dbus
    expat
    fontconfig
    freetype
    gdk-pixbuf
    glib
    gtk3
    krb5
    libdrm
    libGL
    libgbm
    libnotify
    libpulseaudio
    libsecret
    libuuid
    libxkbcommon
    mesa
    nspr
    nss
    openssl
    pango
    (lib.getLib stdenv.cc.cc) # libstdc++ / libgcc_s
    systemd # libudev
    wayland
    libx11
    libxcb
    libxcomposite
    libxdamage
    libxext
    libxfixes
    libxkbfile
    libxrandr
    libxrender
    libxscrnsaver
    libxshmfence
    libxtst
    zlib
  ];

  meta = {
    description = "Grok Build — AI code editor (formerly Cursor), repackaged from the official .deb";
    homepage = "https://cursor.com";
    changelog = "https://cursor.com/changelog";
    license = lib.licenses.unfree;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "grok-build";
    platforms = [ "x86_64-linux" ];
  };

  unwrapped = stdenv.mkDerivation {
    pname = "grok-build-unwrapped";
    inherit version meta;

    src = fetchurl {
      url = "https://downloads.cursor.com/production/${commit}/linux/x64/deb/amd64/deb/cursor_${version}_amd64.deb";
      hash = "sha256-v3G0E81axmwTfyCbB6Suzy1Vgq9vIMbgwPwv+qIkk5c=";
    };

    nativeBuildInputs = [
      dpkg
      autoPatchelfHook
      makeWrapper
      wrapGAppsHook3
    ];

    buildInputs = libs;

    # Electron dlopen()s these at runtime (not in DT_NEEDED), so add them to rpath.
    runtimeDependencies = [
      libGL
      libpulseaudio
      (lib.getLib systemd)
    ];

    # Bundled node modules carry musl builds beside the glibc ones; only the
    # glibc ones are loaded here.
    autoPatchelfIgnoreMissingDeps = [ "libc.musl-*.so.*" ];

    dontConfigure = true;
    dontBuild = true;
    # Wrapped by hand in postFixup; wrapGAppsHook3 only collects the args.
    dontWrapGApps = true;

    sourceRoot = ".";
    unpackPhase = ''
      runHook preUnpack
      dpkg-deb --fsys-tarfile $src | tar -x --no-same-permissions --no-same-owner
      runHook postUnpack
    '';

    installPhase = ''
      runHook preInstall

      mkdir -p $out/lib $out/bin $out/share
      cp -r usr/share/cursor $out/lib/grok-build
      # A setuid helper cannot be setuid in the store. Without the file
      # Chromium uses its user-namespace sandbox, which NixOS allows.
      rm -f $out/lib/grok-build/chrome-sandbox

      cp -r usr/share/applications usr/share/pixmaps usr/share/mime $out/share/
      install -Dm644 usr/share/bash-completion/completions/grok-build \
        -t $out/share/bash-completion/completions
      install -Dm644 usr/share/zsh/vendor-completions/_grok-build \
        -t $out/share/zsh/site-functions

      runHook postInstall
    '';

    postFixup = ''
      # The launcher script finds Electron relative to its own real path, so
      # wrapping it by absolute path keeps that lookup working. The wrapper's
      # environment is inherited by the Electron process the script starts.
      # LD_LIBRARY_PATH: Chromium dlopen()s libEGL from its bundled ANGLE
      # library, which the binary's rpath does not cover — the same fix as
      # pkgs/grok-bot/package.nix. Dispatch libraries only.
      makeWrapper $out/lib/grok-build/bin/grok-build $out/bin/grok-build \
        "''${gappsWrapperArgs[@]}" \
        --prefix LD_LIBRARY_PATH : "${
          lib.makeLibraryPath [
            libGL
            libgbm
            vulkan-loader
          ]
        }" \
        --add-flags "\''${NIXOS_OZONE_WL:+\''${WAYLAND_DISPLAY:+--ozone-platform-hint=auto --enable-features=WaylandWindowDecorations}}"

      # Exec points at the Electron binary under /usr/share/cursor, which
      # exists only on a Debian install. Use the bare command so the PATH copy
      # wins — that is the keyring-flag wrapper modules/packages/editors.nix
      # puts around it. The binary's name is matched loosely: 3.33 shipped
      # `grokbuild`, 3.34 is back to `cursor` (constraint #16). Any
      # /usr/share path left over fails the build rather than a dead entry.
      for entry in $out/share/applications/*.desktop; do
        sed -E -i 's#^((Try)?Exec=)/usr/share/cursor/[^ ]+#\1grok-build#' "$entry"
      done
      if grep -l '/usr/share/cursor' $out/share/applications/*.desktop; then
        echo "grok-build: a desktop entry still names /usr/share/cursor" >&2
        exit 1
      fi
    '';
  };
in
buildFHSEnv {
  pname = "grok-build";
  inherit version meta;

  targetPkgs =
    _:
    [
      unwrapped
      gnugrep
      which
    ]
    ++ libs;

  runScript = "${unwrapped}/bin/grok-build";

  extraInstallCommands = ''
    # `cursor` is the command the .deb also installs; old scripts and
    # muscle memory keep working.
    ln -s grok-build $out/bin/cursor
    mkdir -p $out/share
    for d in applications pixmaps mime bash-completion zsh; do
      ln -s ${unwrapped}/share/$d $out/share/$d
    done
  '';

  passthru = { inherit unwrapped; };
}
