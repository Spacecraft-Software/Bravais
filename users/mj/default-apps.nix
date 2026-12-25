# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: default applications
# The consumer side of lib/default-apps.nix; the active choice is one word per
# role in the repo-root default-apps.nix. Nothing here names an application.
{
  lib,
  pkgs,
  steelboreApps,
  rendezvous,
  ...
}:

let
  roles = steelboreApps.roles;
  fm = roles.fileManager;
  inherit (import ../../pkgs { inherit pkgs; }) steelbore-defaults;

  # What a catalog entry's `package = pkgs: …` receives: nixpkgs plus the
  # first-party flake inputs an entry may name. Inputs arrive through
  # extraSpecialArgs (constraint #7 — never an overlay), so they are added
  # here instead; the entry still reads like any nixpkgs app.
  catalogPkgs = pkgs // {
    rendezvous = rendezvous.packages.${pkgs.stdenv.hostPlatform.system}.default;
  };

  # Roles whose app is not already carried by a modules/packages bundle
  # install themselves, so a drop-in (apps/majestic.nix) needs no second
  # edit. Built-in catalog entries leave `package` null precisely because a
  # bundle owns them.
  activePackages = map (r: r.package catalogPkgs) (
    builtins.filter (r: r.package != null) (builtins.attrValues roles)
  );

  # App-private deep-link schemes. These are NOT handler roles and must not
  # become ones: a role owns a MIME list that several apps could fill, whereas
  # `x-scheme-handler/claude` has exactly one possible handler by construction
  # — the app that minted the scheme. The apps self-register these at launch by
  # rewriting mimeapps.list; declaring them here means the `force = true` below
  # overwrites that file with a superset rather than dropping working deep
  # links on every rebuild. Add an entry only for a scheme whose owning app is
  # installed by a modules/packages bundle.
  selfRegisteredSchemes = {
    "x-scheme-handler/antigravity" = "antigravity-hub.desktop";
    "x-scheme-handler/claude" = "com.anthropic.Claude.desktop";
    "x-scheme-handler/codex" = "chatgpt.desktop";
    # Grok Bot registers BOTH of these. `sand` is upstream's pre-release
    # codename -- the .deb still declares Conflicts/Provides/Replaces: sand --
    # and is theirs, not a typo to tidy up. Confirmed self-registering rather
    # than assumed: launching it logs
    #   xdg-mime: .../mimeapps.list.new: Read-only file system
    # as it tries to write the HM-managed file through GIO.
    "x-scheme-handler/grokbot" = "grok-bot.desktop";
    "x-scheme-handler/sand" = "grok-bot.desktop";
  };

  mimeBindings = steelboreApps.mimeDefaults // selfRegisteredSchemes;
in
{
  # ═══════════════════════════════════════════════════════════════════════════
  # MIME defaults — ~/.config/mimeapps.list
  # ═══════════════════════════════════════════════════════════════════════════
  # Read by desktop-agnostic xdg-open / xdg-mime and by the portals, so this
  # holds regardless of which of the six session desktops is active. Home
  # Manager owns the file — do NOT hand-edit it, and do not add a second
  # xdg.mimeApps block elsewhere: they merge silently until the day two of
  # them name the same type, which is an evaluation conflict.
  #
  # To change a handler:  app set <role> <slug>   (then `rebuild`)
  # To see the options:   app candidates <role>
  # Without a rebuild:    steelbore-defaults set <type or role> <app>
  #
  # The bindings are generated from the ROLE's MIME list, never from the
  # application's own MimeType= line. That is the whole point — see the
  # header of lib/default-apps.nix for the x-zerosize case that forced it.
  #
  # `force = true` is load-bearing, not tidiness. Desktop apps rewrite
  # ~/.config/mimeapps.list at runtime through GIO to register their own URL
  # schemes, which replaces HM's symlink with a real file. Without `force`,
  # the next activation displaces that file to mimeapps.list.backup, and the
  # activation AFTER that aborts with "Existing file
  # '…/mimeapps.list.backup' would be clobbered" — a two-rebuild fuse that
  # strands EVERY Home Manager change while `nixos-rebuild` still reports
  # success (see CONSTRAINTS.md #30). Same treatment as the cosmic-term
  # profiles, the VSCode Flatpak override and .gtkrc-2.0.
  xdg.configFile."mimeapps.list".force = true;

  xdg.mimeApps = {
    enable = true;
    defaultApplications = mimeBindings;

    # Also register the active handler as an association, so it ranks first
    # in "Open with" menus instead of merely winning silently as the default.
    associations.added = lib.mapAttrs (_: id: [ id ]) mimeBindings;
  };

  home.packages = activePackages ++ [ steelbore-defaults ];

  # What steelbore-defaults knows the roles, slugs and declared handlers from.
  xdg.configFile."steelbore/default-apps.json".text = builtins.toJSON steelboreApps.registry;

  # After the registry above is linked: drop the temporary choices (`app now`)
  # and those this generation's declarations replace; lasting ones stay. It
  # touches only lines it wrote itself. A failure must not stop the activation,
  # which would strand every other user-level change (CONSTRAINTS.md #30).
  # First, the files of the earlier `app now`, known by their first line.
  home.activation.defaultAppsSync = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
    cfg="''${XDG_CONFIG_HOME:-$HOME/.config}"
    for f in "$cfg"/*-mimeapps.list; do
      if [ -f "$f" ] && [ ! -L "$f" ] \
        && [ "$(head -n 1 "$f")" = ${lib.escapeShellArg steelboreApps.oldAppNowMarker} ]; then
        $DRY_RUN_CMD rm -f "$f"
      fi
    done
    $DRY_RUN_CMD rm -f "$cfg/steelbore/app-now.json"
    unset cfg f
    $DRY_RUN_CMD ${lib.getExe steelbore-defaults} type sync --format human \
      || echo "steelbore-defaults: live choices were not synced; run: steelbore-defaults type sync" >&2
  '';

  xdg.dataFile = {
    # ═══════════════════════════════════════════════════════════════════════════
    # D-BUS — org.freedesktop.FileManager1
    # "Show in folder" in Chromium apps (Opera, Chrome, …) — and the portal's
    # OpenURI.OpenDirectory fallback — resolve the file manager by D-Bus
    # activation of org.freedesktop.FileManager1, NOT via the inode/directory
    # mimeapps default above. The GNOME module ships Nautilus's activation file
    # in the system profile, so Nautilus opened instead.
    # dbus-broker scans $XDG_DATA_HOME/dbus-1/services before XDG_DATA_DIRS
    # (first file claiming a name wins), so this user-level file shadows it.
    # The Exec line is the role's `dbusExec`, which may choose per desktop:
    # cosmic-files' answers with Dolphin under Plasma and Nautilus under
    # GNOME, because its applet also draws COSMIC desktop icons there
    # (lib/default-apps.nix).
    # Reload dbus-broker (or re-login) after switch:
    #   systemctl --user reload dbus-broker.service
    # ═══════════════════════════════════════════════════════════════════════════
    "dbus-1/services/org.freedesktop.FileManager1.service" = lib.mkIf (fm.dbusExec != null) {
      text = ''
        [D-BUS Service]
        Name=org.freedesktop.FileManager1
        Exec=${fm.dbusExec pkgs}
      '';
    };
  };
}
