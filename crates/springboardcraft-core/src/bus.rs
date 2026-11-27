use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::ArmSpringboardInput;
use crate::store::SpringboardStore;

pub const CMD_ARM: &str = "springboard_arm";
pub const CMD_LIST: &str = "springboard_list";
pub const CMD_PAUSE: &str = "springboard_pause";
pub const CMD_TICK: &str = "springboard_tick";
pub const CMD_HISTORY: &str = "springboard_history";
pub const CMD_STATUS: &str = "springboard_status";
pub const CMD_SEED_DEMO: &str = "springboard_seed_demo";
pub const CMD_BACKUP_SNAPSHOT: &str = "springboard_backup_snapshot";
pub const CMD_SKILL_READ: &str = "springboard_skill_read";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", content = "args", rename_all = "snake_case")]
pub enum Command {
    Arm(ArmSpringboardInput),
    List,
    PauseOne {
        name_or_id: String,
    },
    ResumeOne {
        name_or_id: String,
    },
    SetMasterPaused {
        paused: bool,
        actor: String,
        is_human: bool,
    },
    Tick {
        now_ms: Option<i64>,
        dry_run: bool,
    },
    History {
        limit: Option<usize>,
    },
    Status,
    SeedDemo,
    BackupSnapshot {
        dest_path: String,
    },
    SkillRead {
        name: Option<String>,
    },
}

pub fn dispatch(store: &mut SpringboardStore, cmd: Command) -> Value {
    let res: Result<Value, String> = match cmd {
        Command::Arm(inp) => store
            .arm(inp)
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::List => store
            .list()
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::PauseOne { name_or_id } => store
            .set_enabled(&name_or_id, false)
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::ResumeOne { name_or_id } => store
            .set_enabled(&name_or_id, true)
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::SetMasterPaused {
            paused,
            actor,
            is_human,
        } => store
            .set_master_paused(paused, &actor, is_human)
            .map_err(|e| e.to_string())
            .map(|p| json!({ "master_paused": p })),
        Command::Tick { now_ms, dry_run } => store
            .tick(
                now_ms.unwrap_or_else(|| Utc::now().timestamp_millis()),
                dry_run,
            )
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::History { limit } => store
            .history(limit.unwrap_or(50))
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::Status => store
            .status()
            .map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
        Command::SeedDemo => store
            .seed_demo()
            .map_err(|e| e.to_string())
            .map(|inserted| json!({ "inserted": inserted, "data_origin": "demo" })),
        Command::BackupSnapshot { dest_path } => store
            .backup_snapshot(std::path::Path::new(&dest_path))
            .map_err(|e| e.to_string())
            .map(|path| json!({ "snapshot_path": path, "method": "VACUUM INTO" })),
        Command::SkillRead { name } => match name {
            None => serde_json::to_value(crate::skills::list_skills()).map_err(|e| e.to_string()),
            Some(ref n) => match crate::skills::read_skill_by_name(n) {
                Some(body) => Ok(json!({ "name": n, "content": body })),
                None => Err(format!("unknown skill: {n}")),
            },
        },
    };

    match res {
        Ok(v) => v,
        Err(msg) => json!({ "error": msg }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TriggerKind;

    fn mem_store() -> SpringboardStore {
        SpringboardStore::open_in_memory()
            .ok()
            .unwrap_or_else(|| std::process::abort())
    }

    #[test]
    fn tick_dry_run_has_zero_side_effects_and_respects_budget_cap() {
        let mut s = mem_store();
        let _ = s.seed_demo();
        let now = Utc::now().timestamp_millis();

        let dry = s
            .tick(now, true)
            .ok()
            .unwrap_or_else(|| std::process::abort());
        assert_eq!(dry.fired_count, 1); // morning-digest-beat due & under budget
        assert_eq!(dry.skipped_count, 2); // 1 not_due, 1 budget_exhausted
        assert!(s.history(10).unwrap_or_default().is_empty());

        let live = s
            .tick(now, false)
            .ok()
            .unwrap_or_else(|| std::process::abort());
        assert_eq!(live.fired_count, 1);
        assert_eq!(s.history(10).unwrap_or_default().len(), 1);
    }

    #[test]
    fn master_kill_switch_halts_all_and_blocks_autonomous_resume() {
        let mut s = mem_store();
        let _ = s.seed_demo();

        // Agent can activate emergency kill switch
        assert!(
            s.set_master_paused(true, "auditcraft-loop-guard", false)
                .is_ok()
        );

        let rep = s
            .tick(Utc::now().timestamp_millis(), false)
            .ok()
            .unwrap_or_else(|| std::process::abort());
        assert!(rep.master_paused);
        assert_eq!(rep.fired_count, 0);
        assert_eq!(rep.skipped_count, 3);

        // Autonomous agent CANNOT clear master kill switch
        assert!(s.set_master_paused(false, "rogue-agent", false).is_err());

        // Human CAN clear master kill switch
        assert!(s.set_master_paused(false, "sandra", true).is_ok());
        assert!(!s.is_master_paused().unwrap_or(true));
    }

    #[test]
    fn pause_and_resume_individual_springboard() {
        let mut s = mem_store();
        let _ = s.seed_demo();
        let paused = s.set_enabled("morning-digest-beat", false).ok();
        assert!(paused.as_ref().is_some_and(|x| !x.enabled));

        let rep = s
            .tick(Utc::now().timestamp_millis(), true)
            .ok()
            .unwrap_or_else(|| std::process::abort());
        assert_eq!(rep.fired_count, 0);

        let resumed = s.set_enabled("morning-digest-beat", true).ok();
        assert!(resumed.as_ref().is_some_and(|x| x.enabled));
    }

    #[test]
    fn arm_upserts_existing_name_cleanly() {
        let mut s = mem_store();
        let r1 = s
            .arm(ArmSpringboardInput {
                name: "job-1".to_string(),
                trigger_kind: TriggerKind::Interval,
                interval_ms: 60_000,
                schedule_spec: "1m".to_string(),
                target_agent: "fritz".to_string(),
                capability_scope_json: "{}".to_string(),
                budget_cap_micro_usd: 1000,
                ttl_ms: 10_000,
                next_run_ms: Some(1000),
            })
            .ok();
        let r2 = s
            .arm(ArmSpringboardInput {
                name: "job-1".to_string(),
                trigger_kind: TriggerKind::Interval,
                interval_ms: 120_000,
                schedule_spec: "2m".to_string(),
                target_agent: "devcraft".to_string(),
                capability_scope_json: "{}".to_string(),
                budget_cap_micro_usd: 2000,
                ttl_ms: 10_000,
                next_run_ms: Some(2000),
            })
            .ok();
        assert!(r1.is_some());
        assert!(
            r2.as_ref()
                .is_some_and(|x| x.interval_ms == 120_000 && x.target_agent == "devcraft")
        );
        assert_eq!(s.list().unwrap_or_default().len(), 1);
    }

    #[test]
    fn demo_seeder_is_idempotent_and_status_counts_match() {
        let mut s = mem_store();
        assert_eq!(s.seed_demo().unwrap_or(0), 3);
        assert_eq!(s.seed_demo().unwrap_or(99), 0);
        let st = s.status().ok().unwrap_or_else(|| std::process::abort());
        assert_eq!(st.total_springboards, 3);
        assert_eq!(st.enabled_springboards, 3);
        assert!(!st.master_paused);
    }

    #[test]
    fn dispatch_bus_encodes_missing_springboard_as_error_json() {
        let mut s = mem_store();
        let err = dispatch(
            &mut s,
            Command::PauseOne {
                name_or_id: "does-not-exist".to_string(),
            },
        );
        assert!(err.get("error").is_some());
    }

    #[test]
    fn fired_springboard_advances_next_run_ms() {
        let mut s = mem_store();
        let _ = s.arm(ArmSpringboardInput {
            name: "pulse".to_string(),
            trigger_kind: TriggerKind::Interval,
            interval_ms: 60_000,
            schedule_spec: "1m".to_string(),
            target_agent: "fritz".to_string(),
            capability_scope_json: "{}".to_string(),
            budget_cap_micro_usd: 5000,
            ttl_ms: 30_000,
            next_run_ms: Some(1_000_000),
        });
        let rep = s.tick(1_000_500, false).ok();
        assert!(rep.as_ref().is_some_and(|r| r.fired_count == 1));
        let updated = s.get_by_name("pulse").ok();
        assert!(updated.as_ref().is_some_and(|x| x.next_run_ms == 1_060_500));
    }

    #[test]
    fn budget_exhaustion_blocks_second_run_after_spend() {
        let mut s = mem_store();
        let _ = s.arm(ArmSpringboardInput {
            name: "capped".to_string(),
            trigger_kind: TriggerKind::Interval,
            interval_ms: 1000,
            schedule_spec: "1s".to_string(),
            target_agent: "opus".to_string(),
            capability_scope_json: "{}".to_string(),
            budget_cap_micro_usd: 100,
            ttl_ms: 5000,
            next_run_ms: Some(1000),
        });
        let _ = s.record_spend("capped", 100);
        let rep = s.tick(2000, false).ok();
        assert!(
            rep.as_ref()
                .is_some_and(|r| r.fired_count == 0 && r.decisions[0].reason == "budget_exhausted")
        );
    }
}
