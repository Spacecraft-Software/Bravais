# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — freemux, a TUI/CLI/MCP orchestrator for AI coding CLIs
# (official static release binaries; not in nixpkgs)
#
# Vendored pin: `nix run .#update-vendored -- freemux` rewrites `version` and
# `hash`. Never bump it by hand.
{
  lib,
  stdenv,
  fetchurl,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "freemux";
  version = "0.5.3";

  # The musl build is fully static, so there is nothing to patch.
  src = fetchurl {
    url = "https://github.com/adam0307a/freemux/releases/download/v${finalAttrs.version}/freemux-v${finalAttrs.version}-linux-x86_64-musl.tar.gz";
    hash = "sha256-7cGGrQbR/Z1dvhGbXmNJKtCKh/HYz51354t/6xYdQHs=";
  };

  installPhase = ''
    runHook preInstall
    install -Dm755 freemux $out/bin/freemux
    install -Dm755 fmx $out/bin/fmx
    install -Dm644 LICENSE $out/share/licenses/freemux/LICENSE
    runHook postInstall
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    HOME=$TMPDIR $out/bin/freemux --version
    runHook postInstallCheck
  '';

  meta = {
    description = "Orchestrator for AI coding CLIs: TUI, CLI and MCP server";
    homepage = "https://github.com/adam0307a/freemux";
    license = lib.licenses.mit;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "freemux";
    platforms = [ "x86_64-linux" ];
  };
})
