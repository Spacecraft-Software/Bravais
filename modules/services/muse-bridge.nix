# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — remote access for the Muse agent
#
# Three parts: an unprivileged `muse` account, an SSH server that listens on
# the loopback address only and admits that account alone, and
# pkgs/muse-laptop-bridge, which joins the tailnet by itself (no Tailscale
# daemon) and forwards its port 22 to that server.
#
# First registration, once, with a one-off auth key from the Tailscale admin
# console. No key is kept in Nix:
#   sudo install -m 600 /dev/null /etc/muse-laptop-bridge.env
#   sudo msedit /etc/muse-laptop-bridge.env     # TS_AUTH_KEY=tskey-auth-...
#   sudo systemctl restart muse-laptop-bridge
#   journalctl -u muse-laptop-bridge            # prints the tailnet IP
# Then delete the file; the identity under /var/lib/muse-laptop-bridge is enough.
#
# To cut Muse off: `sudo systemctl stop muse-laptop-bridge`, or delete the
# laptop-bridge node in the admin console.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  bridge = (import ../../pkgs { inherit pkgs; }).muse-laptop-bridge;
  # Muse's public key, as given in its connection instructions.
  museKey = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIC9C4MiRjAQ1WJDT2/K2rYiUIGywcPKVX9w5+2TqULPS hatch";
  identity = "muse-laptop-bridge/tsrs_keys.json";
in
{
  options.steelbore.services.museBridge = {
    enable = lib.mkEnableOption "SSH access for the Muse agent over the tailnet, as its own account";
  };

  config = lib.mkIf config.steelbore.services.museBridge.enable {
    # No wheel or any other extra group, and a group of its own: nothing of
    # the primary user's is open to it.
    users.users.muse = {
      isNormalUser = true;
      description = "Muse agent";
      group = "muse";
      homeMode = "700";
      shell = pkgs.brush;
      openssh.authorizedKeys.keys = [ museKey ];
    };
    users.groups.muse = { };

    services.openssh = {
      enable = true;
      openFirewall = false;
      listenAddresses = [
        {
          addr = "127.0.0.1";
          port = 22;
        }
      ];
      # Only keys declared here count, so removing one revokes it.
      authorizedKeysInHomedir = false;
      settings = {
        AllowUsers = [ "muse" ];
        PasswordAuthentication = false;
        KbdInteractiveAuthentication = false;
        PermitRootLogin = "no";
        DisableForwarding = true;
      };
    };

    systemd.services.muse-laptop-bridge = {
      description = "Tailnet bridge to the local SSH server, for Muse";
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [
        "network-online.target"
        "sshd.service"
      ];
      # Nothing to run until it is registered or has a key to register with.
      unitConfig.ConditionPathExists = [
        "|/var/lib/private/${identity}"
        "|/etc/muse-laptop-bridge.env"
      ];
      environment = {
        BRIDGE_KEY_FILE = "%S/${identity}";
        BRIDGE_HOSTNAME = "laptop-bridge";
      };
      serviceConfig = {
        ExecStart = lib.getExe bridge;
        EnvironmentFile = "-/etc/muse-laptop-bridge.env";
        Restart = "on-failure";
        RestartSec = 5;

        # Its own throwaway identity, so `muse` cannot read the tailnet keys.
        DynamicUser = true;
        StateDirectory = "muse-laptop-bridge";
        StateDirectoryMode = "0700";
        UMask = "0077";
        CapabilityBoundingSet = "";
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        NoNewPrivileges = true;
        PrivateDevices = true;
        PrivateTmp = true;
        ProtectControlGroups = true;
        ProtectHome = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        ProtectSystem = "strict";
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
          "AF_NETLINK"
        ];
        RestrictNamespaces = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [ "@system-service" ];
      };
    };
  };
}
