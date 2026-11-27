use std::path::Path;
use std::str::FromStr;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::model::{
    ArmSpringboardInput, SchedulerStatus, SpringboardRecord, SpringboardRunRecord, TickDecision,
    TickReport, TriggerKind, validate_ident,
};
use crate::{SpringboardError, SpringboardResult};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS springboards (
    springboard_id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    trigger_kind TEXT NOT NULL,
    interval_ms INTEGER NOT NULL,
    schedule_spec TEXT NOT NULL,
    target_agent TEXT NOT NULL,
    capability_scope_json TEXT NOT NULL,
    budget_cap_micro_usd INTEGER NOT NULL,
    spent_micro_usd INTEGER NOT NULL DEFAULT 0,
    ttl_ms INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    next_run_ms INTEGER NOT NULL,
    last_run_ms INTEGER,
    last_status TEXT NOT NULL DEFAULT 'armed'
);

CREATE TABLE IF NOT EXISTS springboard_runs (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL UNIQUE,
    springboard_id TEXT NOT NULL,
    springboard_name TEXT NOT NULL,
    trace_id TEXT NOT NULL,
    fired_at_ms INTEGER NOT NULL,
    exit_status TEXT NOT NULL,
    cost_micro_usd INTEGER NOT NULL DEFAULT 0,
    detail TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scheduler_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    updated_by TEXT NOT NULL
);
"#;

pub struct SpringboardStore {
    conn: Connection,
}

impl SpringboardStore {
    pub fn open(path: &Path) -> SpringboardResult<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> SpringboardResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> SpringboardResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self { conn })
    }

    pub fn is_master_paused(&self) -> SpringboardResult<bool> {
        let val: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM scheduler_state WHERE key = 'master_paused'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val.as_deref() == Some("true"))
    }

    /// Any actor may activate the emergency master kill switch (`paused = true`),
    /// but clearing it (`paused = false`) requires explicit human authorization.
    pub fn set_master_paused(
        &mut self,
        paused: bool,
        actor: &str,
        is_human: bool,
    ) -> SpringboardResult<bool> {
        if !paused && !is_human {
            return Err(SpringboardError::AccessDenied(
                "clearing the global master kill switch requires human CLI/GUI approval"
                    .to_string(),
            ));
        }
        validate_ident("actor", actor)?;
        let now = Utc::now().timestamp_millis();
        self.conn.execute(
            "INSERT INTO scheduler_state (key, value, updated_at_ms, updated_by)
             VALUES ('master_paused', ?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at_ms = excluded.updated_at_ms, updated_by = excluded.updated_by",
            params![if paused { "true" } else { "false" }, now, actor],
        )?;
        Ok(paused)
    }

    pub fn arm(&mut self, input: ArmSpringboardInput) -> SpringboardResult<SpringboardRecord> {
        input.validate()?;
        let now = Utc::now().timestamp_millis();
        let next_run_ms = input
            .next_run_ms
            .unwrap_or_else(|| now.saturating_add(input.interval_ms));
        let id = Uuid::now_v7().to_string();

        self.conn.execute(
            "INSERT INTO springboards (
                springboard_id, name, trigger_kind, interval_ms, schedule_spec,
                target_agent, capability_scope_json, budget_cap_micro_usd, spent_micro_usd,
                ttl_ms, enabled, next_run_ms, last_run_ms, last_status
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, 1, ?10, NULL, 'armed')
             ON CONFLICT(name) DO UPDATE SET
                trigger_kind = excluded.trigger_kind,
                interval_ms = excluded.interval_ms,
                schedule_spec = excluded.schedule_spec,
                target_agent = excluded.target_agent,
                capability_scope_json = excluded.capability_scope_json,
                budget_cap_micro_usd = excluded.budget_cap_micro_usd,
                ttl_ms = excluded.ttl_ms,
                next_run_ms = excluded.next_run_ms",
            params![
                &id,
                &input.name,
                input.trigger_kind.as_str(),
                input.interval_ms,
                &input.schedule_spec,
                &input.target_agent,
                &input.capability_scope_json,
                i64::try_from(input.budget_cap_micro_usd).unwrap_or(i64::MAX),
                input.ttl_ms,
                next_run_ms
            ],
        )?;

        self.get_by_name(&input.name)
    }

    pub fn get_by_name(&self, name: &str) -> SpringboardResult<SpringboardRecord> {
        self.conn
            .query_row(
                "SELECT springboard_id, name, trigger_kind, interval_ms, schedule_spec,
                        target_agent, capability_scope_json, budget_cap_micro_usd, spent_micro_usd,
                        ttl_ms, enabled, next_run_ms, last_run_ms, last_status
                 FROM springboards WHERE name = ?1",
                params![name],
                row_to_springboard,
            )
            .optional()?
            .ok_or_else(|| SpringboardError::NotFound(format!("springboard '{name}'")))
    }

    pub fn set_enabled(
        &mut self,
        name_or_id: &str,
        enabled: bool,
    ) -> SpringboardResult<SpringboardRecord> {
        validate_ident("name_or_id", name_or_id)?;
        let changed = self.conn.execute(
            "UPDATE springboards SET enabled = ?1, last_status = ?2
             WHERE name = ?3 OR springboard_id = ?3",
            params![
                i64::from(enabled),
                if enabled { "armed" } else { "paused" },
                name_or_id
            ],
        )?;
        if changed == 0 {
            return Err(SpringboardError::NotFound(format!(
                "springboard '{name_or_id}'"
            )));
        }
        self.conn
            .query_row(
                "SELECT springboard_id, name, trigger_kind, interval_ms, schedule_spec,
                    target_agent, capability_scope_json, budget_cap_micro_usd, spent_micro_usd,
                    ttl_ms, enabled, next_run_ms, last_run_ms, last_status
             FROM springboards WHERE name = ?1 OR springboard_id = ?1",
                params![name_or_id],
                row_to_springboard,
            )
            .map_err(SpringboardError::from)
    }

    pub fn record_spend(&mut self, name_or_id: &str, add_micro_usd: u64) -> SpringboardResult<()> {
        validate_ident("name_or_id", name_or_id)?;
        let changed = self.conn.execute(
            "UPDATE springboards SET spent_micro_usd = spent_micro_usd + ?1
             WHERE name = ?2 OR springboard_id = ?2",
            params![i64::try_from(add_micro_usd).unwrap_or(i64::MAX), name_or_id],
        )?;
        if changed == 0 {
            return Err(SpringboardError::NotFound(format!(
                "springboard '{name_or_id}'"
            )));
        }
        Ok(())
    }

    pub fn list(&self) -> SpringboardResult<Vec<SpringboardRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT springboard_id, name, trigger_kind, interval_ms, schedule_spec,
                    target_agent, capability_scope_json, budget_cap_micro_usd, spent_micro_usd,
                    ttl_ms, enabled, next_run_ms, last_run_ms, last_status
             FROM springboards ORDER BY next_run_ms ASC",
        )?;
        let rows = stmt.query_map([], row_to_springboard)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn history(&self, limit: usize) -> SpringboardResult<Vec<SpringboardRunRecord>> {
        let clamped = limit.clamp(1, 500);
        let mut stmt = self.conn.prepare(&format!(
            "SELECT run_id, springboard_id, springboard_name, trace_id, fired_at_ms,
                    exit_status, cost_micro_usd, detail
             FROM springboard_runs ORDER BY seq DESC LIMIT {clamped}"
        ))?;
        let rows = stmt.query_map([], |r| {
            Ok(SpringboardRunRecord {
                run_id: r.get(0)?,
                springboard_id: r.get(1)?,
                springboard_name: r.get(2)?,
                trace_id: r.get(3)?,
                fired_at_ms: r.get(4)?,
                exit_status: r.get(5)?,
                cost_micro_usd: u64::try_from(r.get::<_, i64>(6)?).unwrap_or(0),
                detail: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn status(&self) -> SpringboardResult<SchedulerStatus> {
        let master_paused = self.is_master_paused()?;
        let all = self.list()?;
        let enabled = all.iter().filter(|s| s.enabled).count();
        let total_runs: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM springboard_runs", [], |r| r.get(0))?;
        Ok(SchedulerStatus {
            master_paused,
            total_springboards: all.len(),
            enabled_springboards: enabled,
            total_runs: usize::try_from(total_runs).unwrap_or(0),
        })
    }

    /// Evaluate due springboards at `now_ms`. Zero side effects when `dry_run == true`.
    pub fn tick(&mut self, now_ms: i64, dry_run: bool) -> SpringboardResult<TickReport> {
        let master_paused = self.is_master_paused()?;
        let all = self.list()?;
        let mut decisions = Vec::new();
        let mut fired_count = 0usize;
        let mut skipped_count = 0usize;

        for sb in all {
            if master_paused {
                skipped_count += 1;
                decisions.push(TickDecision {
                    springboard_id: sb.springboard_id,
                    name: sb.name,
                    action: "skipped".to_string(),
                    trace_id: None,
                    reason: "master_paused".to_string(),
                });
                continue;
            }
            if !sb.enabled {
                skipped_count += 1;
                decisions.push(TickDecision {
                    springboard_id: sb.springboard_id,
                    name: sb.name,
                    action: "skipped".to_string(),
                    trace_id: None,
                    reason: "disabled".to_string(),
                });
                continue;
            }
            if sb.next_run_ms > now_ms {
                skipped_count += 1;
                decisions.push(TickDecision {
                    springboard_id: sb.springboard_id,
                    name: sb.name,
                    action: "skipped".to_string(),
                    trace_id: None,
                    reason: "not_due".to_string(),
                });
                continue;
            }
            if sb.spent_micro_usd >= sb.budget_cap_micro_usd {
                skipped_count += 1;
                decisions.push(TickDecision {
                    springboard_id: sb.springboard_id,
                    name: sb.name,
                    action: "skipped".to_string(),
                    trace_id: None,
                    reason: "budget_exhausted".to_string(),
                });
                continue;
            }

            let trace_id = Uuid::now_v7().to_string();
            fired_count += 1;
            if !dry_run {
                let run_id = Uuid::now_v7().to_string();
                let next_ms = now_ms.saturating_add(sb.interval_ms);
                let tx = self.conn.transaction()?;
                tx.execute(
                    "UPDATE springboards SET last_run_ms = ?1, next_run_ms = ?2, last_status = 'fired'
                     WHERE springboard_id = ?3",
                    params![now_ms, next_ms, &sb.springboard_id],
                )?;
                tx.execute(
                    "INSERT INTO springboard_runs (
                        run_id, springboard_id, springboard_name, trace_id, fired_at_ms,
                        exit_status, cost_micro_usd, detail
                     ) VALUES (?1, ?2, ?3, ?4, ?5, 'dispatched', 0, ?6)",
                    params![
                        &run_id,
                        &sb.springboard_id,
                        &sb.name,
                        &trace_id,
                        now_ms,
                        format!("dispatched to {}", sb.target_agent)
                    ],
                )?;
                tx.commit()?;
            }

            decisions.push(TickDecision {
                springboard_id: sb.springboard_id,
                name: sb.name,
                action: if dry_run { "would_fire" } else { "fired" }.to_string(),
                trace_id: Some(trace_id),
                reason: "due_and_within_budget".to_string(),
            });
        }

        Ok(TickReport {
            evaluated_at_ms: now_ms,
            dry_run,
            master_paused,
            fired_count,
            skipped_count,
            decisions,
        })
    }

    pub fn seed_demo(&mut self) -> SpringboardResult<usize> {
        let existing: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM springboards WHERE name = 'morning-digest-beat'",
            [],
            |r| r.get(0),
        )?;
        if existing > 0 {
            return Ok(0);
        }

        let now = Utc::now().timestamp_millis();
        let _ = self.arm(ArmSpringboardInput {
            name: "morning-digest-beat".to_string(),
            trigger_kind: TriggerKind::Cron,
            interval_ms: 86_400_000,
            schedule_spec: "0 7 * * *".to_string(),
            target_agent: "fritz-coworker".to_string(),
            capability_scope_json:
                r#"{"allowed_tools":["audit_log_event","sanctuary_recall"],"max_hops":0}"#
                    .to_string(),
            budget_cap_micro_usd: 25_000,
            ttl_ms: 300_000,
            next_run_ms: Some(now.saturating_sub(60_000)), // due now
        })?;

        let _ = self.arm(ArmSpringboardInput {
            name: "storytold-upstream-refresh".to_string(),
            trigger_kind: TriggerKind::Interval,
            interval_ms: 259_200_000,
            schedule_spec: "every 3d".to_string(),
            target_agent: "devcraft".to_string(),
            capability_scope_json:
                r#"{"allowed_tools":["devcraft_upstream","audit_log_event"],"max_hops":0}"#
                    .to_string(),
            budget_cap_micro_usd: 10_000,
            ttl_ms: 600_000,
            next_run_ms: Some(now.saturating_add(3_600_000)),
        })?;

        let _ = self.arm(ArmSpringboardInput {
            name: "shenzhen-handoff-listener".to_string(),
            trigger_kind: TriggerKind::SignedEnvelope,
            interval_ms: 60_000,
            schedule_spec: "on_envelope".to_string(),
            target_agent: "sanctuarycraft".to_string(),
            capability_scope_json: r#"{"allowed_tools":["handoff_verify_receipt"],"max_hops":0}"#
                .to_string(),
            budget_cap_micro_usd: 5_000,
            ttl_ms: 120_000,
            next_run_ms: Some(now.saturating_sub(10_000)),
        })?;
        // Simulate exhausted budget on the 3rd demo trigger to showcase budget guard
        self.record_spend("shenzhen-handoff-listener", 5_000)?;

        Ok(3)
    }

    /// Export an atomic, single-file SQLite WAL-consistent snapshot using `VACUUM INTO`.
    pub fn backup_snapshot(&self, dest: &Path) -> SpringboardResult<String> {
        let dest_str = dest.to_string_lossy().to_string();
        if dest_str.trim().is_empty() {
            return Err(SpringboardError::InvalidInput(
                "backup destination path cannot be empty".to_string(),
            ));
        }
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        if dest.exists() {
            std::fs::remove_file(dest)?;
        }
        self.conn.execute("VACUUM INTO ?1", params![&dest_str])?;
        Ok(dest_str)
    }
}

fn row_to_springboard(row: &rusqlite::Row<'_>) -> rusqlite::Result<SpringboardRecord> {
    let kind_str: String = row.get(2)?;
    let enabled_int: i64 = row.get(10)?;
    Ok(SpringboardRecord {
        springboard_id: row.get(0)?,
        name: row.get(1)?,
        trigger_kind: TriggerKind::from_str(&kind_str).unwrap_or(TriggerKind::Interval),
        interval_ms: row.get(3)?,
        schedule_spec: row.get(4)?,
        target_agent: row.get(5)?,
        capability_scope_json: row.get(6)?,
        budget_cap_micro_usd: u64::try_from(row.get::<_, i64>(7)?).unwrap_or(0),
        spent_micro_usd: u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
        ttl_ms: row.get(9)?,
        enabled: enabled_int != 0,
        next_run_ms: row.get(11)?,
        last_run_ms: row.get(12)?,
        last_status: row.get(13)?,
    })
}
