# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — Fingerprint Reader Support
{
  config,
  lib,
  pkgs,
  ...
}:

let
  # ---------------------------------------------------------------------------
  # Fingerprint policy — the single authoritative statement of where a
  # fingerprint is accepted on this machine.
  #
  # THE RULE: fingerprint AUTHENTICATES; it cannot DECRYPT. Everywhere a
  # fingerprint usefully touches a secret, it works by gating *release* of
  # something the LOGIN KEYRING holds — and the login keyring is opened by the
  # password typed at greetd. Password-at-greetd is therefore the root of
  # trust, and fingerprint is the convenience layer above it. `gitway biometric
  # status` says the same thing about its own feature: "the passphrase is
  # protected by your login keyring, not by the fingerprint".
  #
  # THE MECHANISM: pam_fprintd.so is `sufficient` at PAM order 11400, and
  # pam_gnome_keyring.so sits at 12200. So ANY successful fingerprint
  # short-circuits `auth` before the keyring module ever receives a password.
  # Any service that (a) starts a session, or (b) needs PAM_OLDAUTHTOK, must
  # therefore refuse fingerprint or it will silently do nothing useful.
  #
  # WHY THESE LISTS EXIST AT ALL: `security.pam.services.<name>.fprintAuth`
  # DEFAULTS to `services.fprintd.enable`. Enabling fprintd therefore put
  # pam_fprintd into 28 of this system's 32 PAM services — including chsh,
  # chfn, chpasswd, useradd, userdel, groupdel and su, none of which anyone
  # chose. The lists below replace that inheritance with an explicit statement.
  #
  # Verify after a rebuild:
  #   grep -l pam_fprintd /etc/pam.d/* | sort   # must equal fprintAllow exactly
  #   ls /etc/pam.d | wc -l                     # must NOT grow — declaring a
  #                                             # PAM service CREATES it
  #                                             # (CONSTRAINTS.md #9, read
  #                                             # in reverse)
  # ---------------------------------------------------------------------------

  # cosmic-greeter wears two hats, so its classification follows a config
  # option rather than a comment nobody will re-read.
  #
  # On this host greetd is the display manager and
  # `services.displayManager.cosmic-greeter.enable` is false, so cosmic-greeter
  # is ONLY the COSMIC lock screen. That is confirmed live rather than assumed:
  #   pam_fprintd(cosmic-greeter:auth): ReleaseDevice failed ...
  # was logged mid-session, while a session was already running. As a lock
  # screen it sits in exactly gtklock's position -- locking the screen does not
  # lock the keyring, so the 11400/12200 inversion is harmless there and
  # fingerprint is a pure win. It is the user's primary fingerprint use.
  #
  # The moment it becomes the display manager it is a SESSION-ENTRY path and
  # inherits greetd's problem wholesale: a fingerprint login would mint a
  # session with a locked keyring. Hence the toggle below rather than a fixed
  # list membership.
  cosmicGreeterIsLockScreen = !config.services.displayManager.cosmic-greeter.enable;

  # Pure authorization decisions. Nothing here has to decrypt anything, so a
  # fingerprint is a complete substitute for the password. pam_fprintd is
  # `sufficient` in every one, so a failed or unsupported scan falls through to
  # the password prompt — you can never be locked out.
  fprintAllow = [
    "sudo" # sudo-rs
    "sudo-i"
    "polkit-1" # GUI privilege escalation (Flatpak installs, fprintd enrolment)
    "gtklock" # screen unlock — see the ordering note in modules/core/security.nix
    "swaylock" # not installed today; harmless and correct if it ever is
    "xlock"
    "vlock"
    "kde-fingerprint" # KDE's own dedicated fprint service; inert outside Plasma
  ]
  ++ lib.optional cosmicGreeterIsLockScreen "cosmic-greeter";

  # Everything else, in three groups.
  fprintDeny = [
    # --- Session entry -------------------------------------------------------
    # A fingerprint here mints a session whose login keyring is still locked.
    # Chromium-family browsers then find no reachable Safe Storage key, mint a
    # fresh random one, and silently drop every saved login — this is what
    # logged Opera out on 2026-07-21 and Chrome on 2026-07-25.
    #
    # `login` is the TTY path and carries enableGnomeKeyring at 12200, exactly
    # like greetd — and at a TTY there is no Mod+Shift+U to repair it
    # afterwards. Note greetd defines its own PAM service and does NOT inherit
    # the `login` service's default, so it is named explicitly.
    # cosmic-greeter is classified below, because it depends on a config option.
    "greetd"
    "login"

    # --- Needs PAM_OLDAUTHTOK ------------------------------------------------
    # Authenticating by fingerprint never populates the OLD authentication
    # token, so pam_gnome_keyring's password stanza runs and cannot re-encrypt
    # the keyring it exists to re-key. The module would be present and still do
    # nothing. `passwd` is the ONLY place the login keyring can be re-keyed.
    "passwd"
    "chpasswd"

    # --- Account/identity mutation --------------------------------------
    # Prove you know the password before changing who someone is.
    "chsh"
    "chfn"
    "useradd"
    "userdel"
    "usermod"
    "groupadd"
    "groupdel"
    "groupmod"
    "groupmems"

    # --- su: authenticates the TARGET, and has no wheel gate --------------
    # The obvious question is "sudo takes my fingerprint, why not su?", and the
    # answer is that they authenticate different people. `sudo` authenticates
    # the INVOKING user — you — which is why it asks for your password. `su`
    # authenticates the TARGET user, which is why it asks for root's. So
    # allowing fingerprint here would not let you use YOUR finger: it would
    # require a fingerprint enrolled for ROOT. There is none —
    # /var/lib/fprint/ holds only the primary user — so listing su in
    # fprintAllow today would change nothing except adding a failed scan
    # before the password prompt.
    #
    # Enrolling one for root is where it turns bad. `/etc/pam.d/su` contains
    # ZERO pam_wheel entries, so nothing restricts who may attempt it: any
    # local account could then become root by presenting that finger. `sudo`
    # is gated by `security.sudo-rs.execWheelOnly = true`
    # (modules/core/security.nix), so the same finger only escalates for wheel
    # members. That asymmetry is the reason su stays denied, not any property
    # of fingerprints.
    #
    # `sudo -i` is the wheel-gated equivalent of `su -`, and it is already in
    # fprintAllow. Use that.
    "su"
    "su-l"

    # --- LeftWM's X11 locker ----------------------------------------------
    # xsecurelock (CONSTRAINTS.md #45) opens its PAM conversation when the
    # first key wakes its prompt. pam_fprintd is `sufficient` ahead of
    # pam_unix, so allowing it here would hold the password prompt back
    # until a fingerprint scan timed out, on every unlock. Unlock it by
    # password; the keyring is already open, as it is under gtklock. (i3lock,
    # its predecessor, was denied for the same wait.)
    "xsecurelock"

    # --- Non-conversational contexts --------------------------------------
    # These run with no interactive prompt to answer: fprintd's "Place your
    # finger on the reader" arrives as PAM_TEXT_INFO and then blocks, which is
    # a hang rather than a convenience. (Note this reasoning does NOT apply to
    # `su` above — a terminal is perfectly interactive; su is denied for the
    # target-user and wheel reasons instead.)
    "runuser"
    "runuser-l"
    "systemd-run0"
    "systemd-user"
    "cups"
  ]
  ++ lib.optional (!cosmicGreeterIsLockScreen) "cosmic-greeter";
in
{
  options.steelbore.hardware.fingerprint = {
    enable = lib.mkEnableOption "Fingerprint reader support";
  };

  config = lib.mkIf config.steelbore.hardware.fingerprint.enable {
    services.fprintd = {
      enable = true;

      # Use the TOD (Touch OEM Driver) framework with the VFS0090 driver
      # for the Synaptics 06cb:00bd sensor. The stock libfprint driver
      # enrolls but can't read back prints (enroll-duplicate /
      # NoEnrolledPrints). The upstream VFS0090 package is marked broken
      # due to an API change in libfprint 1.94.9+; we carry a local patch.
      tod = {
        enable = true;
        driver = (
          pkgs.libfprint-2-tod1-vfs0090.overrideAttrs (old: {
            # Fix API mismatch: fpi_ssm_next_state_delayed() dropped its
            # third parameter (callback) in libfprint 1.94.9+.
            postPatch = (old.postPatch or "") + ''
              substituteInPlace vfs0090.c \
                --replace-fail 'fpi_ssm_next_state_delayed (ssm, 200, NULL)' \
                               'fpi_ssm_next_state_delayed (ssm, 200)' \
                --replace-fail 'fpi_ssm_next_state_delayed (ssm, 100, NULL)' \
                               'fpi_ssm_next_state_delayed (ssm, 100)'
            '';
            meta = (old.meta or { }) // {
              broken = false;
            };
          })
        );
      };
    };

    # Keep the reader out of USB runtime suspend.
    #
    # The Synaptics 06cb:00bd sits at `power/control = auto` with a 2 s
    # autosuspend delay, and the vfs0090 firmware does not survive being woken
    # mid-scan: instead of resuming it drops off the bus and re-enumerates.
    # Measured on 2026-09-08 at 17:58:35, all within the same second --
    #
    #   kernel:  usb 1-9: USB disconnect, device number 5
    #   fprintd: Device reported an error during identify: device was disconnected
    #   cosmic-greeter: pam_fprintd(cosmic-greeter:auth): ReleaseDevice failed:
    #                   This device has been removed from the system.
    #   kernel:  usb 1-9: new full-speed USB device number 8
    #
    # From the user's side that reads as the lock screen showing "place your
    # finger on the reader" and then withdrawing the prompt a moment later,
    # before a finger can reach the sensor -- pam_fprintd gives up and falls
    # through to the password field. Pinning power/control to "on" costs a few
    # tens of milliwatts and removes the wake path entirely.
    #
    # TEST== guards the case where the attribute is absent, so the rule cannot
    # fail the udev ruleset on a machine without this device.
    # The S3 disconnect, and the one that actually breaks the lock screen.
    #
    # The autosuspend rule below stops the reader idling itself off the bus,
    # and it works -- power/control reads "on". It does nothing for S3, where
    # this reader is the ONLY USB device on the machine that fails to survive.
    # Measured 2026-09-18 across a single resume --
    #
    #   usb 1-6:  reset full-speed USB device number 3 using xhci_hcd
    #   usb 1-8:  reset high-speed USB device number 4 using xhci_hcd
    #   usb 1-10: reset full-speed USB device number 6 using xhci_hcd
    #   usb 1-9:  USB disconnect, device number 14
    #   usb 1-9:  new full-speed USB device number 15 using xhci_hcd
    #
    # Three devices reset IN PLACE and keep their device number; the reader
    # alone is torn down and re-created. One attribute separates them:
    #
    #   1-3, 1-6, 1-8, 1-10   power/persist = 1
    #   1-9  (06cb:00bd)      power/persist = 0
    #
    # Nothing in this tree and nothing in nixpkgs' udev rules sets that -- the
    # kernel does. 1-9 is the only one of the five with no in-kernel driver
    # bound to its interface (bDeviceClass ff, driven entirely from userspace
    # through libusb/usbfs), and USB_PERSIST is what permits the kernel to
    # re-probe a returning device in place instead of announcing a disconnect.
    # Enabling it makes the resume path re-enumerate and verify against the
    # stored descriptors and the serial number this device does publish
    # (30e700b28e25); should that check fail, the kernel falls back to exactly
    # today's logical disconnect, so the rule cannot leave things worse.
    #
    # It matters because fprintd 1.90.9 -- the TOD fork, pinned there because
    # TOD support was dropped upstream after it -- enumerates devices ONCE at
    # daemon startup and has no hotplug path. A re-created device leaves every
    # running fprintd holding a handle to one that no longer exists, and every
    # identify against it fails instantly. Keeping the device number stable
    # removes that problem instead of papering over it.
    #
    # TEST== guards both, so an absent attribute cannot fail the ruleset on a
    # machine without this device.
    services.udev.extraRules = ''
      # Synaptics 06cb:00bd fingerprint reader — no USB runtime suspend, and
      # survive S3 in place rather than being torn down and re-created.
      ACTION=="add", SUBSYSTEM=="usb", ATTR{idVendor}=="06cb", ATTR{idProduct}=="00bd", TEST=="power/control", ATTR{power/control}="on"
      ACTION=="add", SUBSYSTEM=="usb", ATTR{idVendor}=="06cb", ATTR{idProduct}=="00bd", TEST=="power/persist", ATTR{power/persist}="1"
    '';

    # NO powerDownCommands / resumeCommands HERE, DELIBERATELY.
    #
    # Between 2026-09-12 and 2026-09-18 this module stopped fprintd on both
    # sides of the sleep boundary, on the theory that a daemon which cannot
    # survive the suspend cannot be stale after it. It never worked, and by
    # 2026-09-18 the resume hook had become the cause of the failure rather
    # than its cure. The journal separates the two eras cleanly, because the
    # error text changed with them:
    #
    #   7x  to   2026-09-14  ReleaseDevice failed: ... has been removed from
    #                        the system                      (stale device)
    #   5x  from 2026-09-16  ReleaseDevice failed: Object does not exist at
    #                        path .../Fprint/Device/0         (no daemon)
    #
    # Both hooks lose a race against the lock screen, in opposite directions:
    #
    #   suspend  cosmic-greeter arms pam_fprintd as it locks, which D-Bus
    #            activates fprintd. systemd cancels a queued stop the moment a
    #            start arrives, so the hook reports "Job for fprintd.service
    #            canceled" and the daemon enters the freeze regardless. Where
    #            the greeter is already mid-identify it instead logs "fprintd
    #            name owner changed during operation!" -- the hook killing a
    #            live attempt, a regression in its own right.
    #
    #   resume   the greeter does NOT re-arm after a resume; its PAM
    #            conversation spans the sleep, so it gets exactly one attempt.
    #            On 2026-09-18 the start job issued at 22:43:04 completed at
    #            06:20:45 and the resume hook stopped it in that same second
    #            -- `systemctl status fprintd` shows Started immediately
    #            followed by Stopping -- so the one in-flight attempt lost its
    #            daemon and fell through to the password field. That is
    #            precisely the reported symptom: the prompt appears and is
    #            withdrawn before a finger can reach the reader.
    #
    # The persist rule above removes the reason the hooks existed, leaving
    # them nothing to do. Do not reintroduce them without first reading
    # power/persist on the reader -- if the device is resetting in place, a
    # stale daemon is not the problem in front of you.

    # Apply the policy declared above. Every name in both lists was taken from
    # a live `ls /etc/pam.d`, so this must not create any new PAM service —
    # diff the directory listing across the rebuild to prove it.
    #
    # `passwd` appears in fprintDeny; its companion `enableGnomeKeyring = true`
    # lives in modules/core/security.nix, because that is a keyring concern
    # rather than a fingerprint one. The two merge cleanly.
    security.pam.services = lib.mkMerge [
      (
        lib.genAttrs fprintAllow (_: {
          fprintAuth = true;
        })
        // lib.genAttrs fprintDeny (_: {
          fprintAuth = false;
        })
      )

      # RETRIES AFTER A RESUME, cosmic-greeter only (two; see the end of this note).
      #
      # The reader loses power in S3 even with power/persist=1. cosmic-greeter
      # arms pam_fprintd when it locks, BEFORE the suspend, so its one identify
      # dies on resume with "device was disconnected" and pam_fprintd returns
      # PAM_AUTHINFO_UNAVAIL ("ReleaseDevice failed: ... Power down failed:
      # 101" in the journal) -- the prompt shows for a second and gives way to
      # the password. A wrong password restarted PAM and the reader worked,
      # which is exactly what the retry below does without the wrong password.
      #
      # Only that code retries: a finger that does not match (PAM_AUTH_ERR,
      # PAM_MAXTRIES) skips the retry, so failed scans still reach the password
      # after the usual three tries.
      #
      # The jumps skip only the retries: `default=2` on the first scan skips
      # both, `default=1` on the first retry skips the second. Checked on
      # Linux-PAM with pam_debug standing in for each module (one retry
      # version): a correct password is still accepted after skipped retries,
      # and a retry never runs after a mismatch.
      #
      # TWO RETRIES, AND `debug` (2026-12-21). One retry stopped being enough:
      # after the 22:28 -> 00:21 sleep the lock screen offered no fingerprint
      # at all, and the journal held NO pam_fprintd or fprintd line for that
      # wake (fprintd just idle-exited 10 s later, cleanly) -- unlike the
      # 2026-12-21 18:53 wakes, which logged "device was disconnected" and are
      # the case the first retry covers. A second retry covers a reader that
      # needs longer than one failed attempt to come back. `debug` makes every
      # pam_fprintd call on this service log its result, so the next wake that
      # still fails says WHICH return code the stack saw. Remove `debug` once
      # a suspend -> resume -> fingerprint has been confirmed working.
      (lib.optionalAttrs cosmicGreeterIsLockScreen (
        let
          fprintdModule = "${config.services.fprintd.package}/lib/security/pam_fprintd.so";
          fprintdOrder = config.security.pam.services.cosmic-greeter.rules.auth.fprintd.order;
        in
        {
          cosmic-greeter.rules.auth = {
            fprintd.control = lib.mkForce "[success=done authinfo_unavail=ignore default=2]";
            fprintd.args = [ "debug" ];
            fprintd-retry = {
              order = fprintdOrder + 10;
              control = "[success=done authinfo_unavail=ignore default=1]";
              modulePath = fprintdModule;
              args = [ "debug" ];
            };
            fprintd-retry2 = {
              order = fprintdOrder + 20;
              control = "sufficient";
              modulePath = fprintdModule;
              args = [ "debug" ];
            };
          };
        }
      ))
    ];
  };
}
