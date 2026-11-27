# AGENTS.md - SpringboardCraft

This repository is part of the Sovereign Craft Suite (`D:\Dev\repos\mcp-central-docs`).

## Mandatory Invariants
1. **Rust Edition 2024, Zero Unsafe, Zero Panic:** `#![forbid(unsafe_code)]`, `clippy::unwrap_used = deny`, `expect_used = deny`, `panic = deny`, `todo = deny`, `unimplemented = deny`.
2. **3-Crate ArtCraft Seam:**
   - `crates/springboardcraft-core` (L1): SQLite `WAL` trigger registry, interval/cron evaluator, budget-ceiling enforcement, global master kill switch (`master_paused`), `UUIDv7` trace emission, `Command::dispatch`. Zero UI/CLI/MCP dependencies.
   - `crates/springboardcraft-mcp` (L2): `clap` CLI + MCP `2026-07-28` stdio server. `stdout` in `mcp` mode is 100% pure JSON-RPC; logs go strictly to `stderr`.
   - `crates/springboardcraft-app` (L3): Pure-Rust `eframe`/`egui` Springboard Trigger Board + embeddable `SpringboardCraftView`. Zero network ports.
3. **Human Sovereignty on Master Kill Switch:** Any agent may trigger an emergency `pause_all` (`master_paused = true`), but clearing the global master kill switch (`resume_all`) is strictly a human CLI/GUI action and MUST NEVER be exposed for autonomous MCP unpausing.
4. **Zero-Watt Idle:** Single-shot `tick` execution only; no resident polling loops burning GPU/CPU cycles.
5. **No Sibling Path Dependencies:** Pin Git SHAs for shared crates and commit `Cargo.lock`.
6. **egui & Hygiene:** High contrast in Light/Dark modes, `Ctrl + mouse wheel` zoom, `--smoke` exit 0, LF endings, single trunk (`main`), zero em dashes.
