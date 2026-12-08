# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Goose Desktop release pin (github:aaif-goose/goose)
#
# The upstream release `version` and the SRI `hash` of its
# `io.github.block.Goose_stable_x86_64.flatpak` release asset.
# modules/packages/flatpak.nix fetches it and installs it as a bundle.
#
# Vendored pin — never edit by hand; `nu pkgs/update-vendored.nu goose-desktop`
# rewrites it (or `preflight --update-vendored`).
{
  version = "1.62.0";
  hash = "sha256-p/zM5M016PEu41cqJrHsUA2OW42epiBUBCPZI6qvHYU=";
}
