---
name: steelbore-brightness
description: Read or change the laptop screen brightness on Steelbore OS Bravais with steelbore-brightness. Use when asked how bright the screen is, to dim or brighten it, or to open the brightness slider.
license: GPL-3.0-or-later
---

<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# steelbore-brightness

- Read: `steelbore-brightness get --json` (fields: device, percent, raw, max, changed).
- Set: `steelbore-brightness set 60`, `set +10`, `set -10`, `up`, `down --step 10`.
- Preview: add `--dry-run`.
- The floor is 1 %. `set 0` needs `--force` and turns the panel black.
- `popup` toggles the slider window on the Niri, Margo and LeftWM bars.
- `tui` needs a terminal. Do not run it from an agent.
- `--term-protocols=-keyboard` turns off the slider's kitty keyboard protocol;
  `SPACECRAFT_TERM_PROTOCOLS` does the same, and the flag wins.
- Exit codes: 0 ok, 2 usage, 3 no backlight or no bar, 4 permission.
- External monitors are not covered.
