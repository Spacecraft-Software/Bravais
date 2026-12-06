# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — AdGuard CLI, AdGuard's ad blocker as a local filtering
# proxy. Not in nixpkgs, and closed source: the AdGuardTeam/AdGuardCLI repo
# carries only releases, so the source is the static x86-64 release tarball,
# taken as the non-flake `adguard-cli` input (flake.nix).
#
# Every binary is statically linked, so nothing is patched: the files go in
# as shipped, which also keeps each one matching the `.sig` beside it. They
# stay together in one directory because the CLI finds its helpers
# (adguard_root_helper, certutil, the browser native-messaging host) next to
# itself. Its own `update` cannot write to the store; a new release is an
# edit of the URL in flake.nix.
#
# Not to be confused with adguardvpn-cli (pkgs/adguardvpn-cli), the VPN.
{
  lib,
  stdenvNoCC,
  installShellFiles,
  adguardCliSrc ? null,
  version,
}:

stdenvNoCC.mkDerivation {
  pname = "adguard-cli";
  inherit version;
  src =
    if adguardCliSrc == null then
      throw "adguard-cli needs the `adguard-cli` flake input (adguardCliSrc)"
    else
      adguardCliSrc;

  nativeBuildInputs = [ installShellFiles ];

  dontConfigure = true;
  dontBuild = true;
  # Stripping or patching a binary would break its signature check.
  dontStrip = true;
  dontPatchELF = true;

  installPhase = ''
    runHook preInstall
    mkdir -p $out/libexec/adguard-cli $out/bin
    cp -a ./* $out/libexec/adguard-cli/
    ln -s $out/libexec/adguard-cli/adguard-cli $out/bin/adguard-cli
    installShellCompletion --cmd adguard-cli --bash bash-completion.sh
    runHook postInstall
  '';

  meta = {
    description = "AdGuard ad blocker, command-line version (filtering proxy)";
    homepage = "https://github.com/AdguardTeam/AdGuardCLI";
    license = lib.licenses.unfree;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "adguard-cli";
    platforms = [ "x86_64-linux" ];
  };
}
