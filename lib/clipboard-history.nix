# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — THE clipboard history of the window-manager sessions
# (Niri, Margo, LeftWM): Ringboard, opened with Super+Ctrl+V as GNOME's
# Clipboard Indicator and Plasma's Klipper are (docs/keybindings.md).
#
# Ringboard is a server that keeps the history (a systemd user unit,
# modules/desktops/clipboard-history.nix), a watcher per display server that
# feeds it (started by each session, so it ends with the session), and
# clients. nixpkgs builds it once per display server and both builds carry
# the same command names, so the Wayland build is installed whole and the
# X11 build contributes only its watcher and, renamed, its GUI.
{
  # The GUI's app id (Wayland) and WM_CLASS (X11): `with_app_id` in
  # ringboard's egui/src/main.rs.
  appId = "ringboard-egui";
  # Its window title, "Ringboard v<version>", for a rule that matches it on
  # X11 should the class differ.
  titleRegex = "^Ringboard v.*$";
  # `toggle` reopens a running, hidden GUI instead of starting a second one.
  waylandGui = "ringboard-egui";
  x11Gui = "ringboard-egui-x11";
  waylandWatcher = "ringboard-wayland";
  x11Watcher = "ringboard-x11";
}
