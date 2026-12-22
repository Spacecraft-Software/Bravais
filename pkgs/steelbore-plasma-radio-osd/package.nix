# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — steelbore-plasma-radio-osd (Plasma's radio popups) package
{
  lib,
  rustPlatform,
  systemd,
}:

rustPlatform.buildRustPackage {
  pname = "steelbore-plasma-radio-osd";
  version = "0.1.0";

  src = lib.cleanSource ./.;

  cargoLock.lockFile = ./Cargo.lock;

  env.STEELBORE_BUSCTL = lib.getExe' systemd "busctl";

  meta = {
    description = "Shows Plasma's own Bluetooth, Wi-Fi and airplane-mode popups when a radio is switched";
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore-plasma-radio-osd";
    platforms = lib.platforms.linux;
  };
}
