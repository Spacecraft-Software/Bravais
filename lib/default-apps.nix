# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore default-application registry — the single canonical source for
# "which program handles what".
#
# The problem this exists to solve: an application's own `.desktop` entry is
# not a reliable statement of what it can open. `com.system76.CosmicEdit.desktop`
# declares `MimeType=text/plain;` and nothing else, while gedit declares
# `text/plain;application/x-zerosize;`. A zero-byte file — exactly what a file
# manager's "New file" creates — is `application/x-zerosize`, which is NOT a
# subclass of `text/plain`, so a `text/plain` default does not cascade to it.
# The type falls through to desktop-entry cache ordering and an arbitrary
# editor wins.
#
# So here the ROLE owns the MIME list, not the application. Whichever editor
# is selected inherits the complete set, even when its own `.desktop`
# under-declares. Selecting a different one is one word in ./default-apps.nix.
#
# Only builtins are used — no `pkgs`, no nixpkgs `lib`. That keeps the
# `app-registry` flake output cheap to evaluate (it never touches a system
# config), the same way lib/palette.nix stays builtins-only.
#
# Usage:  import ./lib/default-apps.nix {
#           selection = import ./default-apps.nix;
#           localApps = { majestic = import ./apps/majestic.nix; };
#         }
{
  selection,
  localApps ? { },
}:

let
  # ---------------------------------------------------------------------
  # Roles — the handler slots, and the MIME types each one owns.
  # ---------------------------------------------------------------------
  # A role's `mimeTypes` is bound wholesale to whatever app fills it. An
  # entry may narrow the list (see `mimeTypes` on a catalog entry) when it
  # genuinely cannot open everything, but it must never be left to the
  # app's own MimeType= line: that is the bug described at the top.
  roleDefs = {
    editor = {
      description = "GUI text editor — what double-clicking a text file opens";
      mimeTypes = [
        "text/plain"
        # The reason this file exists. An empty file is x-zerosize, and it
        # is not a subclass of text/plain, so it needs its own binding.
        "application/x-zerosize"
        "text/markdown"
        "text/x-markdown"
        "text/x-nix"
        "text/x-shellscript"
        "application/x-shellscript"
        "text/x-python"
        "application/json"
        "application/xml"
        "text/xml"
        "text/csv"
        "text/x-log"
        "text/x-c"
        "text/x-c++src"
        "text/x-chdr"
        "text/x-rust"
        "text/x-toml"
        "application/toml"
        "text/x-yaml"
        "application/x-yaml"
        "text/x-makefile"
        "text/x-tex"
        "text/x-sql"
        "text/x-lua"
        "text/x-go"
        "text/x-java"
        "text/javascript"
        "text/css"
        "text/x-diff"
        "text/x-patch"
        "text/x-scheme"
        "text/x-ruby"
        "text/x-perl"
      ];
    };

    browser = {
      description = "Web browser — HTML documents and http(s) links";
      mimeTypes = [
        "text/html"
        "application/xhtml+xml"
        # As some browsers spell it in their own MimeType= line.
        "application/xhtml_xml"
        "application/rss+xml"
        "application/rdf+xml"
        "x-scheme-handler/http"
        "x-scheme-handler/https"
        "x-scheme-handler/about"
        "x-scheme-handler/unknown"
      ];
    };

    fileManager = {
      # `inode/directory` alone is not enough: Chromium's "Show in folder"
      # and the portal's OpenURI.OpenDirectory resolve by D-Bus activation
      # of org.freedesktop.FileManager1. The entry's `dbusExec` covers that
      # half; users/mj/default-apps.nix writes the service file.
      description = "GUI file manager — directories, and the FileManager1 bus name";
      mimeTypes = [ "inode/directory" ];
    };

    imageViewer = {
      description = "Image viewer";
      mimeTypes = [
        "image/png"
        "image/jpeg"
        "image/gif"
        "image/webp"
        "image/bmp"
        "image/tiff"
        "image/svg+xml"
        "image/avif"
        "image/heic"
        "image/jxl"
        "image/jp2"
        "image/vnd.microsoft.icon"
        "image/x-tga"
        "image/x-exr"
        "application/vnd.adobe.photoshop" # PSD
        "image/x-adobe-dng" # RAW
        "image/x-canon-cr2"
        "image/x-nikon-nef"
        "image/x-sony-arw"
        "image/x-fuji-raf"
      ];
    };

    # The next five have no environment variable or D-Bus name; they exist
    # because a type nobody declares is not left alone. COSMIC Files opens it
    # with the first claimant BY NAME, and every Chromium browser claims
    # application/pdf, so PDF files opened in Brave (constraint #69).
    pdfViewer = {
      description = "PDF viewer";
      mimeTypes = [ "application/pdf" ];
    };

    mailClient = {
      description = "Mail client — mailto: links";
      mimeTypes = [ "x-scheme-handler/mailto" ];
    };

    archiveManager = {
      description = "Archive manager — zip, tar, 7z and the like";
      mimeTypes = [
        "application/zip"
        "application/x-tar"
        "application/gzip"
        "application/x-compressed-tar"
        "application/x-bzip"
        "application/x-bzip2"
        "application/x-bzip-compressed-tar"
        "application/x-bzip2-compressed-tar"
        "application/x-xz"
        "application/x-xz-compressed-tar"
        "application/x-lzma"
        "application/x-lzma-compressed-tar"
        "application/zstd"
        "application/x-zstd-compressed-tar"
        "application/x-7z-compressed"
        "application/vnd.rar"
        "application/x-rar"
        "application/x-cpio"
      ];
    };

    videoPlayer = {
      description = "Video player";
      mimeTypes = [
        "video/mp4"
        "video/x-m4v"
        "video/mpeg"
        "video/webm"
        "video/ogg"
        "video/x-matroska"
        "video/x-msvideo"
        "video/quicktime"
        "video/x-ms-wmv"
        "video/x-flv"
        "video/3gpp"
        "video/3gpp2"
        "video/mp2t"
      ];
    };

    audioPlayer = {
      description = "Audio player";
      mimeTypes = [
        "audio/mpeg"
        "audio/mp4"
        "audio/aac"
        "audio/flac"
        "audio/ogg"
        "audio/x-vorbis+ogg"
        "audio/x-opus+ogg"
        "audio/webm"
        "audio/x-wav"
        "audio/vnd.wave"
        "audio/x-aiff"
        "audio/x-matroska"
        "audio/x-ms-wma"
      ];
    };

    termEditor = {
      # No MIME types by design: this role drives $EDITOR / $VISUAL, the
      # `edit` alias in Nushell and Ion, and git's core.editor. It is
      # deliberately separate from `editor` — what $EDITOR runs and what a
      # double-click opens are different questions.
      description = "Terminal editor — \$EDITOR / \$VISUAL / git core.editor";
      mimeTypes = [ ];
    };
  };

  # ---------------------------------------------------------------------
  # Catalog — the built-in entries, keyed by slug.
  # ---------------------------------------------------------------------
  # Required: name, role, desktopId (use "" for a role with no MIME types).
  # Optional:
  #   package   pkgs -> drv   installed by users/mj/default-apps.nix when this
  #                           entry is active. `null` means "already carried by
  #                           a modules/packages bundle" — the common case, and
  #                           why most built-ins leave it null.
  #   exec      pkgs -> str   shell command for env vars ($EDITOR, $BROWSER).
  #                           A function, so the registry JSON never evaluates
  #                           it and stays pkgs-free.
  #   dbusExec  pkgs -> str   Exec= line for org.freedesktop.FileManager1.
  #   mimeTypes [ str ]       narrows the role's list for an app that cannot
  #                           open all of it.
  catalog = {
    # ── editor ──────────────────────────────────────────────────────────
    cosmic-edit = {
      name = "COSMIC Text Editor";
      role = "editor";
      desktopId = "com.system76.CosmicEdit.desktop";
      exec = pkgs: "${pkgs.cosmic-edit}/bin/cosmic-edit";
    };
    gnome-text-editor = {
      name = "GNOME Text Editor";
      role = "editor";
      # Arrives with services.desktopManager.gnome, not a bundle.
      desktopId = "org.gnome.TextEditor.desktop";
      exec = pkgs: "${pkgs.gnome-text-editor}/bin/gnome-text-editor";
    };
    gedit = {
      name = "gedit";
      role = "editor";
      desktopId = "org.gnome.gedit.desktop";
      exec = pkgs: "${pkgs.gedit}/bin/gedit";
    };
    zed = {
      name = "Zed";
      role = "editor";
      desktopId = "dev.zed.Zed.desktop";
      exec = pkgs: "${pkgs.zed-editor}/bin/zeditor";
    };
    lapce = {
      name = "Lapce";
      role = "editor";
      desktopId = "lapce.desktop";
      exec = pkgs: "${pkgs.lapce}/bin/lapce";
    };
    vscode = {
      name = "Visual Studio Code";
      role = "editor";
      # Flatpak (modules/packages/flatpak.nix), not a Nix package here.
      desktopId = "com.visualstudio.code.desktop";
      exec = _: "flatpak run com.visualstudio.code";
    };
    # VSCodium ships twice (modules/packages/editors.nix and flatpak.nix), and
    # the two keep separate settings, so each copy is its own entry.
    vscodium = {
      name = "VSCodium";
      role = "editor";
      desktopId = "codium.desktop";
      # Bare name, not `${pkgs.vscodium}`: the installed copy is unstable's
      # vscodium-fhs wrapped with the keyring flag in editors.nix, and naming
      # stable's package here would pull in a second, unwrapped build.
      exec = _: "codium";
    };
    vscodium-flatpak = {
      name = "VSCodium (Flatpak)";
      role = "editor";
      desktopId = "com.vscodium.codium.desktop";
      exec = _: "flatpak run com.vscodium.codium";
    };
    kate = {
      name = "Kate";
      role = "editor";
      desktopId = "org.kde.kate.desktop";
      exec = pkgs: "${pkgs.kdePackages.kate}/bin/kate";
    };
    kwrite = {
      name = "KWrite";
      role = "editor";
      desktopId = "org.kde.kwrite.desktop";
      exec = pkgs: "${pkgs.kdePackages.kate}/bin/kwrite";
    };

    # ── browser ─────────────────────────────────────────────────────────
    chrome = {
      name = "Google Chrome";
      role = "browser";
      # nixpkgs (modules/packages/browsers.nix). The package also ships a
      # com.google.Chrome.desktop, the old Flatpak's id; this is the one
      # matching the window's app id.
      desktopId = "google-chrome.desktop";
      exec = _: "google-chrome-stable";
    };
    brave = {
      name = "Brave";
      role = "browser";
      desktopId = "brave-browser.desktop";
      exec = _: "brave";
    };
    edge = {
      name = "Microsoft Edge";
      role = "browser";
      desktopId = "microsoft-edge.desktop";
      exec = _: "microsoft-edge-stable";
    };
    opera = {
      name = "Opera";
      role = "browser";
      desktopId = "com.opera.Opera.desktop";
      exec = _: "flatpak run com.opera.Opera";
    };
    browseros = {
      name = "BrowserOS";
      role = "browser";
      # Vendored AppImage wrapper, inline in modules/packages/browsers.nix.
      desktopId = "browseros.desktop";
      exec = _: "browseros";
    };

    # ── fileManager ─────────────────────────────────────────────────────
    cosmic-files = {
      name = "COSMIC Files";
      role = "fileManager";
      desktopId = "com.system76.CosmicFiles.desktop";
      exec = pkgs: "${pkgs.cosmic-files}/bin/cosmic-files";
      # The applet, not the main binary: it is what claims the bus name and
      # spawns `cosmic-files <uri>` on ShowItems / ShowFolders. It also
      # always draws COSMIC's desktop icons for ~/Desktop; inside Plasma that
      # layer sat above every window and showed the `.directory` file
      # Plasma's desktop:/ worker writes there. So each desktop with a file
      # manager of its own gets that one back (by XDG_CURRENT_DESKTOP):
      # Dolphin's daemon under Plasma (KDE), Nautilus under GNOME. COSMIC,
      # Niri, Margo and LeftWM keep COSMIC Files.
      dbusExec =
        pkgs:
        toString (
          pkgs.writeShellScript "steelbore-filemanager1" ''
            case ":''${XDG_CURRENT_DESKTOP:-}:" in
              *:KDE:*) exec ${pkgs.kdePackages.dolphin}/bin/dolphin --daemon ;;
              *:GNOME:*) exec ${pkgs.nautilus}/bin/nautilus --gapplication-service ;;
            esac
            exec ${pkgs.cosmic-files}/bin/cosmic-files-applet
          ''
        );
    };
    nautilus = {
      name = "Files (Nautilus)";
      role = "fileManager";
      desktopId = "org.gnome.Nautilus.desktop";
      exec = pkgs: "${pkgs.nautilus}/bin/nautilus";
      dbusExec = pkgs: "${pkgs.nautilus}/bin/nautilus --gapplication-service";
    };

    # ── imageViewer ─────────────────────────────────────────────────────
    oculante = {
      name = "Oculante";
      role = "imageViewer";
      desktopId = "oculante.desktop";
      exec = pkgs: "${pkgs.oculante}/bin/oculante";
    };
    loupe = {
      name = "Loupe";
      role = "imageViewer";
      desktopId = "org.gnome.Loupe.desktop";
      exec = pkgs: "${pkgs.loupe}/bin/loupe";
      # No PSD, no camera RAW.
      mimeTypes = [
        "image/png"
        "image/jpeg"
        "image/gif"
        "image/webp"
        "image/bmp"
        "image/tiff"
        "image/svg+xml"
        "image/avif"
        "image/heic"
        "image/jxl"
        "image/vnd.microsoft.icon"
      ];
    };
    gwenview = {
      name = "Gwenview";
      role = "imageViewer";
      desktopId = "org.kde.gwenview.desktop";
      exec = pkgs: "${pkgs.kdePackages.gwenview}/bin/gwenview";
    };
    feh = {
      name = "feh";
      role = "imageViewer";
      desktopId = "feh.desktop";
      exec = pkgs: "${pkgs.feh}/bin/feh";
      mimeTypes = [
        "image/png"
        "image/jpeg"
        "image/gif"
        "image/webp"
        "image/bmp"
        "image/tiff"
      ];
    };

    # ── pdfViewer ─────────────────────────────────────────────────────────
    cosmic-reader = {
      name = "COSMIC Reader";
      role = "pdfViewer";
      # Arrives with services.desktopManager.cosmic, not a bundle.
      desktopId = "com.system76.CosmicReader.desktop";
    };
    pdfcraft = {
      name = "PdfCraft";
      role = "pdfViewer";
      # Flatpak, installed by hand.
      desktopId = "ai.storyteller.pdfcraft.desktop";
    };
    okular = {
      name = "Okular";
      role = "pdfViewer";
      # Okular has one entry per format; this is the one that claims PDF.
      desktopId = "okularApplication_pdf.desktop";
    };
    papers = {
      name = "Papers";
      role = "pdfViewer";
      # Arrives with services.desktopManager.gnome.
      desktopId = "org.gnome.Papers.desktop";
    };

    # ── mailClient ────────────────────────────────────────────────────────
    tuta = {
      name = "Tuta Mail";
      role = "mailClient";
      # Flatpak (modules/packages/flatpak.nix), as is Wavebox.
      desktopId = "com.tutanota.Tutanota.desktop";
    };
    wavebox-mail = {
      name = "Wavebox";
      role = "mailClient";
      desktopId = "io.wavebox.Wavebox.desktop";
    };

    # ── archiveManager ────────────────────────────────────────────────────
    ark = {
      name = "Ark";
      role = "archiveManager";
      # Arrives with Plasma (modules/desktops/plasma.nix).
      desktopId = "org.kde.ark.desktop";
    };
    nautilus-archives = {
      name = "Files (Nautilus)";
      role = "archiveManager";
      # A slug fills one role, hence the second entry. It extracts beside
      # the archive instead of showing what is in it.
      desktopId = "org.gnome.Nautilus.desktop";
    };

    # ── videoPlayer ───────────────────────────────────────────────────────
    cosmic-player = {
      name = "COSMIC Player";
      role = "videoPlayer";
      desktopId = "com.system76.CosmicPlayer.desktop";
    };
    mpv = {
      name = "mpv";
      role = "videoPlayer";
      desktopId = "mpv.desktop";
    };
    rendezvous = {
      name = "mpv (Rendezvous)";
      role = "videoPlayer";
      # One mpv for everything: a second file joins the running player's
      # playlist instead of opening another window. Shares umpv's socket.
      # mpv itself comes from modules/packages/multimedia.nix.
      desktopId = "rendezvous.desktop";
      package = pkgs: pkgs.rendezvous;
    };
    vlc = {
      name = "VLC";
      role = "videoPlayer";
      # Flatpak (modules/packages/flatpak.nix).
      desktopId = "org.videolan.VLC.desktop";
    };

    # ── audioPlayer ───────────────────────────────────────────────────────
    cosmic-player-audio = {
      name = "COSMIC Player";
      role = "audioPlayer";
      desktopId = "com.system76.CosmicPlayer.desktop";
    };
    amberol = {
      name = "Amberol";
      role = "audioPlayer";
      desktopId = "io.bassi.Amberol.desktop";
    };
    mpv-audio = {
      name = "mpv";
      role = "audioPlayer";
      desktopId = "mpv.desktop";
    };
    rendezvous-audio = {
      name = "mpv (Rendezvous)";
      role = "audioPlayer";
      desktopId = "rendezvous.desktop";
      package = pkgs: pkgs.rendezvous;
    };
    vlc-audio = {
      name = "VLC";
      role = "audioPlayer";
      desktopId = "org.videolan.VLC.desktop";
    };

    # ── termEditor ──────────────────────────────────────────────────────
    msedit = {
      name = "Microsoft Edit";
      role = "termEditor";
      desktopId = "";
      exec = pkgs: "${pkgs.msedit}/bin/edit";
    };
    helix = {
      name = "Helix";
      role = "termEditor";
      desktopId = "";
      exec = pkgs: "${pkgs.helix}/bin/hx";
    };
    nvim = {
      name = "Neovim";
      role = "termEditor";
      desktopId = "";
      exec = pkgs: "${pkgs.neovim}/bin/nvim";
    };
    vim = {
      name = "Vim";
      role = "termEditor";
      desktopId = "";
      exec = pkgs: "${pkgs.vim}/bin/vim";
    };
  };

  # ---------------------------------------------------------------------
  # Merge in ./apps/<slug>.nix — a drop-in shadows a built-in of the same
  # name, mirroring how ./themes/<slug>.nix shadows a registered palette.
  # ---------------------------------------------------------------------
  merged = catalog // localApps;

  sourceOf = slug: if localApps ? ${slug} then "local" else "builtin";

  roleNames = builtins.attrNames roleDefs;
  slugs = builtins.attrNames merged;

  commaList = xs: builtins.concatStringsSep ", " (builtins.sort builtins.lessThan xs);

  # ---------------------------------------------------------------------
  # Validation — fail at eval time with a message that names the fix.
  # ---------------------------------------------------------------------
  checkEntry =
    slug:
    let
      e = merged.${slug};
      need =
        field:
        if e ? ${field} then
          true
        else
          throw "default-apps: '${slug}' is missing the required field '${field}' (needed: name, role, desktopId)";
    in
    if !(need "name" && need "role" && need "desktopId") then
      throw "unreachable"
    else if !(builtins.elem e.role roleNames) then
      throw "default-apps: '${slug}' declares the unknown role '${e.role}' — known roles: ${commaList roleNames}"
    else
      slug;

  checkedSlugs = map checkEntry slugs;

  candidatesFor = role: builtins.filter (s: merged.${s}.role == role) checkedSlugs;

  resolveRole =
    role:
    let
      slug =
        if selection ? ${role} then
          selection.${role}
        else
          throw "default-apps: ./default-apps.nix does not name an app for the role '${role}' — add `${role} = \"<slug>\";`";
      cand = candidatesFor role;
      # Routed through checkEntry so a malformed entry fails here, not later
      # and only if something happens to force the catalog.
      e = merged.${checkEntry slug};
    in
    if !(merged ? ${slug}) then
      throw "default-apps: unknown app '${slug}' for role '${role}' — registered: ${commaList cand} (or drop a definition in ./apps/${slug}.nix)"
    else if e.role != role then
      throw "default-apps: '${slug}' fills the role '${e.role}', not '${role}' — for '${role}' choose one of: ${commaList cand}"
    else
      {
        inherit slug role;
        inherit (e) name desktopId;
        source = sourceOf slug;
        package = e.package or null;
        exec = e.exec or null;
        dbusExec = e.dbusExec or null;
        mimeTypes = e.mimeTypes or roleDefs.${role}.mimeTypes;
        inherit (roleDefs.${role}) description;
      };

  # Every role named in ./default-apps.nix must be a real role.
  unknownSelected = builtins.filter (r: !(builtins.elem r roleNames)) (builtins.attrNames selection);

  roles =
    if unknownSelected != [ ] then
      throw "default-apps: ./default-apps.nix names the unknown role(s) ${commaList unknownSelected} — known roles: ${commaList roleNames}"
    else
      builtins.listToAttrs (
        map (r: {
          name = r;
          value = resolveRole r;
        }) roleNames
      );

  # ---------------------------------------------------------------------
  # Flatten every role's bindings into one mime -> desktopId map.
  # ---------------------------------------------------------------------
  # Two roles claiming the same type would silently let one win, so that is
  # an eval error rather than a coin flip.
  pairs = builtins.concatLists (
    map (
      r:
      map (m: {
        mime = m;
        role = r;
        id = roles.${r}.desktopId;
      }) roles.${r}.mimeTypes
    ) roleNames
  );

  mimeDefaults =
    let
      dup =
        (builtins.foldl'
          (
            acc: p:
            if acc.seen ? ${p.mime} && acc.seen.${p.mime} != p.role then
              acc
              // {
                dup = acc.dup ++ [ "${p.mime} (${acc.seen.${p.mime}} and ${p.role})" ];
              }
            else
              acc
              // {
                seen = acc.seen // {
                  ${p.mime} = p.role;
                };
              }
          )
          {
            seen = { };
            dup = [ ];
          }
          pairs
        ).dup;
    in
    if dup != [ ] then
      throw "default-apps: MIME type(s) claimed by more than one role: ${builtins.concatStringsSep ", " dup} — a type belongs to exactly one role in lib/default-apps.nix"
    else
      builtins.listToAttrs (
        map (p: {
          name = p.mime;
          value = p.id;
        }) pairs
      );
in
{
  inherit roles mimeDefaults;

  # First line of the files the old, Nushell-only `app now` wrote. Kept so the
  # next activation can still remove them (users/mj/default-apps.nix); choices
  # without a rebuild are steelbore-defaults' (pkgs/steelbore-defaults) now.
  oldAppNowMarker = "# steelbore app now: the next rebuild removes this file";

  # Every registered app, pkgs-free — this is what the `app-registry` flake
  # output serialises, the `app` command reads, and steelbore-defaults finds
  # at ~/.config/steelbore/default-apps.json.
  registry = {
    roles = builtins.listToAttrs (
      map (r: {
        name = r;
        value = {
          inherit (roles.${r})
            slug
            name
            desktopId
            source
            mimeTypes
            description
            ;
          candidates = builtins.sort builtins.lessThan (candidatesFor r);
        };
      }) roleNames
    );
    catalog = builtins.listToAttrs (
      map (s: {
        name = s;
        value = {
          slug = s;
          inherit (merged.${s}) name role desktopId;
          source = sourceOf s;
          active = roles.${merged.${s}.role}.slug == s;
          # What this app would bind if chosen — the role's list, or the
          # entry's narrower one. steelbore-defaults binds exactly this.
          mimeTypes = merged.${s}.mimeTypes or roleDefs.${merged.${s}.role}.mimeTypes;
        };
      }) checkedSlugs
    );
  };

  meta = {
    inherit roleNames selection;
  };
}
