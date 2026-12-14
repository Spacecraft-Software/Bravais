# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — GNOME Shell extension: the top-left hot corner and
# Super+W open the window overview.
#
# Super alone opens the app grid (the start-overlay-in-application-view
# extension, users/mj/gnome.nix), which it does by replacing
# Overview.toggle() for every caller — the hot corner included, so the
# corner opened the app grid too, and so would GNOME's own toggle-overview
# key. Every other session's corner and Super+W show the windows (Plasma's
# Overview, Niri's overview, COSMIC's workspace overview, Margo's
# toggle_overview, LeftWM's skippy-xd paging; docs/keybindings.md), so
# these should too.
#
# Both go through one function that calls show()/hide() — show() is the
# plain window overview, which the app-grid extension leaves alone — so the
# Super key and the Activities button keep opening the grid:
#   - the corner: HotCorner._toggleOverview() (ui/layout.js, exported since
#     GNOME 45) is replaced by GNOME 51's own body (the fullscreen guard,
#     shouldToggleByCornerOrButton() and the ripple) around that function.
#     A corner binds that method to its pressure barrier when it is built,
#     so the corners are rebuilt (LayoutManager._updateHotCorners(), what
#     GNOME itself runs on a monitor or setting change) after the method is
#     swapped, both ways — or the corners already built keep the old one;
#   - Super+W: a keybinding of this extension's own schema, so the key is
#     a gsettings value like every other GNOME shortcut.
#
# `shell-version` comes from the gnome-shell this is built against, as in
# pkgs/steelbore-gnome-banner. Installed by modules/desktops/gnome.nix and
# enabled from users/mj/gnome.nix.
{
  lib,
  runCommand,
  gnome-shell,
  glib,
}:

let
  steelboreIdentity = import ../../lib/identity.nix;
  uuid = "${steelboreIdentity.id}-overview@${steelboreIdentity.vendorId}";
  schemaId = "org.gnome.shell.extensions.${steelboreIdentity.id}-overview";

  metadata = builtins.toJSON {
    inherit uuid;
    name = "${steelboreIdentity.name} overview";
    description = "The top-left hot corner and Super+W open the window overview, not the app grid.";
    shell-version = [ (lib.versions.major gnome-shell.version) ];
    settings-schema = schemaId;
    url = steelboreIdentity.urls.support;
  };

  schema = ''
    <?xml version="1.0" encoding="UTF-8"?>
    <schemalist>
      <schema id="${schemaId}" path="/org/gnome/shell/extensions/${steelboreIdentity.id}-overview/">
        <key name="toggle-window-overview" type="as">
          <default><![CDATA[['<Super>w']]]></default>
          <summary>Open or close the window overview</summary>
        </key>
      </schema>
    </schemalist>
  '';

  extension = ''
    import Meta from 'gi://Meta';
    import Shell from 'gi://Shell';
    import * as Layout from 'resource:///org/gnome/shell/ui/layout.js';
    import * as Main from 'resource:///org/gnome/shell/ui/main.js';
    import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

    // The window overview, never the app grid: show(), not toggle().
    function toggleWindowOverview() {
        if (Main.overview.visible)
            Main.overview.hide();
        else
            Main.overview.show();
    }

    export default class WindowOverview extends Extension {
        enable() {
            const proto = Layout.HotCorner.prototype;
            this._original = proto._toggleOverview;
            proto._toggleOverview = function () {
                if (this._monitor.inFullscreen && !Main.overview.visible)
                    return;
                if (Main.overview.shouldToggleByCornerOrButton()) {
                    toggleWindowOverview();
                    if (Main.overview.animationInProgress)
                        this._ripples.playAnimation(this._x, this._y);
                }
            };
            Main.layoutManager._updateHotCorners();
            Main.wm.addKeybinding('toggle-window-overview', this.getSettings(),
                Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
                Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
                toggleWindowOverview);
        }

        disable() {
            Main.wm.removeKeybinding('toggle-window-overview');
            if (this._original)
                Layout.HotCorner.prototype._toggleOverview = this._original;
            this._original = null;
            Main.layoutManager._updateHotCorners();
        }
    }
  '';
in
runCommand "steelbore-gnome-overview"
  {
    inherit metadata extension schema;
    passAsFile = [
      "metadata"
      "extension"
      "schema"
    ];
    nativeBuildInputs = [ glib ];
    passthru.extensionUuid = uuid;
    meta = {
      description = "GNOME Shell extension: the hot corner and Super+W open the window overview";
      license = lib.licenses.gpl3Plus;
      platforms = lib.platforms.linux;
    };
  }
  ''
    dir="$out/share/gnome-shell/extensions/${uuid}"
    mkdir -p "$dir/schemas"
    cp "$metadataPath" "$dir/metadata.json"
    cp "$extensionPath" "$dir/extension.js"
    cp "$schemaPath" "$dir/schemas/${schemaId}.gschema.xml"
    glib-compile-schemas --strict "$dir/schemas"
  ''
