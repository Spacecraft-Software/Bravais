# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Google Chrome Remote Desktop (repackaged official .deb)
#
# CRD is not in nixpkgs. This repackages Google's official amd64 .deb:
# `dpkg -x` the tree, `autoPatchelfHook` the bundled ELF host binaries, and patch
# only the hardcoded *paths* in the Python management script (interpreter, Xorg /
# Xvfb / xrandr / xdpyinfo / xauth / mcookie / setxkbmap, the Xorg module dir,
# and sudo/pkexec) so the daemon finds its tools on NixOS.
#
# EVERY external command the script runs must be substituted here, not left to
# PATH. The systemd unit has no `path`, so the daemon inherits systemd's minimal
# PATH and a bare command name resolves to nothing — `xauth`/`mcookie` were
# missed originally and the service crash-looped with "xauth failed with code
# 127" (127 being the shell's command-not-found) on every start.
#
# We deliberately do NOT patch CRD's session-launch
# logic — the normal headless-virtual-X flow is what we want (it runs
# ~/.chrome-remote-desktop-session). No setuid `user-session` helper exists in
# this release, so none is wrapped.
#
# Update: run `nix run .#update-vendored -- chrome-remote-desktop` (plan 5.1),
# or by hand: bump `version` + `src.sha256` from the apt index:
#   https://dl.google.com/linux/chrome-remote-desktop/deb/dists/stable/main/binary-amd64/Packages
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  makeWrapper,
  python3,
  cairo,
  expat,
  fontconfig,
  freetype,
  gdk-pixbuf,
  glib,
  gtk3,
  libdrm,
  libgbm,
  libxkbcommon,
  nspr,
  nss,
  pam,
  pango,
  systemd,
  libx11,
  libxcb,
  libxdamage,
  libxext,
  libxfixes,
  libxi,
  libxrandr,
  libxtst,
  xorg-server,
  xf86-video-dummy,
  xf86-input-void,
  buildEnv,
  xrandr,
  xdpyinfo,
  xauth,
  setxkbmap,
  util-linux,
}:

let
  crdDir = "/opt/google/chrome-remote-desktop";

  # CRD's generated xorg.conf asks for the "dummy" video driver and the "void"
  # input driver -- it is a HEADLESS X server, so there is no real GPU or
  # keyboard to drive. Neither ships inside xorg-server, and on Debian they
  # arrive as separate packages (`xserver-xorg-video-dummy`, which CRD even
  # version-checks via dpkg-query). Pointing ModulePath at xorg-server alone
  # therefore yields:
  #
  #     (EE) Failed to load module "dummy" (module does not exist, 0)
  #     (EE) no screens found
  #     Fatal server error
  #
  # and the unit restart-loops. A single ModulePath cannot name three store
  # paths, so union the three module trees into one.
  xorgModules = buildEnv {
    name = "chrome-remote-desktop-xorg-modules";
    paths = [
      xorg-server
      xf86-video-dummy
      xf86-input-void
    ];
    # Link only the module tree. Without this the env would also union bin/,
    # share/ and the pkg-config metadata of all three, and the ModulePath
    # substitution below would then point into a needlessly large closure.
    pathsToLink = [ "/lib/xorg/modules" ];
  };
  # Runtime Python deps come straight from the .deb's Depends line:
  # python3-dbus, python3-psutil, python3-xdg, python3-packaging.
  py = python3.withPackages (
    ps: with ps; [
      dbus-python
      psutil
      pyxdg
      packaging
    ]
  );
in
stdenv.mkDerivation (finalAttrs: {
  pname = "chrome-remote-desktop";
  version = "159.0.8154.7";

  src = fetchurl {
    url = "https://dl.google.com/linux/chrome-remote-desktop/deb/pool/main/c/chrome-remote-desktop/chrome-remote-desktop_${finalAttrs.version}_amd64.deb";
    sha256 = "2b883528d5605bbb0cc01731444f83ad919d5301efdcca6d5512225c3b3c47ea";
  };

  nativeBuildInputs = [
    dpkg
    autoPatchelfHook
    makeWrapper
  ];

  buildInputs = [
    cairo
    expat
    fontconfig
    freetype
    gdk-pixbuf
    glib
    gtk3
    libdrm
    libgbm
    libxkbcommon
    nspr
    nss
    pam
    pango
    (lib.getLib stdenv.cc.cc) # libstdc++ / libgcc_s
    systemd # libsystemd
    libx11
    libxcb
    libxdamage
    libxext
    libxfixes
    libxi
    libxrandr
    libxtst
  ];

  # The host binaries dlopen libremoting_core.so from their own directory — add
  # it to the RUNPATH so autoPatchelf-fixed binaries can find it at runtime.
  # (This is the classic "libremoting_core.so: cannot open shared object" failure
  # on NixOS.)
  appendRunpaths = [ "${placeholder "out"}${crdDir}" ];

  dontConfigure = true;
  dontBuild = true;

  # Extract into $out (the module references $out/opt/google/... and
  # $out/lib/systemd/...). --no-same-permissions avoids any setuid restore.
  unpackPhase = ''
    runHook preUnpack
    mkdir -p $out
    dpkg-deb --fsys-tarfile $src | tar -x --no-same-permissions --no-same-owner -C $out
    runHook postUnpack
  '';

  # Path patches only — NOT behavior patches. Every substitution is
  # --replace-fail: they are all load-bearing, so a future .deb that moves
  # one of these strings must fail the build loudly rather than ship a
  # runtime-broken daemon with only a warning in the build log.
  #
  # Since 157 the X-server code (XDesktop, _launch_xvfb/_launch_xorg, the
  # xrandr/xauth/setxkbmap calls) lives in shared_lib.py, which the
  # chrome-remote-desktop script imports from its own directory; only the
  # shebang and the sudo/pkexec paths stay in the script itself. Xorg is now
  # tried as /usr/lib/xorg/Xorg first, with a bare "Xorg" fallback: both are
  # pointed at the store. desktop-session is a second Python entry point (the
  # .deb's chrome-remote-desktop-x11-session@ unit, which the module does not
  # use) — its shebang is patched so it is not dead on arrival.
  patchPhase = ''
    runHook prePatch
    dir=$out${crdDir}
    substituteInPlace "$dir/chrome-remote-desktop" \
      --replace-fail '#!/usr/bin/python3' '#!${py}/bin/python3' \
      --replace-fail '/usr/bin/sudo' '/run/wrappers/bin/sudo' \
      --replace-fail '/usr/bin/pkexec' '/run/wrappers/bin/pkexec'
    substituteInPlace "$dir/shared_lib.py" \
      --replace-fail '"/usr/lib/xorg/Xorg"' '"${xorg-server}/bin/Xorg"' \
      --replace-fail '"Xvfb"' '"${xorg-server}/bin/Xvfb"' \
      --replace-fail '"Xorg"' '"${xorg-server}/bin/Xorg"' \
      --replace-fail '"xrandr"' '"${xrandr}/bin/xrandr"' \
      --replace-fail 'xdpyinfo' '${xdpyinfo}/bin/xdpyinfo' \
      --replace-fail 'xauth add :%d . `mcookie`' '${xauth}/bin/xauth add :%d . `${util-linux}/bin/mcookie`' \
      --replace-fail '"setxkbmap"' '"${setxkbmap}/bin/setxkbmap"' \
      --replace-fail '/usr/lib/xorg/modules' '${xorgModules}/lib/xorg/modules'
    substituteInPlace "$dir/desktop-session" \
      --replace-fail '#!/usr/bin/python3' '#!${py}/bin/python3'
    runHook postPatch
  '';

  installPhase = ''
    runHook preInstall
    mkdir -p $out/bin
    ln -s $out${crdDir}/chrome-remote-desktop $out/bin/chrome-remote-desktop
    ln -s $out${crdDir}/start-host $out/bin/start-host
    runHook postInstall
  '';

  meta = {
    description = "Google Chrome Remote Desktop host, repackaged from the official .deb";
    homepage = "https://remotedesktop.google.com/";
    license = lib.licenses.unfree;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "chrome-remote-desktop";
    platforms = [ "x86_64-linux" ];
  };
})
