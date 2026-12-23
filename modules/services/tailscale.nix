# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Tailscale mesh VPN
#
# Signing in is manual, once per machine: `sudo tailscale up`. No auth key is
# kept in Nix. tailscale0 is not a trusted interface, so the firewall still
# filters what tailnet peers can reach on this machine.
{
  config,
  lib,
  ...
}:

{
  options.steelbore.services.tailscale = {
    enable = lib.mkEnableOption "Tailscale mesh VPN (tailscaled and the CLI)";
  };

  config = lib.mkIf config.steelbore.services.tailscale.enable {
    services.tailscale = {
      enable = true;
      openFirewall = true; # UDP port for direct peer connections
      useRoutingFeatures = "client"; # lets exit nodes and subnet routes work
    };
  };
}
