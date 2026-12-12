# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE wallpaper Niri, Margo and LeftWM show at login, as a
# path relative to the user's home directory: the image library `dir` and
# the image `name` in it.
#
# `wall-y set <image>` (pkgs/wall-y) rewrites `name` and nothing else, and
# reads `dir` back; keep both as plain one-line string literals. Changing it
# by hand is one edit to `name`, then a rebuild.
#
# The images are loose files, not Nix-managed: the Branding repo keeps its
# wallpapers untracked, so there is no store path to point at. Each session
# falls back to a solid `background`-role fill when the file is missing.
rec {
  dir = "Pictures/Wallpapers/Steelbore";
  name = "Gemini_Generated_Image_ee47seee47seee47.jpeg";
  file = "${dir}/${name}";
}
