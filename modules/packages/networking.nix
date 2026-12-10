# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Networking and Internet Tools
{
  config,
  lib,
  pkgs,
  adguardSrc,
  rqbitSrc,
  ...
}:

let
  # Packages from flake inputs that nixpkgs lacks: AdGuard CLI and its GTK
  # front end, and rqbit's desktop app.
  inputPkgs = import ../../pkgs {
    inherit pkgs;
    adguard = adguardSrc;
    rqbit = rqbitSrc;
  };
in
{
  options.steelbore.packages.networking = {
    enable = lib.mkEnableOption "Networking and internet tools";
  };

  config = lib.mkIf config.steelbore.packages.networking.enable {
    # AdGuard VPN CLI is deliberately NOT in this bundle. It lives in
    # modules/services/adguardvpn.nix (steelbore.services.adguardvpn), which
    # owns the package, the SCRIPT-mode route script and the steelbore-vpn
    # teardown helper as one subject -- they drifted apart while the package sat
    # here and the routing advice existed only as a comment beside it.
    #
    # Note `adguardhome` below is a DIFFERENT product: a DNS blocker, not a VPN.
    # So is `adguard-cli`: AdGuard's ad blocker, a local filtering proxy.
    environment.systemPackages = with pkgs; [
      # Network Management
      impala # Rust — TUI for iwd
      iwd

      # HTTP Clients (Rust preferred)
      xh # Rust — curl replacement
      monolith # Rust — webpage archiver
      curlFull
      wget2

      # Diagnostics (Rust preferred)
      gping # Rust — Graphical ping
      trippy # Rust — Network diagnostic
      lychee # Rust — Link checker
      rustscan # Rust — Port scanner
      sniffglue # Rust — Packet sniffer
      bandwhich # Rust — Bandwidth monitor
      rustnet # Rust — Per-connection network monitor (TUI); capabilities below

      # GUI Applications
      sniffnet # Rust — Network monitor
      mullvad-vpn # Rust — VPN client
      rqbit # Rust — BitTorrent client (CLI + web UI)
      inputPkgs.rqbit-desktop # Rust — rqbit's desktop app (Tauri; pkgs/rqbit-desktop)

      # Download Managers
      aria2
      uget

      # Chat / IRC
      halloy # Rust + iced — modern multi-server IRCv3 client (GUI)
      tiny # Rust + crossterm — minimal multi-server IRC client (TUI)

      # Clipboard
      wl-clipboard
      wl-clipboard-rs # Rust
      clipse # Go -- clipboard history TUI; records only while `clipse -listen` runs

      # DNS & Services
      dnsmasq
      atftp
      adguardhome
      inputPkgs.adguard-cli # Closed source — AdGuard ad blocker, filtering proxy (pkgs/adguard-cli)
      inputPkgs.adguard-ui # Rust — GTK 4 front end for AdGuard CLI (pkgs/adguard-ui)
    ];

    # rustnet captures packets and reads per-process sockets through eBPF, so
    # it needs exactly the three capabilities its README names. A wrapper
    # grants them, instead of running it as root; /run/wrappers/bin is first
    # in PATH, so a bare `rustnet` (the eww bars' network monitor click) runs
    # this copy. Only the wheel group may execute it: packet capture reads
    # every user's traffic.
    security.wrappers.rustnet = {
      source = lib.getExe pkgs.rustnet;
      owner = "root";
      group = "wheel";
      permissions = "u+rx,g+x";
      capabilities = "cap_net_raw,cap_bpf,cap_perfmon+eip";
    };
  };
}
