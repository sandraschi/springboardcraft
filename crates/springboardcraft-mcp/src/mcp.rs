use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use springboardcraft_core::bus::{
    CMD_ARM, CMD_BACKUP_SNAPSHOT, CMD_HISTORY, CMD_LIST, CMD_PAUSE, CMD_SEED_DEMO, CMD_SKILL_READ,
    CMD_STATUS, CMD_TICK, Command, dispatch,
};
use springboardcraft_core::model::ArmSpringboardInput;
use springboardcraft_core::skills;
use springboardcraft_core::store::SpringboardStore;

pub const MCP_PROTOCOL_VERSION: &str = "2026-07-28";

pub fn tools_list() -> Value {
    json!([
        {
            "name": CMD_ARM,
            "description": "Arm or update a deterministic agent trigger with explicit trigger_kind, interval_ms, capability_scope_json, and budget_cap_micro_usd.",
            "inputSchema": {
                "type": "object",
                "required": ["name", "trigger_kind", "target_agent", "budget_cap_micro_usd"],
                "properties": {
                    "name": { "type": "string" },
                    "trigger_kind": { "type": "string", "enum": ["interval", "cron", "git_change", "file_watch", "sqlite_state", "signed_envelope"] },
                    "interval_ms": { "type": "integer", "minimum": 1000 },
                    "schedule_spec": { "type": "string" },
                    "target_agent": { "type": "string" },
                    "capability_scope_json": { "type": "string" },
                    "budget_cap_micro_usd": { "type": "integer", "minimum": 0 },
                    "ttl_ms": { "type": "integer", "minimum": 1 },
                    "next_run_ms": { "type": "integer" }
                }
            }
        },
        {
            "name": CMD_LIST,
            "description": "List all armed and paused springboards with next_run_ms and budget utilization.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": CMD_PAUSE,
            "description": "Pause a single springboard by name_or_id, or activate the emergency global master kill switch (all=true).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name_or_id": { "type": "string" },
                    "all": { "type": "boolean", "default": false },
                    "actor": { "type": "string", "default": "mcp-agent" }
                }
            }
        },
        {
            "name": CMD_TICK,
            "description": "Evaluate due springboards (supports dry_run=true), enforce master kill switch and budgets, and emit AuditCraft trace_ids.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dry_run": { "type": "boolean", "default": true },
                    "now_ms": { "type": "integer" }
                }
            }
        },
        {
            "name": CMD_HISTORY,
            "description": "List recent springboard execution runs and linked AuditCraft trace_ids.",
            "inputSchema": {
                "type": "object",
                "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 500 } }
            }
        },
        {
            "name": CMD_STATUS,
            "description": "Return scheduler summary including global master_paused kill-switch state.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": CMD_SEED_DEMO,
            "description": "Idempotently seed 3 demo springboards (morning-digest-beat, storytold-upstream-refresh, shenzhen-handoff-listener).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": CMD_BACKUP_SNAPSHOT,
            "description": "Export an atomic SQLite VACUUM INTO snapshot safe for LifeboatCraft backup.",
            "inputSchema": {
                "type": "object",
                "required": ["dest_path"],
                "properties": { "dest_path": { "type": "string" } }
            }
        },
        {
            "name": CMD_SKILL_READ,
            "description": "List bundled SpringboardCraft skills or read a skill body.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } }
            }
        }
    ])
}

pub fn call_tool(store: &mut SpringboardStore, name: &str, args: Value) -> Value {
    match name {
        CMD_ARM | "springboard.arm" => match serde_json::from_value::<ArmSpringboardInput>(args) {
            Ok(inp) => dispatch(store, Command::Arm(inp)),
            Err(e) => json!({ "error": format!("invalid springboard_arm args: {e}") }),
        },
        CMD_LIST | "springboard.list" => dispatch(store, Command::List),
        CMD_PAUSE | "springboard.pause" => {
            if args.get("all").and_then(Value::as_bool).unwrap_or(false) {
                let actor = args
                    .get("actor")
                    .and_then(Value::as_str)
                    .unwrap_or("mcp-agent")
                    .to_string();
                dispatch(
                    store,
                    Command::SetMasterPaused {
                        paused: true,
                        actor,
                        is_human: false,
                    },
                )
            } else if let Some(id) = args.get("name_or_id").and_then(Value::as_str) {
                dispatch(
                    store,
                    Command::PauseOne {
                        name_or_id: id.to_string(),
                    },
                )
            } else {
                json!({ "error": "provide name_or_id or all=true" })
            }
        }
        "springboard_resume_all" | "springboard.resume_all" => json!({
            "error": "access denied: clearing the global master kill switch is human-only (CLI/GUI) and blocked over MCP"
        }),
        CMD_TICK | "springboard.tick" => {
            let dry_run = args.get("dry_run").and_then(Value::as_bool).unwrap_or(true);
            let now_ms = args.get("now_ms").and_then(Value::as_i64);
            dispatch(store, Command::Tick { now_ms, dry_run })
        }
        CMD_HISTORY | "springboard.history" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok());
            dispatch(store, Command::History { limit })
        }
        CMD_STATUS | "springboard.status" => dispatch(store, Command::Status),
        CMD_SEED_DEMO | "springboard.seed_demo" => dispatch(store, Command::SeedDemo),
        CMD_BACKUP_SNAPSHOT | "springboard.backup_snapshot" => {
            match args.get("dest_path").and_then(Value::as_str) {
                Some(p) => dispatch(
                    store,
                    Command::BackupSnapshot {
                        dest_path: p.to_string(),
                    },
                ),
                None => json!({ "error": "missing required argument: dest_path" }),
            }
        }
        CMD_SKILL_READ | "springboard.skill_read" => {
            let name = args
                .get("name")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            dispatch(store, Command::SkillRead { name })
        }
        other => json!({ "error": format!("unknown tool: {other}") }),
    }
}

pub fn handle_jsonrpc_request(store: &mut SpringboardStore, req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }

    let id_val = id.unwrap_or(Value::Null);
    let resp = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": {
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": {},
                    "resources": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "springboardcraft-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id_val, "result": {} }),
        "resources/list" => {
            let list: Vec<Value> = skills::list_skills()
                .into_iter()
                .map(|s| {
                    json!({
                        "uri": s.uri,
                        "name": s.name,
                        "description": s.description,
                        "mimeType": s.mime_type
                    })
                })
                .collect();
            json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": { "resources": list }
            })
        }
        "resources/read" => {
            let uri = req
                .pointer("/params/uri")
                .and_then(Value::as_str)
                .unwrap_or("");
            match skills::read_skill_by_uri(uri) {
                Some(body) => json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": body }]
                    }
                }),
                None => json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "error": { "code": -32002, "message": format!("resource not found: {uri}") }
                }),
            }
        }
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": { "tools": tools_list() }
        }),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let payload = call_tool(store, tool_name, args);
            let is_err = payload.get("error").is_some();
            let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
            json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "content": [{ "type": "text", "text": text }],
                    "isError": is_err
                }
            })
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": { "code": -32601, "message": format!("method not found: {method}") }
        }),
    };
    Some(resp)
}

pub fn run_mcp_stdio(store: &mut SpringboardStore) -> io::Result<()> {
    eprintln!(
        "[springboardcraft-mcp] MCP {} stdio server ready",
        MCP_PROTOCOL_VERSION
    );
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("parse error: {e}") }
                });
                writeln!(out, "{err}")?;
                out.flush()?;
                continue;
            }
        };
        if let Some(resp) = handle_jsonrpc_request(store, &parsed) {
            writeln!(out, "{resp}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_store() -> SpringboardStore {
        SpringboardStore::open_in_memory()
            .ok()
            .unwrap_or_else(|| std::process::abort())
    }

    #[test]
    fn mcp_handshake_and_tool_count() {
        let mut s = mem_store();
        let init = handle_jsonrpc_request(
            &mut s,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        );
        assert!(init.as_ref().is_some_and(|r| {
            r.pointer("/result/protocolVersion").and_then(Value::as_str)
                == Some(MCP_PROTOCOL_VERSION)
        }));
        let list = handle_jsonrpc_request(
            &mut s,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        );
        let n = list
            .as_ref()
            .and_then(|r| r.pointer("/result/tools"))
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        assert_eq!(n, 9);
    }

    #[test]
    fn mcp_allows_emergency_pause_all_but_blocks_resume_all() {
        let mut s = mem_store();
        let p = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "springboard_pause", "arguments": { "all": true } }
            }),
        );
        assert!(p.as_ref().is_some_and(|r| {
            r.pointer("/result/isError").and_then(Value::as_bool) == Some(false)
        }));
        assert!(s.is_master_paused().unwrap_or(false));

        let resume = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": { "name": "springboard_resume_all", "arguments": {} }
            }),
        );
        assert!(resume.as_ref().is_some_and(|r| {
            r.pointer("/result/isError").and_then(Value::as_bool) == Some(true)
        }));
    }

    #[test]
    fn mcp_seed_and_dry_run_tick_work() {
        let mut s = mem_store();
        let _ = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": { "name": "springboard_seed_demo", "arguments": {} }
            }),
        );
        let tick = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "tools/call",
                "params": { "name": "springboard.tick", "arguments": { "dry_run": true } }
            }),
        );
        let txt = tick
            .as_ref()
            .and_then(|r| r.pointer("/result/content/0/text"))
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(txt.contains("would_fire"));
        assert!(txt.contains("budget_exhausted"));
    }

    #[test]
    fn mcp_ping_and_notification_behave_per_spec() {
        let mut s = mem_store();
        let ping = handle_jsonrpc_request(&mut s, &json!({"jsonrpc":"2.0","id":9,"method":"ping"}));
        assert!(ping.is_some());
        let notif = handle_jsonrpc_request(
            &mut s,
            &json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        );
        assert!(notif.is_none());
    }

    #[test]
    fn mcp_unknown_tool_returns_is_error_true() {
        let mut s = mem_store();
        let resp = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 10,
                "method": "tools/call",
                "params": { "name": "springboard_nuke", "arguments": {} }
            }),
        );
        assert!(resp.as_ref().is_some_and(|r| {
            r.pointer("/result/isError").and_then(Value::as_bool) == Some(true)
        }));
    }

    #[test]
    fn mcp_status_reports_counts() {
        let mut s = mem_store();
        let _ = s.seed_demo();
        let st = handle_jsonrpc_request(
            &mut s,
            &json!({
                "jsonrpc": "2.0",
                "id": 11,
                "method": "tools/call",
                "params": { "name": "springboard_status", "arguments": {} }
            }),
        );
        let txt = st
            .as_ref()
            .and_then(|r| r.pointer("/result/content/0/text"))
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(txt.contains("\"total_springboards\":3"));
    }
}
