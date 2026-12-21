#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Regenerate data/themes.json from the Steelbore palette contract
# (steelbore-color-palette/assets/steelbore.toml, Standard §11). Values are
# read, never retyped (§11.4): run this after the `construct` input moves, and
# commit the result. Usage:  python3 data/gen-themes.py <path-to-steelbore.toml>
import json
import sys
import tomllib

ROLES = ["background", "foreground", "accent", "structure", "success", "error", "warning", "focus"]

with open(sys.argv[1], "rb") as f:
    d = tomllib.load(f)

meta = d["meta"]
want = set(meta["registered-set"]) | set(meta["light-set"]) | set(meta["cvd-set"]) | set(meta["cvd-native"])
want.discard(meta["mono-theme"])
themes = {s: {r: d["themes"][s][r] for r in ROLES} for s in sorted(want)}
out = {
    "source": {"standard": meta["standard"], "palette_version": meta["version"]},
    "default": meta["default-theme"],
    "mono": meta["mono-theme"],
    "variants": sorted(s for s in want if s.endswith("-high-contrast") or (s in meta["cvd-set"])),
    "themes": themes,
    "polarity": {s: p for s, p in d["resolution"]["polarity"].items() if s in want},
    "cvd": d["resolution"]["cvd"],
}
json.dump(out, sys.stdout, indent=1, sort_keys=True)
sys.stdout.write("\n")
