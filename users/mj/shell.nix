# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Home Manager: Shells (bash, Nushell, Ion) + Starship + session vars
# Split from home.nix in Phase D (elegance plan 3.1); zero behavior change.
{
  config,
  osConfig,
  lib,
  pkgs,
  steelborePalette,
  steelboreIdentity,
  themeAssets,
  steelboreApps,
  ...
}:

let
  # `rebuild-classic`, as a real binary rather than a Nushell-only def.
  #
  # It was previously defined ONLY inside Nushell's config.nu, so every other
  # shell answered `bash: rebuild-classic: command not found` — correct, and confusing.
  # The same ./rebuild-classic.nu text is embedded in config.nu below, so the Nu
  # command and this binary are one implementation.
  #
  # `nu` is the interpreter, not a wrapper around bash: the script is Nushell.
  # A nu script run this way does NOT load config.nu, which is exactly right —
  # ./rebuild-classic.nu carries its own helpers and must not depend on interactive
  # config being present.
  rebuildBin = pkgs.writeTextFile {
    name = "rebuild-classic";
    destination = "/bin/rebuild-classic";
    executable = true;
    text = ''
      #!${pkgs.nushell}/bin/nu
      ${builtins.readFile ./rebuild-classic.nu}
      # Entry point for the binary form only. The flags mirror `rebuild`'s
      # exactly; --yes skips the preflight deprecation question.
      def main [
        topic?: string,
        --dry, --no-sync, --branch (-b): string, --no-update, --update-all, --no-upgrade, --upgrade-all, --no-gc, --trace, --skills-only, --no-flatpak, --detach-flatpak, --yes
      ] {
        # One line on purpose: Nushell does not treat a trailing backslash as a
        # line continuation, it reads it as an extra positional argument.
        rebuild-classic $topic --dry=$dry --no-sync=$no_sync --branch=$branch --no-update=($no_update or $no_upgrade) --update-all=($update_all or $upgrade_all) --no-gc=$no_gc --trace=$trace --skills-only=$skills_only --no-flatpak=$no_flatpak --detach-flatpak=$detach_flatpak --yes=$yes
      }
    '';
  };

  # `su` reminder — one POSIX helper, bound in every shell below.
  #
  # Why a helper and not four implementations: the message and the reasoning
  # must not drift, so they live in exactly one place and each shell only binds
  # the NAME. Brush is Bash-family and reads ~/.bashrc (verified), so the bash
  # binding covers Brush too — three bindings, four shells.
  #
  # Why not a wrapper binary on PATH, which would need no shell bindings at
  # all: `/run/wrappers/bin` is FIRST in the session PATH (measured), ahead of
  # every profile dir, so a `su` placed in the user or system profile could
  # never shadow the setuid wrapper. Shell-level binding is also the more
  # correct scope — it reaches interactive use only and cannot affect a script,
  # a systemd unit, or PAM.
  #
  # It execs `/run/wrappers/bin/su` and NOT the store path: `su` here comes
  # from sudo-rs, and only the wrappers copy carries setuid. Running the store
  # binary directly as a normal user just fails.
  suGuard = pkgs.writeShellScriptBin "steelbore-su-guard" ''
    # POSIX subset under a bash shebang, per Standard §7.1 and the house
    # pattern in scripts/rebuild-classic.sh. Verify with:
    #   nix run nixpkgs#shellcheck -- -s sh <this script>
    set -u

    real_su=/run/wrappers/bin/su

    if [ ! -x "$real_su" ]; then
      printf 'steelbore-su-guard: %s missing or not executable\n' "$real_su" >&2
      exit 127
    fi

    # Exec straight through when there is nobody to ask, or when the caller
    # opted out. This is a REMINDER, not a safety gate: a non-interactive `su`
    # (a script, a unit, a pipe) must behave exactly as it always did rather
    # than block on a `read` nobody can answer. That is the opposite choice
    # from scripts/rebuild-classic.sh, which refuses non-interactively -- there, an
    # unattended full rebuild is the dangerous outcome; here it is the normal
    # one.
    if [ "''${STEELBORE_SU_OK:-0}" = "1" ] || [ ! -t 0 ]; then
      exec "$real_su" "$@"
    fi

    printf '%s\n' "su authenticates ROOT; sudo -i authenticates YOU."
    printf '%s\n' "  sudo -i   your password or fingerprint, and gated by execWheelOnly (wheel only)"
    printf '%s\n' "  su        root's password; /etc/pam.d/su has no pam_wheel, so nothing gates who may try"
    printf '%s\n' "  another user: sudo -u <name> -i"
    printf '%s\n' "Skip this reminder: STEELBORE_SU_OK=1 (any shell), 'command su' (bash/brush), '^su' (nu)."
    printf 'continue with su anyway? [y/N] '
    read -r reply
    case "$reply" in
      y | Y | yes | YES | Yes) exec "$real_su" "$@" ;;
      *)
        printf '%s\n' "aborted — use: sudo -i"
        exit 0
        ;;
    esac
  '';

  # The `steelbore` banner's text, read from the identity (lib/identity.nix)
  # rather than typed into the def. The release comes from the NixOS config
  # this Home Manager runs under (`osConfig`), so the banner names the release
  # the machine was actually built from; the codename is ours (D3), looked up
  # the same way os-release does, so the two never disagree. toJSON gives a
  # double-quoted string with `"` and `\` escaped — valid Nushell — and a
  # plain double-quoted string is not interpolated, so `(` in the copyright
  # line and `<`/`>` round the address are literal.
  identityLines =
    let
      id = steelboreIdentity;
      release = osConfig.system.nixos.release;
    in
    [
      id.banner
      "${id.fullName} ${release} (${id.codenameFor release})"
      ""
      "Maintained by ${id.maintainer} <${id.contact}>"
      "Copyright (C) 2026 ${id.maintainer} & ${id.vendor} | License: ${id.license}"
      id.urls.home
    ];
  # One Nushell string literal (toJSON escapes the newlines as `\n`, which a
  # double-quoted Nushell string reads back), so the def stays one line
  # whatever the number of identity lines.
  identityBanner = builtins.toJSON (
    lib.concatMapStringsSep "\n" (line: if line == "" then "" else "  ${line}") identityLines
  );

  # Handler roles (lib/default-apps.nix). `termEditor` is what $EDITOR runs;
  # `editor` — deliberately a separate role — is what a double-click opens.
  # Selection is one word per role in the repo-root default-apps.nix.
  termEditor = steelboreApps.roles.termEditor.exec pkgs;
  browserCmd = steelboreApps.roles.browser.exec pkgs;

  # ── Shell-init single sources (AGENTS.md "PATH in shell.nix") ─────────────
  # Out-of-band tool dirs (self-updating CLIs installed outside Nix). Stated
  # ONCE here; rendered per shell below. APPENDED, never prepended, so Nix
  # store binaries always win. Adding a dir = one edit to this list.
  outOfBandDirs = [
    ".local/bin"
    ".cargo/bin"
    # npm globals: kilo, mimo, kimi and qwen live here since 2026-10-13
    # (their own install dirs are gone), plus gemini and friends.
    ".npm-packages/bin"
    ".opencode/bin"
    # Gear Lever's AppImages (and the hand-installed ones) run from a terminal
    "Applications"
  ];
  # Each shell appends a dir only when PATH lacks it. Every nested shell
  # (login mjsh, the session, each terminal's Nushell) runs its init again
  # on an inherited PATH, so a blind append stacked one copy per level.
  # Bash: "$HOME/d1" "$HOME/d2" … for its for-loop.
  posixPathAppend = lib.concatMapStringsSep " " (d: "\"$HOME/" + d + "\"") outOfBandDirs;
  # Ion: the same words inside its [ … ] array literal.
  ionPathAppend = "[ ${posixPathAppend} ]";
  # Nushell list form: $"($env.HOME)/d1" $"($env.HOME)/d2" …
  nuPathAppend = lib.concatMapStringsSep " " (d: "$\"($env.HOME)/" + d + "\"") outOfBandDirs;

  # gitway-agent socket override — same value in every shell; bash and Ion
  # share the POSIX $(id -u) spelling, Nushell uses its native (id -u).
  # WHY (stated once): PAM's pam_gnome_keyring pins SSH_AUTH_SOCK to
  # /run/user/$UID/keyring/ssh at session start; gitway-agent owns the real
  # socket (CONSTRAINTS.md #8), so every interactive shell re-points it.
  gitwaySockPosix = "/run/user/$(id -u)/gitway-agent.sock";

in
{
  # Session variables
  home.packages = [
    rebuildBin
    suGuard
  ];

  home.sessionVariables = {
    EDITOR = termEditor;
    VISUAL = termEditor;
    # Same registry entry the browser's MIME bindings come from, so $BROWSER
    # and mimeapps.list can no longer disagree. Change: app set browser <slug>
    BROWSER = browserCmd;
    # STEELBORE_THEME = "true" was here — retired. A boolean nothing read, under
    # a name Standard §11.6.4 now explicitly reserves against slug semantics.
    # The theme variable is SPACECRAFT_THEME, it carries a slug, and
    # modules/theme/declaration.nix exports it system-wide.
    NIXPKGS_ALLOW_UNFREE = "1";

    # Engram's --db default is the bare RELATIVE path "engram.db" (its
    # src/cli.rs), with no XDG fallback — so every `engram` run from a directory
    # that does not pass --db silently mints a NEW, empty store in that cwd.
    # That had already happened twice, and one of them mattered: the
    # `skill-description-1000` rule that /spacecraft-software/AGENTS.md
    # documents as readable via `engram rule list --scope spacecraft-software`
    # existed ONLY in /spacecraft-software/engram/engram.db, so the documented
    # command returned nothing from every directory but that one.
    #
    # mcp-servers/mcp.toml also passes --db explicitly, and that is deliberate
    # rather than redundant: home.sessionVariables reaches processes descended
    # from the login session, but a harness launched from a desktop entry,
    # Flatpak, or GUI launcher may have a pruned environment. The flag is the
    # guarantee; this variable is the safety net for interactive use.
    ENGRAM_DB = "${config.xdg.dataHome}/engram/engram.db";

    # Each agent below reads ~/.agents/skills natively AND scans
    # ~/.claude/skills as a Claude-compatibility path (Mimo also ~/.codex/skills
    # and ~/.opencode/skills). Both resolve to the same skills here, so every
    # skill was listed twice, and the copies claude.ai syncs into
    # ~/.claude/skills/synced were scanned as a third, stale set. The hub is
    # the one source; the compatibility scans go off. Cursor and Goose have no
    # such switch. Variable names verified in each binary (2026-09-25).
    OPENCODE_DISABLE_CLAUDE_CODE_SKILLS = "1";
    KILO_DISABLE_CLAUDE_CODE_SKILLS = "1";
    MIMOCODE_DISABLE_CLAUDE_CODE_SKILLS = "1";
    MIMOCODE_DISABLE_CODEX_SKILLS = "1";
    MIMOCODE_DISABLE_OPENCODE_SKILLS = "1";
    GROK_CLAUDE_SKILLS_ENABLED = "false";

    # bitwarden-cli removed (Flatpak com.bitwarden.desktop used instead)
    # BITWARDENCLI_APPDATA_DIR = "${config.xdg.configHome}/bitwarden-cli";
  };

  # Engram does not create its database's parent directory (no create_dir_all
  # anywhere in its store layer), so a missing dir is a hard open failure on a
  # fresh machine. Creating it is all this does — the database itself is state,
  # never managed by Nix.
  home.activation.engramDataDir = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
    $DRY_RUN_CMD mkdir -p "${config.xdg.dataHome}/engram"
  '';

  programs = {
    # Bash/Brush — kept enabled because NixOS internals (PAM, userdel, etc.)
    # require it. The bashrcExtra below ONLY overrides SSH_AUTH_SOCK back to
    # gitway-agent's socket (PAM's pam_gnome_keyring otherwise pins it to
    # /run/user/$UID/keyring/ssh, which often points at a non-existent
    # socket). No SSH-key auto-load — that runs from each WM's session
    # spawn, see modules/desktops/{niri,leftwm}.nix.
    bash = {
      enable = true;
      shellAliases = {
        wifi = "nmtui";
        audio = "wiremix";
        mixer = "wiremix";
        bluetooth = "bluetui";
        rebuild = "preflight";
        files = "yazi";
        monitor = "bottom";
        ports = "ss -tulpn";
        myip = "curl -s ifconfig.me";
        gs = "git status";
        gd = "git diff";
        gl = "git log --oneline -20";
      };
      bashrcExtra = ''
        export SSH_AUTH_SOCK="${gitwaySockPosix}"
        for d in ${posixPathAppend}; do
          case ":$PATH:" in
            *":$d:"*) ;;
            *) PATH="$PATH:$d" ;;
          esac
        done
        unset d
        export PATH

        # `su` reminder. A function, not an alias: an alias cannot take the
        # "$@" that must reach the helper intact. Covers Brush as well, which
        # is Bash-family and reads ~/.bashrc (verified empirically).
        # `command su` bypasses this function and reaches the real su directly.
        su() { ${suGuard}/bin/steelbore-su-guard "$@"; }

        # Grok CLI tab-completion. grok is installed out-of-band in
        # ~/.local/bin (not via Nix), so it may be absent on a fresh build —
        # guard the eval so bash startup degrades gracefully when it's missing.
        command -v grok >/dev/null && eval "$(grok completions bash)"
      '';
    };

    # Starship prompt — the Steelbore powerline preset.
    #
    # For a registered palette the config is the Theme repository's generated
    # file for the active slug (`Shells/Starship/themes/<slug>.toml`, via the
    # `theme` flake input), so the prompt tracks that repository's rendering
    # exactly. A LOCAL theme (./themes/<slug>.nix) has no such file, so the
    # same preset is kept inline below with its palette table resolved from
    # role tokens — the two are the same preset with the same role mapping.
    starship = {
      enable = true;
      settings =
        if themeAssets.starship != null then
          builtins.fromTOML (builtins.readFile themeAssets.starship)
        else
          {
            "$schema" = "https://starship.rs/config-schema.json";
            scan_timeout = 10000;

            format = "[](red)$os$username[](bg:peach fg:red)$directory[](bg:yellow fg:peach)$git_branch$git_status[](fg:yellow bg:green)$c$rust$golang$nodejs$bun$php$java$kotlin$haskell$python[](fg:green bg:sapphire)$conda[](fg:sapphire bg:lavender)$time[ ](fg:lavender)$cmd_duration$line_break$character";

            palette = "steelbore";

            os = {
              disabled = false;
              style = "bg:red fg:crust";
              symbols = {
                Windows = "";
                Ubuntu = "󰕈";
                SUSE = "";
                Raspbian = "󰐿";
                Mint = "󰣭";
                Macos = "󰀵";
                Manjaro = "";
                Linux = "󰌽";
                Gentoo = "󰣨";
                Fedora = "󰣛";
                Alpine = "";
                Amazon = "";
                Android = "";
                AOSC = "";
                Arch = "󰣇";
                Artix = "󰣇";
                CentOS = "";
                Debian = "󰣚";
                Redhat = "󱄛";
                RedHatEnterprise = "󱄛";
              };
            };

            username = {
              show_always = true;
              style_user = "bg:red fg:crust";
              style_root = "bg:red fg:crust";
              format = "[ $user]($style)";
            };

            directory = {
              style = "bg:peach fg:crust";
              format = "[ $path ]($style)";
              truncation_length = 3;
              truncation_symbol = "…/";

              substitutions = {
                Documents = "󰈙 ";
                Downloads = " ";
                Music = "󰝚 ";
                Pictures = " ";
                Developer = "󰲋 ";
              };
            };

            git_branch = {
              symbol = "";
              style = "bg:yellow";
              format = "[[ $symbol $branch ](fg:crust bg:yellow)]($style)";
            };

            git_status = {
              style = "bg:yellow";
              format = "[[($all_status$ahead_behind )](fg:crust bg:yellow)]($style)";
            };

            nodejs = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            bun = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            c = {
              symbol = " ";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            rust = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            golang = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            php = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            java = {
              symbol = " ";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            kotlin = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            haskell = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version) ](fg:crust bg:green)]($style)";
            };

            python = {
              symbol = "";
              style = "bg:green";
              format = "[[ $symbol( $version)(\\(#$virtualenv\\)) ](fg:crust bg:green)]($style)";
            };

            docker_context = {
              symbol = "";
              style = "bg:sapphire";
              format = "[[ $symbol( $context) ](fg:crust bg:sapphire)]($style)";
            };

            conda = {
              symbol = "  ";
              style = "fg:crust bg:sapphire";
              format = "[$symbol$environment ]($style)";
              ignore_base = false;
            };

            time = {
              disabled = false;
              time_format = "%R";
              style = "bg:lavender";
              format = "[[  $time ](fg:crust bg:lavender)]($style)";
            };

            line_break.disabled = true;

            character = {
              disabled = false;
              success_symbol = "[❯](bold fg:green)";
              error_symbol = "[❯](bold fg:red)";
              vimcmd_symbol = "[❮](bold fg:green)";
              vimcmd_replace_one_symbol = "[❮](bold fg:lavender)";
              vimcmd_replace_symbol = "[❮](bold fg:lavender)";
              vimcmd_visual_symbol = "[❮](bold fg:yellow)";
            };

            cmd_duration = {
              show_milliseconds = true;
              format = " in $duration ";
              style = "bg:lavender";
              disabled = false;
              show_notifications = true;
              min_time_to_notify = 45000;
            };

            # Steelbore palette — Catppuccin role keys preserved so the
            # upstream powerline preset renders unchanged, but every hex
            # value resolves to a token from the Steelbore canonical palette.
            palettes.steelbore = {
              # Powerline section accents
              red = steelborePalette.error; # red_oxide     — OS / username cap
              peach = steelborePalette.foreground; # molten_amber  — directory block
              yellow = steelborePalette.structure; # git block
              green = steelborePalette.success; # radium_green  — language runtimes
              sapphire = steelborePalette.accent; # steel_blue    — docker / conda
              lavender = steelborePalette.info; # liquid_cool   — time block

              # Dark canvas (foreground text on bright section blocks)
              crust = steelborePalette.background;
              mantle = steelborePalette.background;
              base = steelborePalette.background;

              # Secondary surfaces
              surface0 = steelborePalette.surface;
              surface1 = steelborePalette.surface;
              surface2 = steelborePalette.surface;

              # Dim / muted scale
              overlay0 = steelborePalette.structure;
              overlay1 = steelborePalette.structure;
              overlay2 = steelborePalette.structure;

              # Foreground text scale
              text = steelborePalette.foreground;
              subtext0 = steelborePalette.foreground;
              subtext1 = steelborePalette.foreground;

              # Remaining catppuccin role keys mapped to nearest Steelbore semantic
              rosewater = steelborePalette.error;
              flamingo = steelborePalette.error;
              pink = steelborePalette.error;
              mauve = steelborePalette.error;
              maroon = steelborePalette.error;
              teal = steelborePalette.info;
              sky = steelborePalette.info;
              blue = steelborePalette.accent;
            };
          };
    };

    # Carapace — multi-shell argument completer. The Nushell integration is
    # appended via `extraConfig`, i.e. AFTER the `$env.config = { … }`
    # assignment below, so its `completions.external` upsert survives.
    carapace = {
      enable = true;
      enableNushellIntegration = true;
      enableBashIntegration = true;
    };

    # Nushell configuration
    nushell = {
      enable = true;
      # Home Manager 26.11 turns this on by default for a `home.stateVersion`
      # of 26.11 or later, which would make every Nushell source
      # hm-session-vars.sh. Off keeps the behaviour from before: PATH is
      # appended once by `nuPathAppend` below, and the session variables come
      # from the login environment. Stated so the default flipping with
      # stateVersion changes nothing.
      loadSessionVariables = false;
      configFile.text = ''
        # `su` reminder. `--wrapped` collects every argument, including flags
        # Nushell would otherwise try to parse itself, and `^` calls the
        # external helper rather than recursing into this definition. `^su`
        # bypasses this and reaches the real su directly.
        def --wrapped su [...rest] { ^${suGuard}/bin/steelbore-su-guard ...$rest }

        # Override SSH_AUTH_SOCK at every interactive shell start. PAM's
        # pam_gnome_keyring sets it to /run/user/$UID/keyring/ssh under
        # greetd, which (a) often points at a non-existent socket and
        # (b) shadows our gitway-agent socket. environment.sessionVariables
        # only takes effect for login shells; non-login shells (terminals
        # spawned inside a DE) inherit the PAM-set value.
        $env.SSH_AUTH_SOCK = $"/run/user/(id -u)/gitway-agent.sock"

        # Set SHELL to bash so tools that read $SHELL (e.g. Claude Code's Bash tool)
        # spawn a bash-compatible shell rather than Nushell.
        $env.SHELL = "${pkgs.bash}/bin/bash"

        # Override Nushell's default PROMPT_MULTILINE_INDICATOR (which ships
        # with ANSI color codes baked in). systemd's `import-environment`
        # refuses to inherit variables whose value contains control chars
        # and emits a warning when niri starts; a plain-ASCII value silences
        # it. The visible UX is identical except the indicator is uncolored.
        $env.PROMPT_MULTILINE_INDICATOR = "::: "

        ${lib.optionalString (themeAssets.nushell != null) ''
          # Colour config from the Theme repository's generated module for the
          # active slug (`Shells/Nushell/themes/<slug>.nu`); `main` returns the
          # color_config record. A local theme falls back to the inline table.
          source "${themeAssets.nushell}"
        ''}
        # Steelbore palette — interpolated from the canonical lib/palette.nix
        # (Nushell needs literal strings inside color_config records; Nix
        # interpolation bakes them in at build time).
        let steelbore = {
          background:    "${steelborePalette.background}"
          foreground: "${steelborePalette.foreground}"
          accent:   "${steelborePalette.accent}"
          success: "${steelborePalette.success}"
          error:    "${steelborePalette.error}"
          info:  "${steelborePalette.info}"
        }

        $env.config = {
          show_banner: false,
          ls: { use_ls_colors: true, clickable_links: true },
          cursor_shape: { emacs: block, vi_insert: block, vi_normal: block },
          color_config: ${
            if themeAssets.nushell != null then
              "(main)"
            else
              ''
                    {
                separator:        $steelbore.accent
                leading_trailing_space_bg: { attr: "n" }
                header:           { fg: $steelbore.foreground attr: "b" }
                empty:            $steelbore.info
                bool:             {|v| if $v { $steelbore.success } else { $steelbore.error } }
                int:              $steelbore.foreground
                filesize:         {|v| if $v == 0b { $steelbore.accent } else if $v < 1mb { $steelbore.info } else { $steelbore.foreground } }
                duration:         $steelbore.foreground
                date:             {|v| (date now) - $v | if $in < 1hr { { fg: $steelbore.success attr: "b" } } else if $in < 6hr { $steelbore.success } else if $in < 1day { $steelbore.foreground } else if $in < 3day { $steelbore.info } else if $in < 1wk { { fg: $steelbore.info attr: "b" } } else if $in < 6wk { $steelbore.accent } else if $in < 52wk { { fg: $steelbore.accent attr: "b" } } else { "dark_gray" } }
                range:            $steelbore.foreground
                float:            $steelbore.foreground
                string:           $steelbore.foreground
                nothing:          $steelbore.info
                binary:           $steelbore.info
                cell-path:        $steelbore.accent
                row_index:        { fg: $steelbore.accent attr: "b" }
                record:           $steelbore.foreground
                list:             $steelbore.foreground
                block:            $steelbore.foreground
                hints:            "dark_gray"
                search_result:    { fg: $steelbore.background bg: $steelbore.foreground }

                shape_and:                { fg: $steelbore.success attr: "b" }
                shape_binary:             { fg: $steelbore.info attr: "b" }
                shape_block:              { fg: $steelbore.info attr: "b" }
                shape_bool:               $steelbore.success
                shape_closure:            { fg: $steelbore.success attr: "b" }
                shape_custom:             $steelbore.success
                shape_datetime:           { fg: $steelbore.info attr: "b" }
                shape_directory:          $steelbore.info
                shape_external:           $steelbore.foreground
                shape_externalarg:        { fg: $steelbore.success attr: "b" }
                shape_external_resolved:  { fg: $steelbore.info attr: "b" }
                shape_filepath:           $steelbore.accent
                shape_flag:               { fg: $steelbore.accent attr: "b" }
                shape_float:              { fg: $steelbore.foreground attr: "b" }
                shape_garbage:            { fg: $steelbore.error bg: $steelbore.background attr: "b" }
                shape_glob_interpolation: { fg: $steelbore.info attr: "b" }
                shape_globpattern:        { fg: $steelbore.info attr: "b" }
                shape_int:                { fg: $steelbore.foreground attr: "b" }
                shape_internalcall:       { fg: $steelbore.foreground attr: "b" }
                shape_keyword:            { fg: $steelbore.success attr: "b" }
                shape_list:               { fg: $steelbore.info attr: "b" }
                shape_literal:            $steelbore.accent
                shape_match_pattern:      $steelbore.success
                shape_matching_brackets:  { attr: "u" }
                shape_nothing:            $steelbore.info
                shape_operator:           $steelbore.foreground
                shape_or:                 { fg: $steelbore.success attr: "b" }
                shape_pipe:               { fg: $steelbore.success attr: "b" }
                shape_range:              { fg: $steelbore.foreground attr: "b" }
                shape_record:             { fg: $steelbore.info attr: "b" }
                shape_redirection:        { fg: $steelbore.success attr: "b" }
                shape_signature:          { fg: $steelbore.success attr: "b" }
                shape_string:             $steelbore.accent
                shape_string_interpolation: { fg: $steelbore.info attr: "b" }
                shape_table:              { fg: $steelbore.accent attr: "b" }
                shape_variable:           $steelbore.accent
                shape_vardecl:            $steelbore.accent
                shape_raw_string:         $steelbore.accent
                shape_garbage_unknown:    { fg: $steelbore.error attr: "b" }
                    }''
          }
        }

        # Steelbore Telemetry Aliases
        alias ll = ls -l
        alias lla = ls -la
        alias telemetry = macchina
        alias sensors = ^watch -n 1 sensors
        alias sys-logs = journalctl -p 3 -xb
        alias network-diag = gping google.com
        alias top-processes = bottom
        alias disk-telemetry = yazi
        alias edit = ${termEditor}
        # TUI managers (Rust: wiremix, bluetui; nmtui ships with NetworkManager)
        alias wifi = nmtui
        alias audio = wiremix
        alias mixer = wiremix
        alias bluetooth = bluetui
        alias rebuild = preflight
        alias files = yazi
        alias monitor = bottom
        alias ports = ^ss -tulpn
        alias myip = ^curl -s ifconfig.me
        alias gs = git status
        alias gd = git diff
        alias gl = git log --oneline -20

        # Project Steelbore Identity
        def steelbore [] {
          print "============================================================"
          print ${identityBanner}
          print "============================================================"
          print "  STATUS    :: ACTIVE"
          print "  LOAD      :: NOMINAL"
          print "  INTEGRITY :: VERIFIED"
          print "============================================================"
        }


        # Update the Construct skill flake input AND apply it — thin alias to
        # `construct skill sync --build`. The binary is on PATH via
        # home.packages.
        #
        # --build is what makes this a complete operation rather than half of
        # one: it builds this flake's `skills` output at the newly-locked rev
        # and moves ~/.local/state/construct/current to it, so every harness
        # sees the new skills immediately. No rebuild, no sudo. A rebuild is
        # still what RESETS the pointer to the lock.
        #
        # It builds the LOCKED rev, never branch HEAD — that is deliberate.
        # flake.lock stays the source of truth, so the vendored Copilot copy in
        # .github/skills/ (which pkgs/sync-skills.nu derives from that same
        # locked rev) cannot silently diverge from what runs locally.
        #
        # This moves flake.lock, so still follow with `nu pkgs/sync-skills.nu`
        # and commit both, or the Skills Drift workflow fails on the next push.
        def skills-sync [topic?: string] {
          if $topic == "help" { ^construct skill sync --help; return }
          if $topic != null { print $"(ansi red)unknown argument '($topic)' — try: skills-sync help(ansi reset)"; return }
          ^construct skill sync --build
        }

        # Where the live skill tree stands relative to what flake.lock pins,
        # then how far the claude.ai copies have fallen behind it. claude.ai
        # syncs the skills enabled in the account into ~/.claude/skills/synced
        # one-way, and they are uploaded by hand, so nothing else says when
        # they go stale (they were 20 commits behind on 2026-09-25). A twin is
        # a synced skill whose name Construct also carries.
        def skills-status [] {
          ^construct skill status
          let current = ($env.HOME | path join ".local/state/construct/current")
          let synced = (glob ($env.HOME | path join ".claude/skills/synced/*/*/SKILL.md"))
          if ($synced | is-empty) { return }
          let twins = ($synced | each { |f|
            let name = ($f | path dirname | path basename)
            let local = ($current | path join $name "SKILL.md")
            if ($local | path exists) {
              { name: $name same: ((open --raw $f | hash sha256) == (open --raw $local | hash sha256)) }
            } else { null }
          } | compact)
          let stale = ($twins | where same == false | get name)
          if ($stale | is-empty) {
            print $"claude.ai: every SKILL.md of the ($twins | length) synced twins matches the locked Construct tree"
          } else {
            print $"(ansi yellow)claude.ai: ($stale | length) of ($twins | length) synced twins have a SKILL.md that differs from the locked Construct tree — re-upload them \(construct skill ship builds the bundles\)(ansi reset)"
            print ($stale | str join ", ")
          }
        }

        # Discard a moved pointer — back to the flake-pinned skill tree.
        def skills-reset [] { ^construct skill reset }

        # `rebuild` and its helpers live in ./rebuild-classic.nu, read verbatim so the
        # interactive Nu commands and the `rebuild` BINARY (rebuildBin, above)
        # come from one source and cannot drift. See the header of that file.
        ${builtins.readFile ./rebuild-classic.nu}

        # Ship local Construct skill edits — commit (signed) + push, then sync.
        # Run from / pointed at the construct clone; rebuild afterwards to apply.
        def skills-ship [topic?: string] {
          if $topic == "help" { ^construct skill ship --help; return }
          if $topic != null { print $"(ansi red)unknown argument '($topic)' — try: skills-ship help(ansi reset)"; return }
          ^construct skill ship
        }

        # ── theme ─────────────────────────────────────────────────────────
        # Discover and switch the system theme. Reads the resolved registry
        # from the `theme-registry` flake output, which evaluates only the
        # palette library — walking nixosConfigurations instead would cost
        # about a minute per theme.
        #
        #   theme list          every theme, with swatches
        #   theme show [slug]   role table for one (default: the active theme)
        #   theme set <slug>    rewrite theme.nix (then rebuild)
        #   theme try <slug>    build a theme WITHOUT touching theme.nix
        #   theme now <slug>    write the §11.6.4 per-user declaration — takes
        #                       effect for §11.6-aware apps with NO rebuild
        #   theme now --clear   drop the per-user declaration, fall back to
        #                       /etc/steelbore/theme.toml
        def "theme registry" [] {
          let repo = "/spacecraft-software/bravais"
          let out = (do { ^nix build --no-link --print-out-paths $"($repo)#theme-registry" } | complete)
          if $out.exit_code != 0 {
            print $"(ansi red)could not evaluate the theme registry:(ansi reset)"
            print $out.stderr
            return null
          }
          open ($out.stdout | str trim)
        }

        # A truecolor block. Nushell's `ansi` builtin takes named colors, so
        # the escape is built by hand from the registry's "R,G,B" triples.
        def "theme swatch" [rgb: string] {
          let c = ($rgb | str replace --all "," ";")
          $"(ansi -e $'48;2;($c)m')  (ansi reset)"
        }

        def theme [action?: string, slug?: string] {
          let reg = (theme registry)
          if $reg == null { return }

          match (if $action == null { "list" } else { $action }) {
            # Printed, not a returned table: Nushell strips ANSI inside table
            # cells, so swatches would silently vanish. `theme registry`
            # remains the structured/pipeable view.
            "list" => {
              print $"(ansi dark_gray)* = active   swatches: bg fg accent structure success error warning(ansi reset)"
              for t in $reg.themes {
                let mark = (if $t.active { $"(ansi green)*(ansi reset)" } else { " " })
                let sw = ([ background foreground accent structure success error warning ]
                  | each { |r| theme swatch ($t.colors | get $r | get rgb) } | str join "")
                print $"($mark) ($t.slug | fill -a l -w 40)($sw)  (ansi dark_gray)($t.source)(ansi reset)"
              }
            }
            "show" => {
              let want = (if $slug == null { $reg.active } else { $slug })
              let hit = ($reg.themes | where slug == $want)
              if ($hit | is-empty) {
                print $"(ansi red)unknown theme '($want)' — try: theme list(ansi reset)"
                return
              }
              let t = ($hit | first)
              let mark = (if $t.active { " — active" } else { "" })
              print $"(ansi cyan)($t.slug)(ansi reset)  [($t.source)]($mark)"
              if not $t.hasSurfaceClass {
                print $"(ansi yellow)legacy six-role contract — no surface class \(§11.2\); surface roles fall back to the canvas(ansi reset)"
              }
              for r in ($t.colors | transpose role color) {
                print $"  (theme swatch $r.color.rgb)  ($r.role | fill -a l -w 12) ($r.color.hex)  (ansi dark_gray)x256 ($r.color.x256)(ansi reset)"
              }
            }
            "set" => {
              if $slug == null { print $"(ansi red)theme set needs a slug — try: theme list(ansi reset)"; return }
              if ($reg.themes | where slug == $slug | is-empty) {
                print $"(ansi red)unknown theme '($slug)' — try: theme list(ansi reset)"; return
              }
              if $slug == $reg.active { print $"(ansi green)already active: ($slug)(ansi reset)"; return }
              let f = "/spacecraft-software/bravais/theme.nix"
              # Anchored at the binding so the slug list in the file's comment
              # block is never rewritten.
              ^sd $'active = "($reg.active)"' $'active = "($slug)"' $f
              print $"(ansi green)theme.nix: ($reg.active) → ($slug)(ansi reset)"
              print $"run (ansi cyan)rebuild(ansi reset) to apply, or (ansi cyan)theme set ($reg.active)(ansi reset) to undo"
            }
            "try" => {
              if $slug == null { print $"(ansi red)theme try needs a slug — try: theme list(ansi reset)"; return }
              if ($reg.themes | where slug == $slug | is-empty) {
                print $"(ansi red)unknown theme '($slug)' — try: theme list(ansi reset)"; return
              }
              print $"(ansi yellow)building ($slug) without touching theme.nix — `theme set ($slug)` to keep it(ansi reset)"
              cd /spacecraft-software/bravais
              # Built from `themeSystems`, not `nixosConfigurations`, so that
              # `nix flake check` never has to evaluate 15 whole systems in one
              # process (it OOMs). That costs us `nixos-rebuild --flake`, so
              # activation is the same two steps nixos-rebuild does internally:
              # point the system profile at the build, then switch to it.
              let sys = (do { ^nix build --no-link --print-out-paths --option warn-dirty false $".#themeSystems.($nu.os-info.arch)-linux.($slug)" } | complete)
              if $sys.exit_code != 0 {
                print $"(ansi red)build failed:(ansi reset)"; print $sys.stderr; return
              }
              let out = ($sys.stdout | str trim)
              sudo nix-env -p /nix/var/nix/profiles/system --set $out
              sudo $"($out)/bin/switch-to-configuration" switch
              print $"(ansi green)($slug) is live.(ansi reset) (ansi cyan)theme set ($slug)(ansi reset) to keep it across rebuilds, or (ansi cyan)rebuild(ansi reset) to go back to ($reg.active)"
            }
            # ── theme now ─────────────────────────────────────────────────
            # Standard §11.6.5 closes with a SHOULD: an OS that offers a
            # theme-switching command should also write the per-user
            # declaration, so a switch takes effect for conforming
            # applications without a rebuild. `set` and `try` both need one —
            # `set` rewrites theme.nix, `try` builds a whole system. This
            # writes one small TOML file and is done.
            #
            # It does NOT re-theme anything that resolved its colors at build
            # time (terminals, bars, the TTY) — those need `set` + rebuild.
            # What it moves is every §11.6-aware application, on next start.
            "now" => {
              let f = $"($env.XDG_CONFIG_HOME? | default $"($env.HOME)/.config")/steelbore/theme.toml"
              if $slug == "--clear" or $slug == "clear" {
                if ($f | path exists) {
                  rm $f
                  print $"(ansi green)removed ($f)(ansi reset)"
                  print $"§11.6-aware apps now follow (ansi cyan)/etc/steelbore/theme.toml(ansi reset) again"
                } else {
                  print $"(ansi dark_gray)no per-user declaration at ($f)(ansi reset)"
                }
                return
              }
              if $slug == null { print $"(ansi red)theme now needs a slug \(or --clear\) — try: theme list(ansi reset)"; return }
              let hit = ($reg.themes | where slug == $slug)
              if ($hit | is-empty) {
                print $"(ansi red)unknown theme '($slug)' — try: theme list(ansi reset)"; return
              }
              let t = ($hit | first)
              # Slugs only, never colors (§11.6.4). The pair comes from the
              # registry's polarity/pair fields, which come from
              # steelbore.toml — read, never retyped (§11.4).
              let dark = (if $t.polarity == "dark" { $t.slug } else { $t.pair })
              let light = (if $t.polarity == "light" { $t.slug } else { $t.pair })
              mkdir ($f | path dirname)
              [ $"# Written by `theme now` — The Steelbore Standard, section 11.6.4."
                $"# Per-user declaration; outranks /etc/steelbore/theme.toml."
                $"# Remove it with `theme now --clear`."
                $"[theme]"
                $"active              = \"($t.slug)\""
                $"dark                = \"($dark)\""
                $"light               = \"($light)\""
                $""
                $"[meta]"
                $"standard = \"11.6\""
                $"source   = \"theme-now\""
                $"" ] | str join (char newline) | save --force $f
              print $"(ansi green)($f): active = ($t.slug)(ansi reset)"
              print $"§11.6-aware apps pick it up on next start. Build-time consumers \(terminals, bars, TTY\) need (ansi cyan)theme set ($t.slug)(ansi reset) + (ansi cyan)rebuild(ansi reset)."
            }
            "help" => { help theme }
            _ => { print $"(ansi red)unknown action '($action)' — try: list, show, set, try, now, help(ansi reset)" }
          }
        }

        # ── app ───────────────────────────────────────────────────────────
        # Which program handles what. Reads the resolved registry from the
        # `app-registry` flake output, which evaluates only the builtins-only
        # default-apps library — never a system config, so this is instant.
        #
        #   app list                  every role and its active app
        #   app show [role]           one role, with every MIME type it binds
        #   app candidates <role>     every app that can fill a role
        #   app set <role> <slug>     rewrite default-apps.nix (then rebuild)
        #   app now <role> <slug>     switch it live, until the next rebuild
        #   app now off [role]        drop the live switch (one role, or all)
        def "app registry" [] {
          let repo = "/spacecraft-software/bravais"
          let out = (do { ^nix build --no-link --print-out-paths $"($repo)#app-registry" } | complete)
          if $out.exit_code != 0 {
            print $"(ansi red)could not evaluate the app registry:(ansi reset)"
            print $out.stderr
            return null
          }
          open ($out.stdout | str trim)
        }

        def app [action?: string, a?: string, b?: string] {
          let reg = (app registry)
          if $reg == null { return }
          let roles = ($reg.roles | transpose role info)
          let roleList = ($roles.role | str join ", ")

          # Printed, not returned: Nushell strips ANSI inside table cells, so
          # the active marks would vanish. `app registry` is the pipeable view.
          match (if $action == null { "list" } else { $action }) {
            "list" => {
              print $"(ansi dark_gray)change with: app set <role> <slug>   options: app candidates <role>(ansi reset)"
              for r in $roles {
                let id = (if ($r.info.desktopId | is-empty) { "—" } else { $r.info.desktopId })
                let n = ($r.info.mimeTypes | length)
                let types = (if $n == 0 { "env vars only" } else if $n == 1 { "1 MIME type" } else { $"($n) MIME types" })
                print $"  (ansi cyan)($r.role | fill -a l -w 12)(ansi reset) (ansi green)($r.info.slug | fill -a l -w 20)(ansi reset) ($id | fill -a l -w 34) (ansi dark_gray)($types)(ansi reset)"
              }
            }
            "show" => {
              let want = (if $a == null { "editor" } else { $a })
              if not ($want in $roles.role) {
                print $"(ansi red)unknown role '($want)' — try: ($roleList)(ansi reset)"; return
              }
              let i = ($reg.roles | get $want)
              print $"(ansi cyan)($want)(ansi reset)  ($i.description)"
              print $"  app       (ansi green)($i.name)(ansi reset)  (ansi dark_gray)[($i.slug), ($i.source)](ansi reset)"
              if not ($i.desktopId | is-empty) { print $"  desktop   ($i.desktopId)" }
              if ($i.mimeTypes | is-empty) {
                print $"  (ansi dark_gray)binds no MIME types — this role drives environment variables only(ansi reset)"
              } else {
                print $"  binds     ($i.mimeTypes | length) MIME types"
                for m in ($i.mimeTypes | sort) { print $"            (ansi dark_gray)($m)(ansi reset)" }
              }
            }
            "candidates" => {
              if $a == null {
                print $"(ansi red)app candidates needs a role — try: ($roleList)(ansi reset)"; return
              }
              if not ($a in $roles.role) {
                print $"(ansi red)unknown role '($a)' — try: ($roleList)(ansi reset)"; return
              }
              let active = ($reg.roles | get $a | get slug)
              print $"(ansi dark_gray)* = active(ansi reset)"
              for s in ($reg.roles | get $a | get candidates) {
                let e = ($reg.catalog | get $s)
                let mark = (if $s == $active { $"(ansi green)*(ansi reset)" } else { " " })
                let id = (if ($e.desktopId | is-empty) { "—" } else { $e.desktopId })
                print $"($mark) ($s | fill -a l -w 20) ($e.name | fill -a l -w 22) (ansi dark_gray)($id | fill -a l -w 34) ($e.source)(ansi reset)"
              }
            }
            "set" => {
              if ($a == null) or ($b == null) {
                print $"(ansi red)app set needs a role and a slug — e.g. app set editor cosmic-edit(ansi reset)"
                print $"(ansi dark_gray)roles: ($roleList)(ansi reset)"; return
              }
              if not ($a in $roles.role) {
                print $"(ansi red)unknown role '($a)' — try: ($roleList)(ansi reset)"; return
              }
              let cand = ($reg.roles | get $a | get candidates)
              if not ($b in $cand) {
                print $"(ansi red)'($b)' cannot fill the role '($a)'(ansi reset)"
                print $"(ansi dark_gray)candidates: ($cand | str join ', ')(ansi reset)"
                print $"(ansi dark_gray)or add it: /spacecraft-software/bravais/apps/($b).nix — see apps/README.md(ansi reset)"
                return
              }
              let cur = ($reg.roles | get $a | get slug)
              if $b == $cur { print $"(ansi green)already active: ($a) = ($cur)(ansi reset)"; return }
              let f = "/spacecraft-software/bravais/default-apps.nix"
              # Anchored at the binding so the slug list in the file's comment
              # block is never rewritten. This is why default-apps.nix does
              # not align its `=` signs.
              ^sd $'($a) = "($cur)"' $'($a) = "($b)"' $f
              print $"(ansi green)default-apps.nix: ($a) ($cur) → ($b)(ansi reset)"
              print $"run (ansi cyan)rebuild(ansi reset) to apply, or (ansi cyan)app set ($a) ($cur)(ansi reset) to undo"
            }
            "now" => {
              # Live, like `theme now`: per-desktop mimeapps files, which the
              # XDG MIME spec reads before the read-only, Home Manager-owned
              # mimeapps.list. The next activation deletes them (appNow in
              # lib/default-apps.nix), so the registry stays the durable choice.
              let cfg = ($env.XDG_CONFIG_HOME? | default $"($env.HOME)/.config")
              let state = $"($cfg)/steelbore/app-now.json"
              let marker = ${builtins.toJSON steelboreApps.appNow.marker}
              let running = ($env.XDG_CURRENT_DESKTOP? | default "" | split row ":" | where {|d| $d != "" } | each {|d| $d | str lowercase })
              let desktops = (${builtins.toJSON steelboreApps.appNow.desktops} | append $running | uniq)
              mut picks = (if ($state | path exists) { open $state } else { {} })
              if $a == "off" {
                $picks = (if $b == null { {} } else { $picks | reject -o $b })
              } else {
                if ($a == null) or ($b == null) {
                  print $"(ansi red)app now needs a role and a slug — e.g. app now browser brave(ansi reset)"
                  print $"(ansi dark_gray)roles: ($roleList); undo with: app now off [role](ansi reset)"; return
                }
                if not ($a in $roles.role) {
                  print $"(ansi red)unknown role '($a)' — try: ($roleList)(ansi reset)"; return
                }
                let cand = ($reg.roles | get $a | get candidates)
                if not ($b in $cand) {
                  print $"(ansi red)'($b)' cannot fill the role '($a)'(ansi reset)"
                  print $"(ansi dark_gray)candidates: ($cand | str join ', ')(ansi reset)"; return
                }
                if ($reg.catalog | get $b | get mimeTypes | is-empty) {
                  print $"(ansi red)'($a)' binds no MIME types — it sets environment variables, which only a rebuild changes(ansi reset)"
                  print $"(ansi dark_gray)use: app set ($a) ($b), then rebuild(ansi reset)"; return
                }
                # Naming the registry's own choice just removes the override.
                $picks = (if $b == ($reg.roles | get $a | get slug) { $picks | reject -o $a } else { $picks | upsert $a $b })
              }

              let entries = ($picks | transpose role slug | each {|p| $reg.catalog | get $p.slug })
              let defaults = ($entries | each {|e| $e.mimeTypes | each {|m| $"($m)=($e.desktopId)" } } | flatten)
              # Defaults only: GIO refuses [Added Associations] outside the
              # shared mimeapps.list, so "Open with" ranking waits for a rebuild.
              let body = ([$marker "[Default Applications]"] | append $defaults | append "" | str join "\n")
              for d in $desktops {
                let f = $"($cfg)/($d)-mimeapps.list"
                if ($f | path exists) and ((open --raw $f | lines | get -o 0) != $marker) {
                  print $"(ansi yellow)left alone: ($f) was not written by app now(ansi reset)"
                  continue
                }
                if ($picks | is-empty) { rm -f $f } else { $body | save -f $f }
              }
              if ($picks | is-empty) {
                rm -f $state
                print $"(ansi green)no live switches — the registry decides again(ansi reset)"
                return
              }
              mkdir ($state | path dirname)
              $picks | to json | save -f $state
              for p in ($picks | transpose role slug) {
                let e = ($reg.catalog | get $p.slug)
                print $"(ansi green)live: ($p.role) → ($e.name)(ansi reset) (ansi dark_gray)\(($e.mimeTypes | length) MIME types, ($e.desktopId)\)(ansi reset)"
              }
              print $"(ansi dark_gray)applies to links and files opened from now on, in every session, until the next rebuild.(ansi reset)"
              if "browser" in ($picks | columns) {
                print $"(ansi dark_gray)$BROWSER keeps the registry's value; to make it stick: app set browser ($picks.browser), then rebuild(ansi reset)"
              }
            }
            "help" => { help app }
            _ => { print $"(ansi red)unknown action '($action)' — try: list, show, candidates, set, now, help(ansi reset)" }
          }
        }


        # User-local bins — appended so Nix store paths take precedence,
        # and only when missing, so a nested shell adds no second copy
        do --env {
          let inherited = ($env.PATH | split row (char esep))
          $env.PATH = ($inherited | append ([${nuPathAppend}] | where {|d| $d not-in $inherited }))
        }
      '';
    };

    # Alacritty (Steelbore theme)
  };

  xdg.configFile = {
    # ═══════════════════════════════════════════════════════════════════════════
    # ZELLIJ — managed as a *writable* copy, NOT here.
    # zellij rewrites config.kdl at runtime, which fails against a read-only
    # Nix-store symlink ("Failed to write configuration file"). The config is
    # rendered to `zellijConfigFile` (let-block) and installed writable by
    # `home.activation.zellijConfig`. Do not re-add it to xdg.configFile.
    # ═══════════════════════════════════════════════════════════════════════════

    # ═══════════════════════════════════════════════════════════════════════════
    # ION — Shell init (Starship prompt)
    # ═══════════════════════════════════════════════════════════════════════════
    "ion/initrc".text = ''
      # Steelbore Ion Shell Init

      # `su` reminder. An ALIAS, not a function: Ion's `fn` requires a fixed
      # arity and rejects a variadic wrapper outright ("invalid number of
      # arguments supplied"), whereas an alias forwards every argument
      # unchanged (verified). STEELBORE_SU_OK=1 skips the reminder.
      alias su = ${suGuard}/bin/steelbore-su-guard

      # Override SSH_AUTH_SOCK back to gitway-agent's socket. PAM's
      # pam_gnome_keyring otherwise sets it to /run/user/$UID/keyring/ssh.
      let SSH_AUTH_SOCK = "${gitwaySockPosix}"
      export SSH_AUTH_SOCK

      # User-local bins — appended so Nix store paths take precedence, and
      # only when missing. `export` inside the loop: a `let PATH` there would
      # be a loop-local shadow and change nothing (verified).
      for d in ${ionPathAppend}
        if not contains ":$PATH:" ":$d:"
          export PATH = "$PATH:$d"
        end
      end

      # Starship prompt
      eval $(${pkgs.starship}/bin/starship init ion)

      # Aliases
      alias ll = ls -l
      alias lla = ls -la
      alias telemetry = macchina
      alias sensors = watch -n 1 sensors
      alias sys-logs = journalctl -p 3 -xb
      alias top-processes = bottom
      alias disk-telemetry = yazi
      alias edit = ${termEditor}
      alias wifi = nmtui
      alias audio = wiremix
      alias mixer = wiremix
      alias bluetooth = bluetui
      alias rebuild = preflight
      alias files = yazi
      alias monitor = bottom
      alias ports = ss -tulpn
      alias myip = curl -s ifconfig.me
      alias gs = git status
      alias gd = git diff
      alias gl = git log --oneline -20
    '';

    # ═══════════════════════════════════════════════════════════════════════════
    # MJSH — Operator's shell (the login shell; binary out-of-band, see
    # users/mj/default.nix). Its prompt renders through the SAME starship.toml
    # as Nushell and Ion (programs.starship above), so the three prompts are
    # one preset and follow `theme set` together. Not Operator's own
    # share/mjsh/starship/<slug>.toml presets: those are a different, minimal
    # layout. Starship's `character` module is mjsh's prompt indicator.
    # ═══════════════════════════════════════════════════════════════════════════
    "mjsh/config.toml".source = (pkgs.formats.toml { }).generate "mjsh-config.toml" {
      shell = {
        prompt = {
          engine = "starship";
          starship_config = "${config.xdg.configHome}/starship.toml";
        };
        # External programs' arguments; each call is a recorded spawn
        # decision, bounded by mjsh's external_timeout_ms.
        completion.external = {
          command = "carapace";
          args = [
            "{cmd}"
            "nushell"
          ];
        };
      };
    };
  };
}
