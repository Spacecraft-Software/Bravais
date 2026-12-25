# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — herdr-core (`hc`), the runtime that owns the terminals
# herdr-app shows. They stay running when the app's window is closed.
#
# Vendored pin: `nix run .#update-vendored -- herdr-core` rewrites `version`
# and `hash` from upstream's release manifest.
{
  lib,
  stdenv,
  fetchurl,
  autoPatchelfHook,
}:
stdenv.mkDerivation (finalAttrs: {
  pname = "herdr-core";
  version = "0.1.23";

  src = fetchurl {
    url = "https://releases.herdr.dev/core/${finalAttrs.version}/herdr-core-linux-x86_64.tar.gz";
    hash = "sha256-wneaGD2NrlGD4Io0krf8sk6V1domOGQoNlqISpwCBm0=";
  };

  sourceRoot = ".";

  nativeBuildInputs = [ autoPatchelfHook ];
  buildInputs = [ stdenv.cc.cc.lib ];

  installPhase = ''
    runHook preInstall
    install -Dm755 herdr-core $out/bin/herdr-core
    ln -s herdr-core $out/bin/hc
    install -Dm644 -t $out/share/licenses/herdr-core LICENSE THIRD-PARTY-NOTICES
    runHook postInstall
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    HOME=$TMPDIR $out/bin/hc --version | grep -F ${finalAttrs.version}
    runHook postInstallCheck
  '';

  meta = {
    description = "Terminals for coding agents (Herdr's runtime)";
    homepage = "https://github.com/herdrdev/herdr-core";
    license = lib.licenses.asl20;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "herdr-core";
  };
})
