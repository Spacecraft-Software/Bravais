# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Memory headroom & OOM resilience
#
# Why: the machine has 31 GB RAM and *zero* swap, and systemd-oomd — though active —
# monitored no cgroups, so it never acted. A heavy `cargo`/`rustc`/`mold` build could
# spike memory past RAM with no cushion and no working guard, and the kernel's hard kill
# took the zellij server (and its panes, including the Claude Code session) down with it.
# This module gives the system memory headroom plus a name-aware OOM guard that kills the
# *build* instead of the multiplexer.
{
  config,
  lib,
  options,
  pkgs,
  ...
}:

let
  # The Flatpak browsers (modules/packages/flatpak.nix). Flatpak runs each launch in a
  # transient scope named app-flatpak-<appId>-<n>.scope; a drop-in on the prefix up to that
  # last dash applies to every one of them, and its Slice= wins over the slice the scope
  # was created in (measured on systemd 260, transient scopes included).
  flatpakBrowsers = [
    "com.google.Chrome"
    "com.microsoft.Edge"
    "com.opera.Opera"
    "com.brave.Browser"
  ];
in
{
  # zram — ~16 GB of compressed, RAM-backed swap (zstd). Absorbs transient build spikes;
  # far faster than disk swap, no SSD wear. Highest priority so it fills before any future
  # disk swap. (A previous zram was added imperatively and lost on reboot — this persists it.)
  zramSwap = {
    enable = true;
    algorithm = "zstd";
    memoryPercent = 50;
    priority = 100;
  };

  # earlyoom — the PRIMARY guard. It triggers on a free-memory threshold (faster than oomd's
  # sustained-pressure window) and SIGTERMs, then SIGKILLs, the *preferred* process: it kills
  # the build (rustc/cargo/mold/…) or a browser process by name and avoids the multiplexer,
  # the session and a long fuzzing run.
  #
  # The regexes match /proc/PID/comm, the first 15 bytes of the name. Browsers are preferred
  # because the processes that grow are their tab renderers, which the browser expects to
  # lose: the tab shows a crash page and the rest of the browser runs on. On 2026-12-03 the
  # kernel's own OOM killer, not earlyoom, took one 9-10 GB Chrome renderer twice.
  # `Isolated Web Co` and `Web Content` are Firefox's content processes. A fuzzer is named
  # `fuzz-<project>` to be spared: a day-long run is lost with its parent, and libFuzzer
  # already caps each job (-rss_limit_mb).
  services.earlyoom = {
    enable = true;
    freeMemThreshold = 8; # SIGTERM the preferred memory hog below 8% free RAM
    freeMemKillThreshold = 4; # escalate to SIGKILL below 4%
    freeSwapThreshold = 10;
    enableNotifications = true; # desktop notification names the killed process
    extraArgs = [
      "--prefer"
      "(^|/)(cargo|rustc|cc1|cc1plus|lld|ld|mold|rust-analyzer|clippy-driver|cargo-clippy|chrome|chromium|brave|msedge|opera|browseros|firefox|Isolated Web Co|Web Content)$"
      "--avoid"
      "(^|/)(zellij|claude|node|nu|bash|sshd|systemd|niri|Xwayland|fuzz-.+)$"
    ];
  };

  # Browsers, capped together. Each Flatpak browser's scope is moved into app-browsers.slice
  # (a child of app.slice), whose limits cover every browser at once: past MemoryHigh the
  # kernel reclaims their memory first and slows them, past MemoryMax and MemorySwapMax it
  # kills a process inside the slice (a renderer: one tab) instead of anything outside it.
  # Every percentage is of RAM, MemorySwapMax's included: systemd 260 resolves it against
  # RAM, not swap as its man page says (measured: MemorySwapMax=50% gave a memory.swap.max
  # of 15.5 GiB on 31 GiB of RAM and 15.5 GiB of swap, so it capped nothing). Half the swap
  # is therefore half of zram's share of RAM. On a 31 GB machine with 15.5 GB of zram that
  # is about 15.5 GB of RAM before throttling, 18.6 GB at most, and 7.75 GB of swap.
  # `browser-cap off` lifts the cap until logout and `browser-cap on` restores it
  # (pkgs/browser-cap).
  # Measured before this: two Chrome scopes held 17.6 GB of RAM and 7.9 GB of swap, and
  # a single renderer reached 10 GB. Firefox and BrowserOS are not Flatpaks; each desktop
  # names their scopes differently, so they are covered by earlyoom's --prefer only.
  #
  # OOMPolicy=continue: by default (stop) systemd stops a whole scope once the kernel kills
  # any process in it, so one renderer killed on 2026-12-03 closed all of Chrome
  # ("Failed with result 'oom-kill'"). With continue the browser loses that tab only.
  systemd.user.slices.app-browsers = {
    description = "Web browsers";
    sliceConfig = {
      MemoryHigh = "50%";
      MemoryMax = "60%";
      MemorySwapMax = "${toString (config.zramSwap.memoryPercent / 2)}%";
    };
  };
  # `browser-cap status|off|on` (pkgs/browser-cap): the cap above, lifted until logout
  # and restored, through the user manager, without root or a rebuild.
  environment.systemPackages = [ (import ../../pkgs { inherit pkgs; }).browser-cap ];

  systemd.user.units = lib.listToAttrs (
    map (
      appId:
      lib.nameValuePair "app-flatpak-${appId}-.scope" {
        overrideStrategy = "asDropin";
        text = ''
          [Scope]
          Slice=app-browsers.slice
          OOMPolicy=continue
        '';
      }
    ) flatpakBrowsers
  );

  # systemd-oomd — pressure-based BACKSTOP. It was monitoring zero cgroups; enable it on the
  # root and all user slices so sustained memory-pressure stalls are caught after earlyoom.
  systemd.oomd = {
    enable = true;
    enableRootSlice = true;
    enableUserSlices = true;
  };

  # Diagnostics — so a recurrence is *capturable* (the last one left no proof: no persistent
  # evidence of what was killed). Both are NixOS defaults, affirmed here so they can't
  # silently regress.
  # `services.journald.storage` was renamed to
  # `services.journald.settings.Journal.Storage` on nixos-unstable, where the old
  # spelling still resolves but warns. Stable 26.05 declares ONLY the old one, so a
  # straight rename fails to evaluate there. Select on what the channel actually
  # declares -- same shape as the package fallbacks in constraint #5 -- and delete
  # the `else` branch once stable carries `settings`.
  services.journald =
    if options.services.journald ? settings then
      { settings.Journal.Storage = "persistent"; }
    else
      { storage = "persistent"; };
  systemd.coredump.enable = true;
}
