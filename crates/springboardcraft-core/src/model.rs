use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::{MAX_IDENT_LEN, MAX_SCOPE_JSON_BYTES, SpringboardError, SpringboardResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Interval,
    Cron,
    GitChange,
    FileWatch,
    SqliteState,
    SignedEnvelope,
}

impl TriggerKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Interval => "interval",
            Self::Cron => "cron",
            Self::GitChange => "git_change",
            Self::FileWatch => "file_watch",
            Self::SqliteState => "sqlite_state",
            Self::SignedEnvelope => "signed_envelope",
        }
    }
}

impl FromStr for TriggerKind {
    type Err = SpringboardError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "interval" => Ok(Self::Interval),
            "cron" => Ok(Self::Cron),
            "git_change" | "git" => Ok(Self::GitChange),
            "file_watch" | "fs" => Ok(Self::FileWatch),
            "sqlite_state" | "sqlite" => Ok(Self::SqliteState),
            "signed_envelope" | "envelope" => Ok(Self::SignedEnvelope),
            other => Err(SpringboardError::InvalidInput(format!(
                "unknown trigger_kind '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArmSpringboardInput {
    pub name: String,
    pub trigger_kind: TriggerKind,
    /// Interval in milliseconds (>= 1000) for interval triggers, or step cadence.
    #[serde(default = "default_interval")]
    pub interval_ms: i64,
    #[serde(default)]
    pub schedule_spec: String,
    pub target_agent: String,
    #[serde(default = "default_scope")]
    pub capability_scope_json: String,
    pub budget_cap_micro_usd: u64,
    #[serde(default = "default_ttl")]
    pub ttl_ms: i64,
    #[serde(default)]
    pub next_run_ms: Option<i64>,
}

fn default_interval() -> i64 {
    3_600_000
}

fn default_scope() -> String {
    r#"{"allowed_tools":["audit_log_event"],"max_hops":0}"#.to_string()
}

fn default_ttl() -> i64 {
    300_000
}

impl ArmSpringboardInput {
    pub fn validate(&self) -> SpringboardResult<()> {
        validate_ident("name", &self.name)?;
        validate_ident("target_agent", &self.target_agent)?;
        if self.interval_ms < 1_000 {
            return Err(SpringboardError::InvalidInput(
                "interval_ms must be >= 1000 ms".to_string(),
            ));
        }
        if self.ttl_ms <= 0 {
            return Err(SpringboardError::InvalidInput(
                "ttl_ms must be > 0".to_string(),
            ));
        }
        if self.capability_scope_json.len() > MAX_SCOPE_JSON_BYTES {
            return Err(SpringboardError::InvalidInput(
                "capability_scope_json exceeds max size".to_string(),
            ));
        }
        // Validate capability_scope_json is well-formed JSON
        let _: serde_json::Value =
            serde_json::from_str(&self.capability_scope_json).map_err(|e| {
                SpringboardError::InvalidInput(format!("invalid capability_scope_json: {e}"))
            })?;
        Ok(())
    }
}

pub fn validate_ident(field: &str, val: &str) -> SpringboardResult<()> {
    let t = val.trim();
    if t.is_empty() {
        return Err(SpringboardError::InvalidInput(format!(
            "{field} cannot be empty"
        )));
    }
    if t.len() > MAX_IDENT_LEN {
        return Err(SpringboardError::InvalidInput(format!(
            "{field} exceeds max length ({MAX_IDENT_LEN} bytes)"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpringboardRecord {
    pub springboard_id: String,
    pub name: String,
    pub trigger_kind: TriggerKind,
    pub interval_ms: i64,
    pub schedule_spec: String,
    pub target_agent: String,
    pub capability_scope_json: String,
    pub budget_cap_micro_usd: u64,
    pub spent_micro_usd: u64,
    pub ttl_ms: i64,
    pub enabled: bool,
    pub next_run_ms: i64,
    pub last_run_ms: Option<i64>,
    pub last_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpringboardRunRecord {
    pub run_id: String,
    pub springboard_id: String,
    pub springboard_name: String,
    pub trace_id: String,
    pub fired_at_ms: i64,
    pub exit_status: String,
    pub cost_micro_usd: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickDecision {
    pub springboard_id: String,
    pub name: String,
    pub action: String,
    pub trace_id: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickReport {
    pub evaluated_at_ms: i64,
    pub dry_run: bool,
    pub master_paused: bool,
    pub fired_count: usize,
    pub skipped_count: usize,
    pub decisions: Vec<TickDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerStatus {
    pub master_paused: bool,
    pub total_springboards: usize,
    pub enabled_springboards: usize,
    pub total_runs: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_kind_parses_all_variants_and_rejects_unknown() {
        assert_eq!(
            TriggerKind::from_str("interval").ok(),
            Some(TriggerKind::Interval)
        );
        assert_eq!(TriggerKind::from_str("cron").ok(), Some(TriggerKind::Cron));
        assert_eq!(
            TriggerKind::from_str("git_change").ok(),
            Some(TriggerKind::GitChange)
        );
        assert_eq!(
            TriggerKind::from_str("file_watch").ok(),
            Some(TriggerKind::FileWatch)
        );
        assert_eq!(
            TriggerKind::from_str("sqlite_state").ok(),
            Some(TriggerKind::SqliteState)
        );
        assert_eq!(
            TriggerKind::from_str("signed_envelope").ok(),
            Some(TriggerKind::SignedEnvelope)
        );
        assert!(TriggerKind::from_str("ambient_loop").is_err());
    }

    #[test]
    fn arm_validation_rejects_invalid_interval_and_malformed_json() {
        let bad_interval = ArmSpringboardInput {
            name: "fast".to_string(),
            trigger_kind: TriggerKind::Interval,
            interval_ms: 50,
            schedule_spec: String::new(),
            target_agent: "fritz".to_string(),
            capability_scope_json: "{}".to_string(),
            budget_cap_micro_usd: 1000,
            ttl_ms: 10_000,
            next_run_ms: None,
        };
        assert!(bad_interval.validate().is_err());

        let bad_json = ArmSpringboardInput {
            name: "badjson".to_string(),
            trigger_kind: TriggerKind::Interval,
            interval_ms: 5000,
            schedule_spec: String::new(),
            target_agent: "fritz".to_string(),
            capability_scope_json: "{not-json".to_string(),
            budget_cap_micro_usd: 1000,
            ttl_ms: 10_000,
            next_run_ms: None,
        };
        assert!(bad_json.validate().is_err());
    }
}
