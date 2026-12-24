# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — rmpd, the music server behind rmpc
#
# rmpc is only a client: it needs an MPD-protocol server. rmpd (Rust,
# pkgs/rmpd) serves ~/Music on 127.0.0.1:6600, which is rmpc's default, so
# rmpc needs no config of its own.
#
# rmpc's YouTube feature does not work against rmpd: rmpc queues a download by
# its full path, and rmpd 0.22 only adds songs by their path inside the music
# library. ytermusic and sonora play YouTube instead.
{ pkgs, ... }:

let
  rmpd = (import ../../pkgs { inherit pkgs; }).rmpd;
  config = (pkgs.formats.toml { }).generate "rmpd.toml" {
    general.music_directory = "~/Music";
    network = {
      bind_address = "127.0.0.1";
      port = 6600;
      zeroconf_enabled = false; # loopback only, so nothing to advertise
    };
    output = [
      {
        name = "PipeWire";
        type = "pipewire";
      }
    ];
  };
in
{
  systemd.user.services.rmpd = {
    Unit = {
      Description = "rmpd music server";
      After = [ "pipewire.service" ];
    };
    Service = {
      Type = "notify";
      ExecStart = "${rmpd}/bin/rmpd --config ${config} --stdout";
      Restart = "on-failure";
    };
    Install.WantedBy = [ "default.target" ];
  };
}
