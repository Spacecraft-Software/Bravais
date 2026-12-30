# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Multimedia Players and Processing Tools
{
  config,
  lib,
  pkgs,
  sonora,
  rendezvous,
  ...
}:

{
  options.steelbore.packages.multimedia = {
    enable = lib.mkEnableOption "Multimedia players and processing tools";
  };

  config = lib.mkIf config.steelbore.packages.multimedia.enable {
    environment.systemPackages = with pkgs; [
      # Video Players
      # mpv with its umpv swapped for Rendezvous' shim (R-407). The overlay
      # function is applied to this one package, never to pkgs (constraint #7).
      (rendezvous.overlays.umpv-rendezvous { } pkgs).mpv
      rendezvous.packages.${pkgs.stdenv.hostPlatform.system}.default # Rust -- Single mpv window for every file (first-party)
      # vlc → Flatpak: org.videolan.VLC (large source build on march configs)
      cosmic-player # Rust — COSMIC player

      # Audio Players (Rust preferred)
      amberol # Rust — Local music
      sonora.packages.${pkgs.stdenv.hostPlatform.system}.default # Rust — Streaming and local music (upstream flake)
      termusic # Rust — TUI music
      rmpc # Rust — TUI MPD client; its server is rmpd (users/mj/music.nix)
      ytermusic # Rust — TUI YouTube Music
      (import ../../pkgs { inherit pkgs; }).youtui # Rust — TUI and CLI YouTube Music
      ncspot # Rust — Spotify TUI
      psst # Rust — Spotify GUI
      shortwave # Rust — Internet radio

      # Image Viewers (Rust preferred)
      loupe # Rust — Image viewer
      viu # Rust — CLI image viewer
      emulsion # Rust — Image viewer
      oculante # Rust — Image viewer with editing tools
      (import ../../pkgs { inherit pkgs; }).lightningview # Rust — Image viewer/browser

      # Photo Managers
      (import ../../pkgs { inherit pkgs; }).lap # Rust + Vue — Photo library (Tauri)
      (import ../../pkgs { inherit pkgs; }).pic # Rust — Photo manager/editor (GTK 4)

      # Audio Recognition
      mousai # Rust — Song identification

      # Audio Mixers / Output Switchers (PipeWire; Niri has no audio applet)
      # Rust — TUI and CLI PipeWire mixer (switch sinks, move streams), our fork;
      # also installed as `audio-mixer`
      (import ../../pkgs { inherit pkgs; }).wiremix
      pavucontrol # GTK — GUI volume / output-device control

      # Processing (Rust preferred)
      rav1e # Rust — AV1 encoder
      gifski # Rust — GIF encoder
      oxipng # Rust — PNG optimizer
      video-trimmer # Rust — Video trimmer
      ffmpeg
      imagemagick # C — Image conversion/composition suite
      exiftool # Perl — Read/write image and media metadata

      # Downloaders
      yt-dlp
    ];
  };
}
