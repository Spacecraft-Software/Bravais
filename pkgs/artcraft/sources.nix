# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Artcraft suite release pins (storytold, github:storytold/<app>)
#
# One entry per app: the upstream release `version` and the SRI `hash` of its
# `<app>-<version>-linux-x86_64.flatpak` release asset. Each key is both the
# GitHub repo name and the Flatpak id suffix (`ai.storyteller.<key>`).
# modules/packages/flatpak.nix fetches these and installs them as bundles.
#
# Vendored pins — never edit by hand; `nix run .#update-vendored -- artcraft`
# rewrites them (or `preflight --update-vendored`). The suite versions each
# app on its own cadence, so the entries do not move together.
{
  wordcraft = {
    version = "0.21.0";
    hash = "sha256-MzpQx93/DY23bQwO8rkAHaH6IpbzqOHtHSfwLEDWE8A=";
  };
  photocraft = {
    version = "0.24.6";
    hash = "sha256-ZkpD/1r1rguJdk+n2U5nULEpcJAZRvvP4TFTGZj1GY0=";
  };
  vectorcraft = {
    version = "0.25.3";
    hash = "sha256-dFa0Z5x44At2Wo5JMvE4rZmqC6u4ry5PIwpEhVnxChk=";
  };
  filmcraft = {
    version = "0.21.1";
    hash = "sha256-MkqIxe92pYnSc984lo34+BwnRVjZP1BgQ5FAzkfBXwc=";
  };
  lightcraft = {
    version = "0.22.0";
    hash = "sha256-pLUKwOrCl4Rn9TPhM1/SlXrt3uNx58lPl0YbKGmu17I=";
  };
  pdfcraft = {
    version = "0.23.2";
    hash = "sha256-yp3vkyew6iR2Cuwq8G2rKXsni8JFytQwJutLKkdqZHU=";
  };
  effectcraft = {
    version = "0.26.0";
    hash = "sha256-kGSemSsGTLXAZ4VdrMsZ86PYMuOkM1v0NEHPrjDjDnA=";
  };
  designcraft = {
    version = "0.22.0";
    hash = "sha256-qny6qVnwPWGWec7UUmbJ8WFQiPhmoDjqIX8rcOOR71g=";
  };
  figcraft = {
    version = "0.20.0";
    hash = "sha256-u/M5c/SBtPfBswFQwWwgTolfDyrzl0e9WZFmbwwqksI=";
  };
  soundcraft = {
    version = "0.21.0";
    hash = "sha256-N9rPyLVJlooRP4sxDRUCI9kjNGhzZn/QnzyVOCpya1M=";
  };
  deckcraft = {
    version = "0.20.0";
    hash = "sha256-k5BrzfJCRyqHROih6I6OljpFRc97LFMqHRrNIpEugpc=";
  };
  cadcraft = {
    version = "0.21.0";
    hash = "sha256-JETc81yMxEDYcjdY2HkyZI4tXlmUj1WQhxDu2b9mjzo=";
  };
  gridcraft = {
    version = "0.20.0";
    hash = "sha256-Yij5PYRS8tUvo0HQXIV0euFtWZfIMood0dBdvfAo/4w=";
  };
}
