# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — muse-laptop-bridge: joins the tailnet as its own node and
# forwards its port 22 to the local SSH server
#
# Cargo.toml, Cargo.lock and src/ are Muse's archive
# (muse-laptop-bridge-v2.tar.gz), unmodified, under MIT OR Apache-2.0.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "muse-laptop-bridge";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
    ];
  };

  cargoLock.lockFile = ./Cargo.lock;

  # The cargo setup hook points aws-lc-sys at a system AWS-LC and exports it
  # over `env`; build the crate's own copy.
  preBuild = ''
    export AWS_LC_SYS_USE_SYSTEM=0
  '';

  meta = {
    description = "Forwards a tailnet node's port 22 to the local SSH server, using tailscale-rs";
    license = with lib.licenses; [
      mit
      asl20
    ];
    mainProgram = "muse-laptop-bridge";
    platforms = lib.platforms.linux;
  };
}
