# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Artcraft suite release pins (storytold, github:storytold/<app>)
#
# One entry per app: the upstream release `version` and the SRI `hash` of its
# `<app>-<version>-linux-x86_64.flatpak` release asset. Each key is both the
# GitHub repo name and the Flatpak id suffix (`ai.storyteller.<key>`).
# modules/packages/flatpak.nix fetches these and installs them as bundles.
#
# Vendored pins — never edit by hand; `nu pkgs/update-vendored.nu artcraft`
# rewrites them (or `preflight --update-vendored`). The suite versions each
# app on its own cadence, so the entries do not move together.
{
  wordcraft = {
    version = "0.19.1";
    hash = "sha256-ec48oixafPAa8p+HaZJTK/xVZJSs6ZDVpCSjIzLEbmw=";
  };
  photocraft = {
    version = "0.23.1";
    hash = "sha256-XJ3rWPB71U8yOl2YW+0pW0xbFXieAmUeLyA9Xo7yEaU=";
  };
  vectorcraft = {
    version = "0.25.1";
    hash = "sha256-wktyYWDyIXQzkg8+Fkuo8/TknbkfGTto1Pb753tYeRg=";
  };
  filmcraft = {
    version = "0.21.0";
    hash = "sha256-fB1KmfFRI64FgvwNo8RiuwzUex4B4J5Sq2s40emvTYQ=";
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
    version = "0.19.0";
    hash = "sha256-XeXD0YtNROPpJABJqVrRAptaZQCItNDwRJ6hv2Wjh/Y=";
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
