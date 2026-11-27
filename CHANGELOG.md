# Changelog

All notable changes to SpringboardCraft are documented in this file.

## [Unreleased]

### Changed
- Deepened `HELP.md` into a 10-section operator manual with full CLI reference, MCP probe guide, trade-dress guide, troubleshooting matrix, and FAQ.

## [0.1.0-alpha.1] - 2026-11-27

### Added
- Initial 3-crate Pure-Rust ArtCraft workspace (`springboardcraft-core`, `springboardcraft-mcp`, `springboardcraft-app`).
- SQLite `WAL` trigger registry (`springboards`, `springboard_runs`, `scheduler_state`) supporting `interval`, `cron`, `git_change`, `file_watch`, `sqlite_state`, and `signed_envelope` triggers.
- Deterministic `tick(now_ms, dry_run)` evaluator with strict capability-scope validation, hard micro-dollar budget caps (`BudgetExhausted`), and `UUIDv7` `trace_id` emission for `AuditCraft` correlation.
- Atomic global master kill switch (`master_paused`): agents can emergency-pause, while unpausing globally is strictly human-only (CLI/GUI) and blocked over MCP.
- Native `egui 0.37` Springboard Trigger Board + Master Kill Switch + Run History (`SpringboardCraftView`) with high-contrast Light/Dark themes, `Ctrl+Wheel` zoom, and `--smoke`.
- Vendored `start.ps1`, `scripts/craft-common.ps1`, `scripts/craft.config.psd1`, and `mcp-central-docs/starts/springboardcraft-start.bat`.
