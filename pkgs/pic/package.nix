# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — PIC (Personal Image Catalogue), a photo manager and editor
# written in Rust with GTK 4. Upstream's .deb is a self-contained bundle under
# /opt/pic that expects a conventional distribution around it, so it runs in the
# same FHS environment AppImages do. (The .deb rather than the AppImage: its
# file name carries only the version, which the updater can predict.)
#
# Vendored pin: `nix run .#update-vendored -- pic` rewrites `version` and `hash`.
{
  lib,
  stdenvNoCC,
  fetchurl,
  dpkg,
  appimageTools,
  writeShellScript,
}:
let
  version = "1.0.9";

  # Upstream's launcher hardcodes /opt/pic, so this replaces it. File
  # arguments are made absolute because PIC starts inside its resource folder.
  appRun = writeShellScript "pic-apprun" ''
    set -eu
    # The host's GIO modules are built against a newer GLib than the bundle's.
    unset GIO_EXTRA_MODULES
    count=$#
    while [ "$count" -gt 0 ]; do
      argument=$1
      shift
      case $argument in
        /* | -* | *://*) ;;
        *) if [ -e "$argument" ]; then argument=$PWD/$argument; fi ;;
      esac
      set -- "$@" "$argument"
      count=$((count - 1))
    done
    exec "$APPDIR/usr/bin/pic-rs" "$@"
  '';

  unpacked = stdenvNoCC.mkDerivation {
    pname = "pic-unpacked";
    inherit version;
    src = fetchurl {
      url = "https://github.com/froggy744/PIC/releases/download/v${version}/pic-rs_${version}-1_amd64.deb";
      hash = "sha256-DeXFpr83qtK25RZ1iHtQJPgMGzn/vLW23ynXo/tJWrE=";
    };
    nativeBuildInputs = [ dpkg ];
    dontFixup = true;
    installPhase = ''
      runHook preInstall
      mkdir -p $out
      cp -r opt/pic/usr $out/usr
      cp -r usr/share $out/share
      install -Dm755 ${appRun} $out/AppRun
      runHook postInstall
    '';
  };
in
appimageTools.wrapAppImage {
  pname = "pic-rs";
  inherit version;
  src = unpacked;

  extraInstallCommands = ''
    cp -r ${unpacked}/share $out/share
  '';

  meta = {
    description = "Photo manager and non-destructive editor (GTK 4)";
    homepage = "https://github.com/froggy744/PIC";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "pic-rs";
  };
}
