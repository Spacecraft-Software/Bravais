# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Boot Configuration
{
  config,
  pkgs,
  ...
}:

{
  # Bootloader: systemd-boot
  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = true;
  # The ESP is 196 MiB and each XanMod kernel+initrd pair is ~54 MiB, so it
  # holds three and no more; the installer prunes entries beyond the limit
  # BEFORE copying the new kernel (constraint #42).
  boot.loader.systemd-boot.configurationLimit = 3;
  # Windows was removed from this machine, but its loader stayed on the ESP,
  # and systemd-boot auto-detects EFI/Microsoft/Boot/bootmgfw.efi as a
  # "Windows Boot Manager" menu entry for as long as the file exists — the
  # NixOS installer only manages EFI/nixos and loader/. Deleting the directory
  # here runs on every switch (preflight, `rebuild` and rebuild-classic.sh alike) and
  # frees ESP space toward constraint #42. Remove this if Windows is ever
  # reinstalled: the hook would delete the new install's loader too. The hook
  # runs with an empty PATH, so every command is a store path.
  boot.loader.systemd-boot.extraInstallCommands = ''
    windows_loader="${config.boot.loader.efi.efiSysMountPoint}/EFI/Microsoft"
    if [ -d "$windows_loader" ]; then
      echo "removing stale Windows loader at $windows_loader"
      ${pkgs.coreutils}/bin/rm -rf -- "$windows_loader"
    fi
  '';
  # zstd -19 rather than the default level: ~4 MiB smaller per initrd, which
  # is what lets the Plymouth splash fit three generations (constraint #43).
  # Costs tens of seconds per initrd rebuild. Never add `--long`: the kernel's
  # zstd decompressor has a bounded window and there is no build-time signal.
  boot.initrd.compressorArgs = [
    "-19"
    "-T0"
  ];

  # Kernel: XanMod Latest (performance-optimized)
  boot.kernelPackages = pkgs.linuxPackages_xanmod_latest;

  # No kernel-module lists here — one owner per fact: machine-scan facts
  # (initrd modules) live in the generated hosts/<machine>/hardware.nix;
  # vendor modules (kvm-intel) live in modules/hardware/intel.nix.

  # Checkers for the removable-media filesystems this machine meets, so a
  # dirty drive can be repaired on the spot from a root shell
  # (`sudo fsck.exfat /dev/sdX1`). ext2/3/4 and FAT are already present:
  # NixOS adds the checker for every filesystem in `fileSystems` (root and
  # the ESP). These options only install the tools (`system.fsPackages`).
  # udisks2 is untouched: it still mounts both with the kernel drivers, and
  # GNOME Disks' "Check Filesystem" keeps running the tools nixpkgs pins
  # inside udisks itself, not these.
  #   exfat — exfatprogs (C): fsck.exfat, mkfs.exfat. The Expansion drive
  #           holding the Nix build scratch is exFAT, and every unclean
  #           unplug leaves it dirty (constraint #59).
  #   ntfs  — the package depends on the channel. Stable: ntfs3g (C), with
  #           ntfsfix (clears the dirty flag, repairs basic damage) and
  #           mkfs.ntfs. Unstable, with a 7.1+ kernel: ntfsprogs-plus (C),
  #           a full checker (fsck.ntfs / ntfsck) and mkfs.ntfs, but no
  #           ntfsfix. External drives (Seagate's included) ship NTFS.
  # No Rust implementation of either exists to prefer.
  boot.supportedFilesystems = {
    exfat = true;
    ntfs = true;
  };
}
