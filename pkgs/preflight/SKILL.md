---
name: preflight
description: Run, inspect or script preflight, the Steelbore OS Bravais rebuild orchestrator (sync, update, build, switch, disk accounting). Use for rebuilds, disk reports, Flatpak and AppImage update status, and schema or describe introspection.
license: GPL-3.0-or-later
---

<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# preflight

The supported entry point for rebuilding Steelbore OS Bravais. `rebuild` is the same binary. Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>.

## For agents

- Output is JSON when stdout is not a terminal, when `AI_AGENT`, `AGENT` or `CI` is set, or with `--json`. Data goes to stdout; diagnostics and errors go to stderr as one JSON object per line.
- Errors are `{"error":{"code","exit_code","message","hint","timestamp","command","docs_url"}}`. Run the `hint` as written.
- Exit codes: 0 success, 1 failure, 2 usage, 3 not found, 4 permission, 5 conflict. `preflight schema --json` lists them with their error codes.
- Always dry-run first: `preflight --dry --json`. `disk reclaim` only deletes with `--yes`.

## Commands

| Command | Effect |
|---------|--------|
| `preflight --dry --json` | Dry build, no changes |
| `preflight --no-update --json` | Rebuild without bumping flake inputs |
| `preflight disk report --json --fields path,available_bytes` | Free space |
| `preflight disk reclaim --yes` | Reclaim safe caches |
| `preflight flatpak status --json` | State of the detached Flatpak update |
| `preflight appimage status --json` | AppImages with updates |
| `preflight schema` / `preflight describe` | Command surface and capability manifest |

See `AGENTS.md` ("rebuild") and `docs/rebuild.md` for the full sequence and every flag.
