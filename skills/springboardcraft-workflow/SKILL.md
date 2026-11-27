---
name: springboardcraft-workflow
description: Use when arming zero-watt agent triggers, running dry-run preflight ticks, enforcing micro-dollar budgets, activating the global master kill switch, or taking atomic WAL snapshots.
---

# SpringboardCraft Workflow Skill

SpringboardCraft is a pure-Rust, zero-watt-idle trigger registry and capability-bounded scheduler backed by SQLite WAL.

## Core Tools
- `springboard_arm`: Arm or update a trigger (`interval`, `cron`, `git_change`, `file_watch`, `sqlite_state`, `signed_envelope`) with explicit `capability_scope_json` and `budget_cap_micro_usd`.
- `springboard_list`: Inspect all armed/paused springboards, next fire times, and spend vs. budget ceilings.
- `springboard_pause`: Pause one trigger by `name_or_id` or engage the global emergency master kill switch (`all=true`). Note: clearing `master_paused` is human-only (CLI/GUI) and blocked over MCP.
- `springboard_tick`: Evaluate due triggers (default `dry_run=true`), enforce master kill switch and budgets, and emit `UUIDv7` `trace_id`s for `AuditCraft`.
- `springboard_history`: Review recent trigger dispatches and linked `AuditCraft` `trace_id`s.
- `springboard_status`: Check scheduler counts and global kill-switch state.
- `springboard_backup_snapshot`: Export an atomic SQLite `VACUUM INTO` snapshot safe for LifeboatCraft backup.
- `springboard_seed_demo`: Idempotently seed 3 demo triggers including an exhausted-budget example.
- `springboard_skill_read`: Read bundled skills from inside the binary.
