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
    version = "0.22.0";
    hash = "sha256-TgcvW/ayxkANdo/V1Rjs9QtEectc4d530yg9ABTL3ok=";
  };
  photocraft = {
    version = "0.24.6";
    hash = "sha256-ZkpD/1r1rguJdk+n2U5nULEpcJAZRvvP4TFTGZj1GY0=";
  };
  vectorcraft = {
    version = "0.27.0";
    hash = "sha256-zS2c3yMI+krOKrlrpepUwzmqcxouXONYPFuH7JhR+RI=";
  };
  filmcraft = {
    version = "0.21.1";
    hash = "sha256-MkqIxe92pYnSc984lo34+BwnRVjZP1BgQ5FAzkfBXwc=";
  };
  lightcraft = {
    version = "0.23.0";
    hash = "sha256-mWN2WJvTyr95UcVvpTsL37gBUHteV/hRRVORYmpufpo=";
  };
  pdfcraft = {
    version = "0.23.2";
    hash = "sha256-yp3vkyew6iR2Cuwq8G2rKXsni8JFytQwJutLKkdqZHU=";
  };
  effectcraft = {
    version = "0.27.0";
    hash = "sha256-C7WWPeOF8sFWnDU6i5tTYKTuk1p8nkzg50hBM4J6OS0=";
  };
  designcraft = {
    version = "0.23.0";
    hash = "sha256-Cwcp5SaldWI0IpfTKA9RVXjg7VBySIhiULeu289cirE=";
  };
  figcraft = {
    version = "0.21.0";
    hash = "sha256-vlWDxpknSc76gq+qkGbFOuitH6RtwNu4GQe0uw+r4xQ=";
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
    version = "0.22.1";
    hash = "sha256-6UffenI4F3LepqN8nZnLb8VzY36HtRZ5HFCbjF3KyXU=";
  };
  gridcraft = {
    version = "0.20.0";
    hash = "sha256-Yij5PYRS8tUvo0HQXIV0euFtWZfIMood0dBdvfAo/4w=";
  };
}
