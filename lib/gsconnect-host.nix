# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — GSConnect's native-messaging host manifest
#
# THE manifest the GSConnect browser extension needs to reach the GSConnect
# service: GSConnect's own `.google.in` template, filled in. Read by
# modules/desktops/gnome.nix (system-wide, for Chrome and Brave) and
# users/mj/browser-integration.nix (per profile, for Edge and BrowserOS).
#
# Chrome and Brave get it only system-wide. GSConnect, installed as a
# system extension, deletes its manifest from ~/.config/google-chrome,
# ~/.config/BraveSoftware/Brave-Browser and the Chromium folders every time
# it starts (utils/setup.js, `installService`, the `!Config.IS_USER`
# branch), so a per-profile link there is gone a few seconds after login
# (found 2026-12-18: Edge's link survived, Chrome's and Brave's did not).
# It never touches /etc, ~/.config/microsoft-edge or ~/.config/browser-claw.
pkgs:

let
  gsconnect = pkgs.gnomeExtensions.gsconnect;
in
{
  name = "org.gnome.shell.extensions.gsconnect";
  manifest = builtins.toJSON {
    name = "org.gnome.shell.extensions.gsconnect";
    description = "Native messaging host for GSConnect WebExtension";
    path = "${gsconnect}/share/gnome-shell/extensions/${gsconnect.extensionUuid}/service/nativeMessagingHost.js";
    type = "stdio";
    allowed_origins = [ "chrome-extension://jfnifeihccihocjbfcfhicmmgpjicaec/" ];
  };
}
