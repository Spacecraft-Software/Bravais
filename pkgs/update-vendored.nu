#!/usr/bin/env nu
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Steelbore Bravais — vendored-binary updater (elegance plan 5.1).
#
# These packages pin upstream versions that `nix flake update` cannot bump;
# this script reads each upstream source of truth, rewrites version + hash
# in place, and builds the result:
#
#   claude-desktop         pkgs/claude-desktop/package.nix         Anthropic apt index
#   chrome-remote-desktop  pkgs/chrome-remote-desktop/package.nix  Google apt index
#   ollama                 pkgs/ollama/package.nix                 GitHub releases
#   goose-desktop          pkgs/goose-desktop/package.nix          GitHub releases
#   grok-build             pkgs/grok-build/package.nix             Cursor download API
#   opencode-desktop       pkgs/opencode-desktop/package.nix       GitHub releases
#   github-copilot-app     pkgs/github-copilot-app/package.nix     GitHub releases
#   adguardvpn-cli         pkgs/adguardvpn-cli/package.nix         GitHub releases
#   browseros              modules/packages/browsers.nix           GitHub releases
#   obscura                pkgs/obscura/package.nix                GitHub releases
#   codex-desktop          pkgs/codex-desktop/package.nix          blob ETag (see up-codex)
#   coderabbit-cli         pkgs/coderabbit-cli/package.nix         releases/latest/VERSION
#   artcraft               pkgs/artcraft/sources.nix               GitHub releases (13 apps)
#
# All but obscura vendor a prebuilt artifact, so a bump is "swap the URL, hash
# the download". obscura is the exception: it is built from source and pins two
# hashes, neither of them a release asset. See up-obscura.
#
# Usage (any directory inside the repo):
#   nu pkgs/update-vendored.nu              # bump all + nix build each
#   nu pkgs/update-vendored.nu --check      # report only, change nothing
#   nu pkgs/update-vendored.nu --keep-failed  # leave a bump whose build fails
#   nu pkgs/update-vendored.nu ollama       # single package
#
# Rewrites are textual and idempotent — review with `git diff`, commit like
# any other change. The `rebuild` command nags monthly to run --check.

# Body of $url as text. `http get --raw` yields bytes or a string depending on
# the response's Content-Type (CodeRabbit's VERSION switched to text/plain in
# 2026-11, and `decode utf-8` refuses a string), so normalise to bytes first.
def http-text [url: string] {
  http get --raw $url | into binary | decode utf-8
}

# Newest stanza for $package in a Debian Packages index → {version, sha256}.
def apt-latest [index_url: string, package: string] {
  http-text $index_url
  | split row "\n\n"
  | where {|stanza| $stanza | lines | any {|l| $l == $"Package: ($package)" } }
  | each {|stanza| {
      version: ($stanza | parse -r '(?m)^Version: (?<v>.+)$' | get 0.v)
      sha256: ($stanza | parse -r '(?m)^SHA256: (?<h>[0-9a-f]{64})$' | get 0.h)
    } }
  | sort-by -n version
  | last
}

# Newest non-prerelease GitHub tag matching $pattern, without the leading
# "v". A repo can interleave unrelated product tags, so filter rather than
# trust /releases/latest. Says what it looked for when nothing matches,
# instead of `get 0` failing on an empty list ("Row number too large").
def github-latest [repo: string, pattern: string = '^v[0-9]'] {
  let tags = (
    http get $"https://api.github.com/repos/($repo)/releases?per_page=30"
    | where {|r| (not $r.prerelease) and (not $r.draft) and ($r.tag_name =~ $pattern) }
    | get tag_name
  )
  if ($tags | is-empty) {
    error make {msg: $"no release of ($repo) among its newest 30 has a tag matching ($pattern)"}
  }
  $tags | first | str replace -r '^v' ''
}

# A dotted version as a string that sorts numerically: each part zero-padded,
# so 0.52.1.1 sorts after 0.52.1 and 0.100 after 0.99.
def version-key [v: string] {
  $v | split row "." | each {|p| $p | fill -a right -c "0" -w 8 } | str join "."
}

# Download $url into the store and return its SRI hash (sha256-…).
def prefetch-sri [url: string] {
  nix store prefetch-file --json $url | from json | get hash
}

# SRI hash of an UNPACKED GitHub tree at $tag — what fetchFromGitHub pins.
# prefetch-sri is wrong for this: fetchFromGitHub hashes the extracted tree,
# not the tarball, so hashing the file reports a value that never matches.
# (`nix store prefetch-file` has no --unpack; `nix flake prefetch` does the
# right thing here and does not require the repo to contain a flake.nix.)
def prefetch-github-tree [repo: string, tag: string] {
  nix flake prefetch --json $"github:($repo)/($tag)" | from json | get hash
}

def hex-to-sri [hex: string] {
  nix hash convert --hash-algo sha256 --to sri $hex | str trim
}

# First value captured by $pattern in $file (the current version or hash).
def extract [file: path, pattern: string] {
  open --raw $file | parse -r $pattern | get 0.x
}

# Whether a bump whose build fails stays in the tree (`--keep-failed`, for
# fixing its packaging by hand) or is reverted (the default). Set once in main.
def keep-failed []: nothing -> bool {
  $env.STEELBORE_KEEP_FAILED? | default false
}

# Put a pin file back as it was before this run touched it, unless
# --keep-failed asked to keep the broken bump. Returns the table's action.
def undo-failed [file: path, original: string]: nothing -> string {
  if (keep-failed) {
    "build failed"
  } else {
    $original | save -f $file
    "build failed (reverted)"
  }
}

# Apply exact from→to replacements; refuse to write if a pattern is missing.
def rewrite [file: path, pairs: list] {
  mut text = (open --raw $file)
  for p in $pairs {
    if not ($text | str contains $p.from) {
      error make {msg: $"pattern not found in ($file): ($p.from)"}
    }
    $text = ($text | str replace $p.from $p.to)
  }
  $text | save -f $file
}

# Shared driver: compare, optionally rewrite (hashes computed lazily only
# when an update is real), optionally `nix build` a flake attr.
def update-one [
  pkg: string, file: path, current: string, latest: string,
  check: bool, pairs: closure, attr?: string,
] {
  if $latest == $current {
    return {package: $pkg, current: $current, latest: $latest, action: "up to date"}
  }
  if $check {
    return {package: $pkg, current: $current, latest: $latest, action: "update available"}
  }
  let original = (open --raw $file)
  rewrite $file (do $pairs)
  if $attr != null {
    print $"building .#($attr) …"
    # A failed build must NOT abort the run. `nix build` raising here used to
    # kill the whole `each` in main, so one broken package silently skipped
    # every package after it — which is exactly what happened on 2026-08-04,
    # when claude-desktop 1.24012.11 renamed its .desktop entry and the other
    # six were never attempted. Record the failure and carry on.
    #
    # The rewrite above has already landed at this point. By default it is
    # reverted: left in place, a broken bump is built again by the system
    # rebuild that follows (preflight --update-vendored), which then fails
    # hours later on a package that was known to be broken (2026-12-11,
    # grok-build 3.34.8). `build failed (reverted)` keeps the pin where it
    # was and names the package. --keep-failed leaves the rewrite in place
    # instead, as the starting point for fixing the packaging by hand:
    # `build failed` then means "file modified, needs work" — see `git diff`.
    let t0 = (date now)
    let built = (try { nix build --no-link $".#($attr)"; true } catch { false })
    let took = ((date now) - $t0 | format duration sec)
    if not $built {
      let action = (undo-failed $file $original)
      print $"[WARN] failed .#($attr) \(($took)\); ($action)"
      return {package: $pkg, current: $current, latest: $latest, action: $action}
    }
    print $"[OK] built .#($attr) -> ($latest) \(($took)\)"
  }
  {package: $pkg, current: $current, latest: $latest, action: "updated"}
}

def up-claude [check: bool] {
  let file = "pkgs/claude-desktop/package.nix"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let idx = (apt-latest "https://downloads.claude.ai/claude-desktop/apt/stable/dists/stable/main/binary-amd64/Packages" "claude-desktop")
  update-one "claude-desktop" $file $cur $idx.version $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($idx.version)";'}
      {from: (extract $file 'hash = "(?<x>sha256-[^"]+)"'), to: (hex-to-sri $idx.sha256)}
    ]
  } "claude-desktop"
}

def up-codex [check: bool] {
  let file = "pkgs/codex-desktop/package.nix"
  let url = "https://persistent.oaistatic.com/codex-app-prod/linux/deb/latest/chatgpt_amd64.deb"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let cur_etag = (extract $file 'upstreamETag = "(?<x>[^"]+)"')

  # OpenAI publishes no release API and no versioned URL -- only `latest` --
  # and the version string lives inside the .deb's control file. So "what is
  # the latest version?" cannot be answered without downloading 378 MB, which
  # is far too expensive for the monthly `--check` nag `rebuild` runs.
  #
  # The blob ETag changes on every upload, so a HEAD request answers "has
  # anything been published?" for free. Only when it differs do we pay for the
  # download, and only then can the new version be read out of the control
  # file. When the ETag matches, `latest` is still the artifact we pinned.
  let etag = (
    try {
      ^curl -sI --max-time 60 $url
      | lines
      | where {|l| $l =~ '(?i)^etag:'}
      | first
      | parse -r '"(?<x>[^"]+)"'
      | get 0.x
    } catch { null }
  )
  if $etag == null {
    return {package: "codex-desktop", current: $cur, latest: "unknown", action: "error: HEAD failed"}
  }
  if $etag == $cur_etag {
    return {package: "codex-desktop", current: $cur, latest: $cur, action: "up to date"}
  }
  if $check {
    return {package: "codex-desktop", current: $cur, latest: "new build", action: "update available"}
  }

  # Something was published: fetch it, then read the real version out of the
  # control file. dpkg-deb comes from nixpkgs rather than the host -- this
  # script must work on a machine that has never installed dpkg.
  let sri = (prefetch-sri $url)
  let store = (nix store prefetch-file --json $url | from json | get storePath)
  let ver = (
    ^nix run nixpkgs#dpkg -- --field $store Version | str trim
  )
  update-one "codex-desktop" $file $cur $ver $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($ver)";'}
      {from: (extract $file 'hash = "(?<x>sha256-[^"]+)"'), to: $sri}
      {from: $'upstreamETag = "($cur_etag)";', to: $'upstreamETag = "($etag)";'}
    ]
  } "codex-desktop"
}

def up-crd [check: bool] {
  let file = "pkgs/chrome-remote-desktop/package.nix"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let idx = (apt-latest "https://dl.google.com/linux/chrome-remote-desktop/deb/dists/stable/main/binary-amd64/Packages" "chrome-remote-desktop")
  update-one "chrome-remote-desktop" $file $cur $idx.version $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($idx.version)";'}
      {from: (extract $file 'sha256 = "(?<x>[0-9a-f]{64})"'), to: $idx.sha256}
    ]
  } "chrome-remote-desktop"
}

# Every GitHub-release package here pins the same two strings — `version =
# "X"` and an SRI `hash = "sha256-…"` — inside `pkgs/<name>/package.nix`, and
# is exposed as flake attr <name>. So a bump differs only in the repo and the
# asset URL: $asset receives the new version and returns the download URL.
#
# $tag_pattern / $strip_suffix exist for repos whose tags carry decoration the
# package's `version` string does not — AdGuardVPNCLI tags `v1.7.12-release`
# for version "1.7.12". $asset receives the *cleaned* version and re-adds the
# decoration where the URL needs it.
def up-github [
  pkg: string, repo: string, asset: closure, check: bool,
  tag_pattern: string = '^v[0-9]', strip_suffix: string = '',
] {
  let file = $"pkgs/($pkg)/package.nix"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let latest = (github-latest $repo $tag_pattern | str replace -r $"($strip_suffix)$" '')
  update-one $pkg $file $cur $latest $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($latest)";'}
      {
        from: (extract $file 'hash = "(?<x>sha256-[^"]+)"')
        to: (prefetch-sri (do $asset $latest))
      }
    ]
  } $pkg
}

# obscura is the only entry here built FROM SOURCE, and it pins two hashes
# rather than one — neither of which up-github can produce:
#
#   src        a fetchFromGitHub hash taken over the UNPACKED tree, so there is
#              no release asset to prefetch (see prefetch-github-tree).
#   cargoHash  the vendored dependency tree, which does not exist until cargo
#              has resolved the lock. No URL yields it. The only way to learn
#              it is to build against a deliberately wrong hash and read the
#              `got:` line back out of the failure.
#
# Hence the two-phase shape: rewrite version + src first, then discover
# cargoHash. Note the src hash is matched by the plain `hash = "…"` pattern and
# cargoHash by its own — the two never collide, because the regex is
# case-sensitive and `cargoHash = "` contains `Hash`, not `hash`.
#
# The v8 pin in pkgs/obscura/librusty_v8.nix is deliberately NOT touched here:
# it tracks Obscura's deno_core dependency, not its release, and changes far
# more rarely. If a bump fails to link, check that pin against the new lock.
def up-obscura [check: bool] {
  let file = "pkgs/obscura/package.nix"
  let repo = "h4ckf0r0day/obscura"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let latest = (github-latest $repo)
  # Both phases rewrite the file; a failure after either puts it back.
  let original = (open --raw $file)

  # No build attr on this call: cargoHash is still the PREVIOUS release's at
  # this point, so a build here would fail on that rather than on anything real.
  let staged = (update-one "obscura" $file $cur $latest $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($latest)";'}
      {
        from: (extract $file 'hash = "(?<x>sha256-[^"]+)"')
        to: (prefetch-github-tree $repo $"v($latest)")
      }
    ]
  })
  if $staged.action != "updated" {
    return $staged
  }

  # Phase two. Poison cargoHash so the next build is guaranteed to report the
  # correct value rather than succeeding against a stale one.
  let fake = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
  rewrite $file [{from: (extract $file 'cargoHash = "(?<x>sha256-[^"]+)"'), to: $fake}]

  print "resolving obscura cargoHash …"
  let probe = (do { nix build --no-link ".#obscura" } | complete)
  let got = ($"($probe.stdout)($probe.stderr)" | parse -r 'got:\s+(?<x>sha256-[A-Za-z0-9+/=]+)')
  if ($got | is-empty) {
    let action = if (keep-failed) {
      "error: no cargoHash reported — cargoHash left poisoned, see `git diff`"
    } else {
      $original | save -f $file
      "error: no cargoHash reported (reverted)"
    }
    return {package: "obscura", current: $cur, latest: $latest, action: $action}
  }
  rewrite $file [{from: $fake, to: ($got | get 0.x)}]

  # Now a real build, on the same terms as every other package: a failure
  # reverts the file unless --keep-failed (see update-one).
  print "building .#obscura …"
  let t0 = (date now)
  let built = (try { nix build --no-link ".#obscura"; true } catch { false })
  let took = ((date now) - $t0 | format duration sec)
  if not $built {
    let action = (undo-failed $file $original)
    print $"[WARN] failed .#obscura \(($took)\); ($action)"
    return {package: "obscura", current: $cur, latest: $latest, action: $action}
  }
  print $"[OK] built .#obscura -> ($latest) \(($took)\)"
  {package: "obscura", current: $cur, latest: $latest, action: "updated"}
}

# The browser ships as "BrowserOS neo" under `browserclaw/v…` tags since
# 2026-10 (the plain `v…` tags stopped then), in a repo that also releases
# agent-server, claw-server, ext-* and claw-onboard — far more often than the
# browser, so its newest release can sit several pages back. A tag can carry
# a newer maintenance build than its own name, and a build can be re-cut
# under a new tag, so the version comes from the AppImage's file name, the
# tag is pinned beside it, and the pair is what decides whether to update.
def up-browseros [check: bool] {
  let file = "modules/packages/browsers.nix"
  let repo = "browseros-ai/BrowserOS"
  let cur = (extract $file 'browserosVersion = "(?<x>[^"]+)"')
  let cur_tag = (extract $file 'browserosTag = "(?<x>[^"]+)"')
  # Walk the release list a page at a time, newest first, and stop at the
  # first page holding a browser build: everything older is older. Capped so
  # a renamed asset costs ten API calls, not the whole history.
  let max_pages = 10
  mut builds = []
  mut page = 1
  mut exhausted = false
  while ($builds | is-empty) and (not $exhausted) and $page <= $max_pages {
    let releases = (http get $"https://api.github.com/repos/($repo)/releases?per_page=100&page=($page)")
    if ($releases | is-empty) {
      $exhausted = true
    } else {
      $builds = (
        $releases
        | where {|r| (not $r.prerelease) and (not $r.draft) }
        | each {|r|
            $r.assets.name
            | parse -r '^BrowserOS_neo_v(?<version>[0-9][0-9.]*)_x64\.AppImage$'
            | insert tag $r.tag_name
          }
        | flatten
      )
      $page += 1
    }
  }
  if ($builds | is-empty) {
    let scope = if $exhausted { "in any release" } else { $"in the newest ($max_pages * 100) releases" }
    error make {msg: $"no BrowserOS_neo_v<version>_x64.AppImage ($scope) of ($repo) -- either the asset name changed again or the browser has not released in that window"}
  }
  # The API lists newest first and sort-by is stable: reverse first, so among
  # equal versions the newest release (the latest re-cut) sorts last.
  let newest = ($builds | reverse | sort-by {|b| version-key $b.version } | last)
  let latest = $newest.version
  # Version AND tag: a re-cut of the same build under a new tag is an update.
  let result = (update-one "browseros" $file $"($cur)@($cur_tag)" $"($latest)@($newest.tag)" $check {||
    [
      {from: $'browserosVersion = "($cur)";', to: $'browserosVersion = "($latest)";'}
      {from: $'browserosTag = "($cur_tag)";', to: $'browserosTag = "($newest.tag)";'}
      {
        from: (extract $file 'hash = "(?<x>sha256-[^"]+)"')
        to: (prefetch-sri $"https://github.com/($repo)/releases/download/($newest.tag)/BrowserOS_neo_v($latest)_x64.AppImage")
      }
    ]
  })
  if $result.action == "updated" {
    # Not a flake package — the AppImage was prefetch-verified above; the
    # wrapType2 derivation itself is exercised by the next system build.
    print "browseros: updated (built at next rebuild — not a flake package)"
  }
  $result
}

# CodeRabbit publishes no GitHub releases; its own site names the newest
# version in a one-line VERSION file and serves each release under a
# versioned path, so a bump is still "swap the URL, hash the download".
def up-coderabbit [check: bool] {
  let file = "pkgs/coderabbit-cli/package.nix"
  let base = "https://cli.coderabbit.ai/releases"
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let latest = (http-text $"($base)/latest/VERSION" | str trim)
  update-one "coderabbit-cli" $file $cur $latest $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($latest)";'}
      {
        from: (extract $file 'hash = "(?<x>sha256-[^"]+)"')
        to: (prefetch-sri $"($base)/($latest)/coderabbit-linux-x64.zip")
      }
    ]
  } "coderabbit-cli"
}

# Grok Build (formerly Cursor): Cursor's download API names the current stable
# version, its build commit and the .deb URL. The commit is part of the URL
# and not derivable from the version, so it is pinned and rewritten too.
def up-grok-build [check: bool] {
  let file = "pkgs/grok-build/package.nix"
  let meta = (http get "https://api2.cursor.sh/updates/api/download/stable/linux-x64/cursor")
  let cur = (extract $file 'version = "(?<x>[^"]+)"')
  let latest = $meta.version
  update-one "grok-build" $file $cur $latest $check {||
    [
      {from: $'version = "($cur)";', to: $'version = "($latest)";'}
      {
        from: $'commit = "(extract $file 'commit = "(?<x>[0-9a-f]+)"')";'
        to: $'commit = "($meta.commitSha)";'
      }
      {
        from: (extract $file 'hash = "(?<x>sha256-[^"]+)"')
        to: (prefetch-sri $meta.debUrl)
      }
    ]
  } "grok-build"
}

# One Artcraft pin as it is laid out in pkgs/artcraft/sources.nix — the exact
# text `rewrite` swaps, so it must match nixfmt's layout of that file.
def artcraft-entry [app: string, version: string, hash: string]: nothing -> string {
  $"  ($app) = {\n    version = \"($version)\";\n    hash = \"($hash)\";\n  };"
}

def artcraft-pins [file: path] {
  # Parse the three-line Nix stanzas structurally. `collect | parse` started
  # failing in Nushell 0.109 with `eval_block_with_input`, which made the last
  # update-vendored target look like a broken pipe to Preflight.
  open --raw $file
  | lines
  | window 3
  | where { |row| $row.0 =~ '^  [a-z]+ = \{' }
  | each { |row|
    let app = ($row.0 | str replace -r '^  ([a-z]+) = \{' '$1')
    let version = ($row.1 | str replace -r '^    version = "([^"]+)";' '$1')
    let hash = ($row.2 | str replace -r '^    hash = "([^"]+)";' '$1')
    { app: $app version: $version hash: $hash }
  }
}

# The Artcraft suite (storytold): thirteen apps, one GitHub repo each, each
# versioned on its own cadence, all pinned in one file. up-github cannot drive
# it — `extract` reads only the first `version =` — so every entry is parsed
# and rewritten by its app name. The suite reports as ONE summary row; its
# `latest` column names what moved.
#
# No build attr: the bundles are not a flake package. prefetch-sri has already
# downloaded and hashed each new asset, and the next system build installs it
# (nix-flatpak reinstalls an app whose bundle hash changed).
def up-artcraft [check: bool] {
  let file = "pkgs/artcraft/sources.nix"
  let pins = (artcraft-pins $file | collect)
  if ($pins | is-empty) {
    error make {msg: $"no pins parsed from ($file) — layout changed?"}
  }
  let stale = (
    $pins
    | each { |p| $p | insert latest (github-latest $"storytold/($p.app)") }
    | where { |p| $p.latest != $p.version }
  )
  let current = $"($pins | length) apps"
  if ($stale | is-empty) {
    return {package: "artcraft" current: $current latest: $current action: "up to date"}
  }
  # One app per line: thirteen names on one line made the summary table wide
  # enough to squeeze the action column down to a letter per row.
  let moved = ($stale | each { |p| $"($p.app) ($p.latest)" } | str join "\n")
  if $check {
    return {package: "artcraft" current: $current latest: $moved action: "update available"}
  }
  rewrite $file (
    $stale | each { |p|
      let url = $"https://github.com/storytold/($p.app)/releases/download/v($p.latest)/($p.app)-($p.latest)-linux-x86_64.flatpak"
      {
        from: (artcraft-entry $p.app $p.version $p.hash)
        to: (artcraft-entry $p.app $p.latest (prefetch-sri $url))
      }
    }
  )
  print "artcraft: updated (installed at next rebuild — not a flake package)"
  {package: "artcraft" current: $current latest: $moved action: "updated"}
}

def main [
  package?: string
  --check        # report only, change nothing
  --keep-failed  # leave a bump whose build fails in the tree, to fix by hand
] {
  cd (git rev-parse --show-toplevel | str trim)
  $env.STEELBORE_KEEP_FAILED = $keep_failed
  let known = [
    "claude-desktop" "chrome-remote-desktop" "ollama"
    "goose-desktop" "opencode-desktop" "github-copilot-app"
    "adguardvpn-cli" "browseros" "obscura" "codex-desktop"
    "coderabbit-cli" "artcraft" "grok-build"
  ]
  let targets = if $package == null {
    $known
  } else if $package in $known {
    [$package]
  } else {
    error make {msg: $"unknown package '($package)' — one of: ($known | str join ', ')"}
  }
  # Collect before returning so the summary prints as one table (streaming
  # would split it around the slower network calls).
  #
  # Each package is isolated in its own try/catch so ANY failure — an upstream
  # API 404, a moved release asset, a prefetch timeout, a broken build — costs
  # you that one package instead of every package after it in the list.
  let total = ($targets | length)
  let results = ($targets | enumerate | each {|item|
    let idx = ($item.index + 1)
    let t = $item.item
    print $"[($idx)/($total)] checking ($t) …"
    try {
    match $t {
      "claude-desktop" => (up-claude $check)
      "chrome-remote-desktop" => (up-crd $check)
      "codex-desktop" => (up-codex $check)
      "coderabbit-cli" => (up-coderabbit $check)
      "ollama" => (up-github "ollama" "ollama/ollama" {|v|
        $"https://github.com/ollama/ollama/releases/download/v($v)/ollama-linux-amd64.tar.zst"
      } $check)
      # block/goose was transferred to aaif-goose/goose; the old URLs still
      # redirect, but query the canonical org so this keeps working when they stop.
      "goose-desktop" => (up-github "goose-desktop" "aaif-goose/goose" {|v|
        $"https://github.com/aaif-goose/goose/releases/download/v($v)/goose_($v)_amd64.deb"
      } $check)
      "opencode-desktop" => (up-github "opencode-desktop" "anomalyco/opencode" {|v|
        $"https://github.com/anomalyco/opencode/releases/download/v($v)/opencode-desktop-linux-amd64.deb"
      } $check)
      "github-copilot-app" => (up-github "github-copilot-app" "github/app" {|v|
        $"https://github.com/github/app/releases/download/v($v)/GitHub-Copilot-linux-x64.deb"
      } $check)
      # Tags are "v1.7.12-release" but the version string is "1.7.12", so the
      # suffix is stripped for comparison and re-added in the download URL.
      "adguardvpn-cli" => (up-github "adguardvpn-cli" "AdguardTeam/AdGuardVPNCLI" {|v|
        $"https://github.com/AdguardTeam/AdGuardVPNCLI/releases/download/v($v)-release/adguardvpn-cli-($v)-linux-x86_64.tar.gz"
      } $check '^v[0-9].*-release$' '-release')
      "browseros" => (up-browseros $check)
      # Source-built, two hashes, no release asset — see up-obscura.
      "obscura" => (up-obscura $check)
      # Thirteen apps in one pin file — see up-artcraft.
      "artcraft" => (up-artcraft $check)
      "grok-build" => (up-grok-build $check)
    }
    } catch {|err|
      {package: $t, current: "?", latest: "?", action: $"error: ($err.msg)"}
    }
  })

  # Surface problems after the table rather than leaving them to be spotted in
  # a column — a bad row is easy to miss in an eight-row summary.
  let failed = ($results | where {|r| ($r.action | str starts-with "build failed") or ($r.action | str starts-with "error:") })
  if not ($failed | is-empty) {
    print ""
    print $"($failed | length) of ($results | length) package\(s\) need attention:"
    for f in $failed {
      print $"  ($f.package): ($f.action)"
    }
    if $keep_failed {
      print "Files may already carry the new version/hash — review with `git diff`."
    } else {
      print "Failed bumps were reverted; re-run with --keep-failed to work on one."
    }
  }
  $results
}
