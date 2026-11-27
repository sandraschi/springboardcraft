---
title: "PRD: SpringboardCraft"
category: project
status: building
audience: internal
last_updated: 2026-11-27
---

# PRD: SpringboardCraft

## 0. One Paragraph

SpringboardCraft is a pure-Rust, zero-watt-idle deterministic trigger and capability-bounded scheduler for local and cross-node agent activities. Backed by embedded SQLite `WAL` with zero resident polling daemons, it replaces fragile ad-hoc PowerShell scheduled tasks (`morning-digest`, `fritz-coworker` pulses, upstream refresh jobs) with a typed trigger registry enforcing explicit capability scopes, micro-dollar budget caps, `UUIDv7` `AuditCraft` trace emission, dry-run preflight checks, and a human-controlled global master kill switch.

## 1. Problem and Users

- **Operator problem today:** Scheduled fleet tasks on Goliath currently live in scattered PowerShell scripts and Windows Task Scheduler entries (where a single `pwsh` `Join-Path` bug silently broke `morning-digest` until manually diagnosed on 2026-11-27). Meanwhile, always-on background LLM daemons waste power and risk runaway spend when unattended.
- **Agent users:** Local agents (`devcraft`, `aicraft`, Fritz `fleet-agent-mcp`, `sanctuarycraft`) arming, listing, dry-run testing, or emergency-pausing triggers over MCP `2026-07-28` stdio.
- **Human users:** Primary operator Sandra Schipal managing armed triggers, inspecting run history and budget utilization, and flipping the global Master Kill Switch in the native `egui` desktop board (`springboardcraft`).

## 2. Premise Check (Six Questions)

1. **Why a standalone repo rather than inside `taskcraft` or `devcraft`?** `taskcraft` tracks human issues/Kanban; `devcraft` is a repo/git/port cockpit. Neither owns capability-attenuated, budget-capped agent wake-up scheduling with an asymmetric emergency kill switch.
2. **Status quo alternative:** Raw Windows Task Scheduler XML + ad-hoc PowerShell scripts or always-on Python polling loops. Fragile, unbudgeted, untraceable, and prone to silent failures.
3. **Why now (2026-11-27)?** Third and final pillar of the Sovereign Agent Control Plane Trio (with `AuditCraft` and `SanctuaryCraft`).
4. **Smallest concrete proof of value:** Proving via deterministic tests and UI that: (a) due triggers fire on `tick` with a `UUIDv7` `trace_id` and advance `next_run_ms`, (b) `--dry-run` evaluates without mutating state, (c) exhausted budgets refuse to fire (`BudgetExhausted`), and (d) global `master_paused` halts all triggers and cannot be cleared by an autonomous MCP call.
5. **What fails if we skip it?** Scheduled agent workflows remain brittle PowerShell scripts with no unified budget cap or master kill switch.
6. **Reversibility:** Single local SQLite file (`springboardcraft.db`); zero cloud dependencies.

## 3. Prior Art and Upstream

| Thing | Relationship | Version / License | Notes |
|---|---|---|---|
| `auditcraft` | Companion causal ledger | MIT OR Apache-2.0 | Receives root `trace_id` from every fired springboard |
| `sanctuarycraft` | Companion memory/envelope vault | MIT OR Apache-2.0 | Provides bounded context slices and signed incoming envelope triggers |
| `devcraft` | Embeds `SpringboardCraftView` (v0.2) | MIT | Displays upcoming triggers and kill-switch state |
| `storytold/craft-libs` | Adopt Tier A leaf crates (post-v0.1) | MIT OR Apache-2.0 | `craft-atomic`, `craft-mcp-server`, `craft-ipc`, `craft-testkit` |

## 4. Goals (Testable)

1. **Zero-panic, zero-unsafe core:** `cargo clippy --workspace --all-targets --all-features -- -D warnings` with `#![forbid(unsafe_code)]` and `deny(unwrap_used, expect_used, panic, todo, unimplemented)`.
2. **Deterministic single-shot `tick`:** Evaluates due triggers (`next_run_ms <= now_ms`), supports `dry_run = true` with zero side effects, emits `UUIDv7` `trace_id`s, and advances `next_run_ms`.
3. **Hard budget caps:** Triggers with `spent_micro_usd >= budget_cap_micro_usd` are refused (`budget_exhausted`) before any execution.
4. **Asymmetric global master kill switch:** Any actor (including MCP) may activate `master_paused = true` as an emergency brake; clearing `master_paused` requires explicit human CLI/GUI action (`is_human = true`) and is rejected over MCP.
5. **Zero-port desktop & MCP parity:** Zero network ports bound; CLI (`--json`), MCP `2026-07-28` stdio, and `egui 0.37` Trigger Board (`--smoke`, Light/Dark high contrast, `Ctrl+Wheel` zoom) share `springboardcraft_core::dispatch`.

## 5. Non-Goals

- Always-on background LLM polling daemons (explicitly forbidden by zero-watt-idle principle).
- General Windows NSSM service management (`devcraft` / `wincraft` own that).
- Live OS filesystem/Git/Windows Task Scheduler XML registration helpers (deferred to v0.2).

## 6. Surfaces

- [x] Core library (`crates/springboardcraft-core`) -- SQLite `WAL` trigger registry, budget engine, master kill switch, `tick` evaluator, `Command::dispatch`
- [x] Storage (`springboardcraft.db`, SQLite `WAL` in `%LOCALAPPDATA%\SpringboardCraft\` or `--db <PATH>`)
- [x] MCP server (`crates/springboardcraft-mcp`, MCP `2026-07-28` stdio, 7 tools; `resume_all` intentionally blocked over MCP)
- [x] CLI verbs (`springboardcraft-mcp arm|list|pause|resume|pause-all|resume-all|tick|history|status|demo|mcp`)
- [x] `egui` desktop app (`crates/springboardcraft-app`, `springboardcraft` binary + embeddable `SpringboardCraftView`, `--smoke`)
- [x] Fleet launchers (`start.ps1`, `scripts/craft.config.psd1`, `mcp-central-docs/starts/springboardcraft-start.bat`)
