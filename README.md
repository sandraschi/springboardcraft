# SpringboardCraft

**Pure-Rust, zero-watt-idle deterministic trigger registry, budget-capped agent scheduler, and global master kill switch.**

Part of the **Sovereign Craft Suite / Agent Control Plane Trio** (alongside `AuditCraft` and `SanctuaryCraft`).

---

## Why SpringboardCraft?

Keeping resident AI daemons polling in the background burns watts and risks runaway spend, while scattered PowerShell scheduled scripts fail silently. SpringboardCraft arms explicit triggers (`interval`, `cron`, `git_change`, `file_watch`, `sqlite_state`, `signed_envelope`) in an embedded SQLite `WAL` registry and dispatches them via single-shot `tick` runs:

- **Zero-Watt Idle:** No background polling loop; invoke `springboardcraft-mcp tick` from Windows Task Scheduler, Git hooks, or on-demand.
- **Hard Capability & Budget Ceilings:** Every trigger binds an explicit `capability_scope_json` and `budget_cap_micro_usd`; over-budget triggers refuse to fire (`budget_exhausted`).
- **Asymmetric Global Master Kill Switch:** Any agent can pull the emergency brake (`pause_all`), but only a human (CLI/GUI) can clear `master_paused` -- autonomous MCP unpausing is blocked.
- **AuditCraft Trace Correlation:** Every fired run generates a `UUIDv7` `trace_id` and records cost/status in `springboard_runs`.

---

## Feature Matrix (Implementation Honesty Standard)

| Feature | Status | Notes |
|---|---|---|
| SQLite `WAL` trigger registry (`springboards`, `springboard_runs`, `scheduler_state`) | `Implemented` | `springboardcraft-core::store` |
| Deterministic single-shot `tick` evaluator + `--dry-run` preflight | `Implemented` | Emits `UUIDv7` `trace_id`s |
| Hard micro-dollar budget ceiling enforcement | `Implemented` | Refuses `budget_exhausted` triggers |
| Asymmetric global master kill switch (`master_paused`) | `Implemented` | Emergency pause open; unpause human-only |
| CLI (`--json`) + MCP `2026-07-28` stdio server (`springboardcraft-mcp`) | `Implemented` | 7 MCP tools; pure JSON-RPC on `stdout` |
| Native `egui 0.37` Trigger Board + Kill Switch + embeddable `SpringboardCraftView` | `Implemented` | High-contrast Light/Dark, `Ctrl+Wheel` zoom, `--smoke` |
| Live FS/Git/Windows Task Scheduler XML registration helpers | `Planned` | v0.2.0 |
| Live `SanctuaryCraft` signed envelope trigger receiver | `Planned` | v0.2.0 |

---

## Quick Start

```powershell
# Launch desktop Trigger Board (incremental build + run)
.\start.ps1

# Headless CI smoke (app + CLI on throwaway DB)
.\start.ps1 -Smoke

# Seed demo springboards and run a dry-run tick
cargo run -p springboardcraft-mcp -- demo --json
cargo run -p springboardcraft-mcp -- tick --dry-run --json

# Run as an MCP 2026-07-28 stdio server
cargo run -p springboardcraft-mcp -- mcp
```

---

## Documentation & Licensing

- **Product Requirements:** [docs/PRD.md](docs/PRD.md)
- **Agent Guidelines:** [AGENTS.md](AGENTS.md)
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **License:** Dual-licensed under **MIT OR Apache-2.0** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). See [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md).
