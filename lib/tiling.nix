# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE tiling geometry every session shares: the gap and
# the width a new column opens at. Niri, Margo, LeftWM, GNOME (PaperWM),
# Plasma (Karousel and steelbore-plasma-unmax) and COSMIC read these;
# change them here, never in a session's own config.
{
  # Pixels at the screen edge and between windows.
  gap = 8;
  # A new column's share of the screen width, gaps aside: Niri's
  # default-column-width, Margo's scroller_default_proportion, PaperWM's
  # catch-all winprop, and the width steelbore-plasma-unmax gives a new
  # Karousel column (Karousel has no setting of its own).
  columnProportion = 0.5;
}
