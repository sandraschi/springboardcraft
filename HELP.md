# SpringboardCraft Help & Operator Manual

## 1. Get Started
1. **Launch:** Run `.\start.ps1` (or `mcp-central-docs\starts\springboardcraft-start.bat`).
2. **Seed Demo Triggers:** Click **Seed Demo** to arm 3 representative Goliath triggers (`morning-digest-beat`, `storytold-upstream-refresh`, and `shenzhen-handoff-listener` with an exhausted budget).
3. **Run a Dry-Run Tick:** Click **Dry-Run Tick** to preview which triggers would fire, which are not due, and which are blocked by `budget_exhausted` -- with zero side effects.
4. **Test the Master Kill Switch:** Click **System Armed (Click for Master Kill Switch)** to engage `master_paused = true`. Every trigger is halted until a human clears it in CLI or GUI.
5. **Take an Atomic Backup:** Use `File -> Export Atomic WAL Snapshot...` (or `springboardcraft-mcp backup <path>`) for a LifeboatCraft-safe snapshot.

## 2. Functions
- **Zero-Watt Idle Trigger Registry:** Single-shot `tick` design eliminates always-on polling daemons.
- **Hard Capability & Budget Ceilings:** Every trigger validates its JSON capability scope and refuses execution when `spent_micro_usd >= budget_cap_micro_usd`.
- **Asymmetric Master Kill Switch:** Any agent can pull the emergency brake (`pause_all`), while clearing it is strictly human-only.
- **Full Craft Workstation UI:** 9 trade-dress skins (including high-contrast Daylight Studio), hideable left navigation sidebar, hideable right AI Chat (`Ctrl+J`) & Metadata sidebar, and full LLM Settings.

## 3. Usage (GUI, CLI & MCP)
- **GUI:** `.\start.ps1` or `.\start.ps1 -Smoke`.
- **CLI (`--json`):** `springboardcraft-mcp demo|arm|list|pause|resume|pause-all|resume-all|tick|history|status|backup|skills`.
- **MCP `2026-07-28` Stdio:** `springboardcraft-mcp mcp` (9 tools + `skill://springboardcraft-workflow/SKILL.md` resource).

## 4. Tips & Tricks
- Press **`Ctrl+K`** for Command Palette, **`Ctrl+J`** for the right AI Chat / Metadata dock, **`Ctrl+B`** to toggle the horizontal tab bar, and **`Ctrl + Mouse Wheel`** to zoom.
- Always test new schedules with `springboardcraft-mcp tick --dry-run --json` before wiring them into Windows Task Scheduler.

## 5. Common Pitfalls & Safety
- **Never raw-copy `springboardcraft.db` while active:** Use `springboardcraft-mcp backup <dest>` (`VACUUM INTO`) or VSS-quiesced LifeboatCraft snapshots.
- **Autonomous unpause is blocked by design:** If an agent engages `master_paused`, you must clear it explicitly via GUI or `springboardcraft-mcp resume-all`.

## 6. Planned Extensions
- v0.2: Native FS/Git/SQLite state-transition watchers and Windows Task Scheduler XML generator.
- v0.2: Live `SanctuaryCraft` signed envelope trigger receiver and `AuditCraft` loop-alert circuit breaker.

## 7. Other Crafts
| Craft App | Relationship |
|---|---|
| `AuditCraft` | Receives a root `UUIDv7` `trace_id` for every fired springboard run. |
| `SanctuaryCraft` | Supplies read-only context slices and signed incoming envelope triggers. |
| `DevCraft` | Displays upcoming armed triggers and master kill-switch state. |
| `LifeboatCraft` | Backs up SpringboardCraft's SQLite WAL registry via `VACUUM INTO` / VSS snapshots. |
