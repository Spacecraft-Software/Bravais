# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — MolmoWeb2 agent server (browser agent on local Ollama)
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.steelbore.services.molmoweb;
  molmoweb = (import ../../pkgs { inherit pkgs; }).molmoweb;
in
{
  options.steelbore.services.molmoweb.enable =
    lib.mkEnableOption "MolmoWeb2 agent server on 127.0.0.1:8001";

  config = lib.mkIf cfg.enable {
    steelbore.services.ollama.enable = true;

    # Stable path for "Load unpacked" in the browser.
    environment.etc."molmoweb/extension".source = "${molmoweb}/share/molmoweb/extension";

    systemd.services.molmoweb-agent-server = {
      description = "MolmoWeb2 agent server";
      wantedBy = [ "multi-user.target" ];
      after = [ "ollama.service" ];
      wants = [ "ollama.service" ];
      environment.PYTHONDONTWRITEBYTECODE = "1";
      serviceConfig = {
        ExecStart = "${lib.getExe molmoweb} --vllm http://127.0.0.1:11434 --model-name molmoweb2:9b --host 127.0.0.1 --port 8001";
        Restart = "on-failure";
        DynamicUser = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        NoNewPrivileges = true;
        IPAddressDeny = "any";
        IPAddressAllow = "localhost";
      };
    };
  };
}
