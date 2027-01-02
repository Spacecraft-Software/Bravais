# SPDX-License-Identifier: GPL-3.0-or-later
# MolmoWeb2 agent server and Chrome extension (upstream: Apache-2.0)
# Upstream has no releases, so this pins a commit. Bump `rev` and `hash` by hand.
{
  lib,
  stdenvNoCC,
  fetchFromGitHub,
  makeWrapper,
  python3,
}:
let
  python = python3.withPackages (
    p: with p; [
      openai
      numpy
      pillow
      tenacity
      pydantic
    ]
  );
in
stdenvNoCC.mkDerivation {
  pname = "molmoweb";
  version = "0.1.0-unstable-2026-12-27";

  src = fetchFromGitHub {
    owner = "allenai";
    repo = "molmoweb";
    rev = "511cd60c89ca2c89fc577e5080c23a312ba8a9a0";
    hash = "sha256-2wmkpWuAwz7KXEdx1nNrlVNgLVdNxsD6K2Dt7ALGzyA=";
  };

  nativeBuildInputs = [ makeWrapper ];
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    mkdir -p $out/share/molmoweb $out/bin
    cp -r agent utils extension LICENSE $out/share/molmoweb/
    makeWrapper ${python}/bin/python $out/bin/molmoweb-agent-server \
      --add-flags $out/share/molmoweb/extension/server/agent_server.py
    runHook postInstall
  '';

  meta = {
    description = "Agent server and browser extension for MolmoWeb2";
    homepage = "https://github.com/allenai/molmoweb";
    license = lib.licenses.asl20;
    mainProgram = "molmoweb-agent-server";
  };
}
