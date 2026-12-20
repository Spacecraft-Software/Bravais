# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — ThinkPad (Intel i7-8665U, Whiskey Lake)
#
# Per-machine config. Shared host settings live in ../common.nix; only the
# machine-specific bits are set here.
{
  primaryUser,
  ...
}:

{
  imports = [
    ../common.nix
    ./hardware.nix
  ];

  networking.hostName = "steelbore-thinkpad";

  steelbore.hardware = {
    android.enable = true;
    audioLed.enable = true;
    bluetooth.enable = true;
    fingerprint.enable = true;
    intel.enable = true;
    touchpad.enable = true;
  };

  # Only the mouse interfaces: the USB receiver also exposes keyboards with
  # the same vendor/product pair. Confirm names with `escapepod device list`.
  steelbore.desktops.mouseWorkspaceNav.deviceNames = [
    "UGREEN Receiver  Mouse"
    "UGREEN BLE Mouse"
  ];
  # The touchpad, read (never grabbed) for swipes on LeftWM and COSMIC;
  # `escapepod device list` shows it with the status `swipes`.
  steelbore.desktops.mouseWorkspaceNav.touchpadNames = [ "Elan Touchpad" ];

  # Remote access into this machine (headless X11 virtual session via LeftWM).
  # One-time Google authorization is manual — see modules/services/chrome-remote-desktop.nix.
  # Waydroid is Wayland-only: it works under Niri, GNOME, COSMIC and Plasma's
  # Wayland session, and NOT under LeftWM (startx/X11, no X11 backend exists).
  steelbore.services.waydroid.enable = true;

  # GNU Guix beside Nix: guix-daemon and /gnu/store, for build-testing the
  # Guix package definitions Spacecraft Software projects ship (Standard §5.5).
  steelbore.services.guix.enable = true;

  # Disabled 2026-10-02; flip back to re-enable (the host registration in
  # ~/.config/chrome-remote-desktop is left in place).
  steelbore.services.chromeRemoteDesktop = {
    enable = false;
    user = primaryUser;
  };

  # Load i915 in the initrd so Fairing's first frame goes to the real
  # driver. Without it i915 loads at ~5.9 s in stage 2, unbinds simpledrm
  # and blanks the screen for ~0.3 s while the splash re-acquires it. Costs
  # ~0.25 s before the first frame and ~6 MiB of initrd (i915 firmware for
  # every Intel GPU generation): re-measure the initrd against the ESP
  # budget (constraint #43). Applies only while Fairing is the splash;
  # Plymouth keeps i915 out of its initrd.
  steelbore.fairing.kmsModules = [ "i915" ];

  # i7-8665U is x86-64-v3 (AVX2/BMI2/FMA) but has NO AVX-512, so v4 would
  # emit illegal instructions on this CPU. Pin to v3.
  steelbore.platform.x86_64 = {
    enable = true;
    marchLevel = "v3";
  };
}
