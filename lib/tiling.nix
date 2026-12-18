# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE tiling geometry every session shares: the gap and
# the width a new column opens at. Niri, Margo, LeftWM, GNOME (Pop Shell),
# Plasma (Krohnkite) and COSMIC read the gap; the column width is for the
# scrolling layouts (Niri, Margo's scroller, the switched-off PaperWM);
# change them here, never in a session's own config.
{
  # Pixels at the screen edge and between windows.
  gap = 8;
  # A new column's share of the screen width, gaps aside: Niri's
  # default-column-width, Margo's scroller_default_proportion and PaperWM's
  # catch-all winprop.
  columnProportion = 0.5;
}
