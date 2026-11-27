# SpringboardCraft Help and Operator Manual

## 1. Get Started

1. **Launch:** Run `.\start.ps1` (or `mcp-central-docs\starts\springboardcraft-start.bat`). First run creates the SQLite WAL registry under `%LOCALAPPDATA%\SpringboardCraft\`.
2. **Seed Demo Triggers:** Click **Seed Demo**. This arms 3 representative triggers (`morning-digest-beat`, `storytold-upstream-refresh`, and one with an exhausted budget to show the guard).
3. **Run a Dry-Run Tick:** Click **Dry-Run Tick**. This previews which triggers would fire, which are not due, and which are blocked by `budget_exhausted`, with zero side effects.
4. **Test the Master Kill Switch:** Click **System Armed (Click for Master Kill Switch)**. This sets `master_paused = true` and halts every trigger until a human clears it in CLI (`resume-all`) or GUI.
5. **Take an Atomic Backup:** Use `File -> Export Atomic WAL Snapshot...` (or `springboardcraft-mcp backup <path>`) for a LifeboatCraft-safe snapshot.

## 2. Functions

| Function | Where | Notes |
|---|---|---|
| Zero-watt idle trigger registry | `springboardcraft-core::store` | Tables: `springboards`, `springboard_runs`, `scheduler_state`; no resident polling loop |
| Deterministic single-shot tick | `tick` evaluator | Emits UUIDv7 `trace_id` per fired run; `--dry-run` previews with no writes |
| Hard budget ceilings | per-trigger `budget_cap_micro_usd` | Over-budget triggers refuse to fire with `budget_exhausted` |
| Asymmetric master kill switch | `master_paused` flag | Any agent can `pause_all`; only a human can `resume_all` (MCP unpause blocked) |
| Live status and history | `status`, `history` | Scheduler state plus recent execution rows |
| Trade-dress workstation | `springboardcraft-app` | 9 skins, 7 backdrops, Sun/Moon toggle, skin cycler, hideable sidebars, AI Chat dock |

## 3. Usage

### GUI

- `.\start.ps1` for incremental build and run.
- `.\start.ps1 -Smoke` for headless CI check (exits 0).
- Board shows armed triggers, due state, budget bars, and the kill-switch banner.
- Right sidebar: **AI Chat (Ctrl+J)** and **Metadata** tabs.

### CLI (`--json` global flag for machine output)

| Command | Example | What it does |
|---|---|---|
| `mcp` | `springboardcraft-mcp mcp` | Starts MCP 2026-07-28 JSON-RPC stdio server; stdout pure JSON-RPC, logs on stderr |
| `demo` | `springboardcraft-mcp demo --json` | Seeds 3 demo springboards including an over-budget guard example |
| `arm` | `springboardcraft-mcp arm --name beat --trigger-kind interval --json` | Arms or updates a trigger; kinds: `interval`, `cron`, `git_change`, `file_watch`, `sqlite_state`, `signed_envelope` |
| `list` | `springboardcraft-mcp list --json` | Lists all springboards |
| `pause` | `springboardcraft-mcp pause --name-or-id beat --json` | Pauses one springboard |
| `resume` | `springboardcraft-mcp resume --name-or-id beat --json` | Resumes one springboard |
| `pause-all` | `springboardcraft-mcp pause-all --json` | Engages global master kill switch (any caller) |
| `resume-all` | `springboardcraft-mcp resume-all --json` | Human-only clear of the master kill switch |
| `tick` | `springboardcraft-mcp tick --dry-run --json` | Evaluates due triggers; omit `--dry-run` to execute |
| `history` | `springboardcraft-mcp history --limit 50 --json` | Lists recent execution history |
| `status` | `springboardcraft-mcp status --json` | Shows scheduler and kill-switch state |
| `backup` | `springboardcraft-mcp backup C:\Backups\spring-snap.db --json` | Atomic `VACUUM INTO` snapshot |
| `skills` | `springboardcraft-mcp skills list --json` | Inspects bundled Agent Skills (`skill://springboardcraft-workflow/SKILL.md`) |

### MCP 2026-07-28 stdio

- Launch: `springboardcraft-mcp mcp` (9 tools plus skill resource).
- Probe: `initialize` then `tools/list` then `tools/call`. Use `tools/list` as source of truth.
- `springboard_resume_all` over MCP is blocked by design; the human CLI/GUI path must clear `master_paused`.

## 4. Trade Dress (standard across Sovereign Craft Suite)

9 studio skins (DJCraft presets): Battle Console, Club Dark, Midnight Booth, Carbon Deck, Shocking Pink Club, Synthwave Outrun, Star Trek LCARS, Baroque Velvet and Gold, Daylight Studio (high-contrast light).

7 procedural backdrops: Solid, Brushed Metal, Carbon Weave, Sparkle Club, Starfield Warp, Baroque Gold Damask, Robot Circuit and Gears. Each skin has a recommended backdrop; you can override in Settings.

Card borders: `decorated_card` frames with Clean, Ornate Double Border, LCARS Bracket, and Neon Glow styles. Paused or over-budget triggers use warning borders.

Controls:

- Top tab bar: `Skin: <name>` button cycles all 9. `Light` / `Dark` button toggles Daylight Studio vs your last dark skin.
- Settings tab lists all 9 skins and all 7 backdrops as clickable swatches.
- `Ctrl + Mouse Wheel` zooms every window.
- Hideable left navigation sidebar, hideable right AI Chat and Metadata sidebar, hideable tab bar (`Ctrl+B`).

## 5. Tips and Tricks

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Command Palette |
| `Ctrl+J` | Toggle right AI Chat / Metadata dock |
| `Ctrl+B` | Toggle horizontal tab bar |
| `Ctrl + Wheel` | Zoom in / out |
| `F1` | Help Center |

- Always test with `tick --dry-run --json` before wiring into Windows Task Scheduler. The dry run prints `would_fire` vs `budget_exhausted` per trigger.
- Wire production ticks from Task Scheduler, git hooks, or on-demand runs. There is no background daemon by design.
- In the AI Chat dock, click **View Prompt** to inspect the skill plus live status preprompt sent to local Ollama.
- Budget caps are in micro-USD. Start small (for example `25000` = 2.5 cents) and raise after dry runs.

## 6. Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| Nothing fires on `tick` | Triggers not due, paused, or `master_paused = true` | Run `status --json`; check due times; clear kill switch as human if needed |
| `budget_exhausted` on every run | Cap too low or spend not reset | Raise `--budget-cap-micro-usd` via `arm`, or inspect `history` spend |
| `resume-all` fails over MCP | By design human-only | Clear from GUI kill-switch banner or human CLI |
| Empty list after seed | Wrong `--db` path | Confirm GUI status bar path matches CLI `--db` |
| `open db failed` | Locked or missing path | Close other writers; use a writable `--db` path |
| AI Chat endpoint unreachable | Ollama stopped | Start Ollama and select a model in LLM Settings |

## 7. Safety and Backup

- Never raw-copy `springboardcraft.db` while active. Use `backup <dest>` (`VACUUM INTO`) or VSS-quiesced LifeboatCraft snapshots.
- The kill switch is asymmetric on purpose. Agents can brake, only humans can release.
- No resident loops. If you need periodic firing, register the single-shot `tick` in Task Scheduler instead of leaving a process running.
- No fake LLM fallbacks. The chat dock surfaces transport errors instead of inventing answers.

## 8. Planned Extensions

- v0.2: Native FS, git, and SQLite state-transition watchers plus Windows Task Scheduler XML generator.
- v0.2: Live `SanctuaryCraft` signed envelope trigger receiver and `AuditCraft` loop-alert circuit breaker.

## 9. Other Crafts

| Craft App | Relationship |
|---|---|
| `AuditCraft` | Receives a root UUIDv7 `trace_id` for every fired run |
| `SanctuaryCraft` | Supplies read-only context slices and signed incoming envelope triggers |
| `SleepCraft` | Owns the `0 2 * * *` wake-up trigger pattern for nightly consolidation |
| `DevCraft` | Displays upcoming armed triggers and master kill-switch state |
| `LifeboatCraft` | Backs up the SQLite WAL registry via `VACUUM INTO` / VSS snapshots |

## 10. FAQ

**Q: Why is there no background service?**
A: Zero-watt idle is the design. Invoke `tick` from Task Scheduler when needed; nothing polls in between.

**Q: Can an agent clear the kill switch?**
A: No. `pause_all` is open to any caller, `resume_all` is human-only.

**Q: How do I preview without side effects?**
A: `tick --dry-run --json` prints `would_fire` decisions and never writes runs.

**Q: Does the GUI open network ports?**
A: No. The desktop board calls core in-process with zero ports.
