# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Desktop Environments Module Entry Point
{
  imports = [
    ./gnome.nix
    ./cosmic.nix
    ./cosmic-unmax.nix
    ./plasma.nix
    ./shared.nix
    ./menu.nix
    ./dropdown-terminal.nix
    ./clipboard-history.nix
    ./niri.nix
    ./niri-unmax.nix
    ./margo.nix
    ./ratspace.nix
    ./mouse-workspace-nav.nix
    ./leftwm.nix
    ./assertions.nix
  ];
}
