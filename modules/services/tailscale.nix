# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Tailscale mesh VPN
#
# Signing in is manual, once per machine:
#   sudo tailscale up --ssh --netfilter-mode=off
# No auth key is kept in Nix.
#
# Both flags matter at sign-in. By default Tailscale inserts an iptables rule
# accepting everything on tailscale0 ahead of the NixOS firewall; with netfilter
# mode off, tailnet peers reach only the ports the NixOS firewall opens. The
# one exception is Tailscale SSH: tailscaled answers port 22 on the tailnet
# itself, before the firewall, so only the tailnet policy limits it. The
# same flags are re-applied by tailscaled-set on every daemon start, but a
# sign-in without them leaves Tailscale's rule in place until then.
{
  config,
  lib,
  ...
}:

{
  options.steelbore.services.tailscale = {
    enable = lib.mkEnableOption "Tailscale mesh VPN with Tailscale SSH";
  };

  config = lib.mkIf config.steelbore.services.tailscale.enable {
    services.tailscale = {
      enable = true;
      openFirewall = true; # UDP port for direct peer connections
      useRoutingFeatures = "client"; # lets exit nodes and subnet routes work
      extraSetFlags = [
        "--ssh" # Tailscale SSH: tailnet only, access set by the tailnet policy
        "--netfilter-mode=off" # leave tailnet traffic to the NixOS firewall
      ];
    };
  };
}
