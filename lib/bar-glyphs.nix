# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE glyphs the bars draw beside their monitors: cpu,
# ram and the network rate's download and upload (docs/keybindings.md,
# "Bars"). Nerd Font codepoints, read by every bar that draws them:
#
#   the eww bars      users/mj/eww.nix (Niri, Margo) and
#                     modules/desktops/leftwm.nix (LeftWM), through `printf`
#   Plasma (KVitals)  SVGs drawn from the same glyphs (pkgs/steelbore-bar-icons),
#                     put in place of KVitals' own icons by users/mj/plasma.nix
#
# `printf` is the codepoint's UTF-8 as the escape the yuck files pass to
# printf(1): yuck string literals do not parse \uXXXX. `kvitals` is the
# bundled KVitals icon the glyph stands in for.
{
  cpu = {
    codepoint = "F4BC"; # nf-oct-cpu
    printf = ''\\xEF\\x92\\xBC'';
    kvitals = "cpu-symbolic";
  };
  ram = {
    codepoint = "EFC5"; # nf-fa-memory
    printf = ''\\xEE\\xBF\\x85'';
    kvitals = "memory-symbolic";
  };
  netDown = {
    codepoint = "F06F4"; # nf-md-download_network
    printf = ''\\xF3\\xB0\\x9B\\xB4'';
    kvitals = "network-download-symbolic";
  };
  netUp = {
    codepoint = "F06F6"; # nf-md-upload_network
    printf = ''\\xF3\\xB0\\x9B\\xB6'';
    kvitals = "network-upload-symbolic";
  };
}
