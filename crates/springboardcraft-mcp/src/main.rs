#![forbid(unsafe_code)]

mod mcp;

use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use clap::{Parser, Subcommand};

use springboardcraft_core::bus::{Command, dispatch};
use springboardcraft_core::default_db_path;
use springboardcraft_core::model::{ArmSpringboardInput, TriggerKind};
use springboardcraft_core::store::SpringboardStore;

#[derive(Parser)]
#[command(
    name = "springboardcraft-mcp",
    version,
    about = "SpringboardCraft CLI and MCP 2026-07-28 stdio server"
)]
struct Cli {
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    #[arg(long, global = true, default_value_t = false)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Launch MCP 2026-07-28 stdio server
    Mcp,
    /// Seed 3 demo springboards (including an over-budget guard example)
    Demo,
    /// Arm or update a springboard trigger
    Arm {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "interval")]
        kind: String,
        #[arg(long, default_value_t = 3_600_000)]
        interval_ms: i64,
        #[arg(long, default_value = "")]
        schedule: String,
        #[arg(long)]
        agent: String,
        #[arg(
            long,
            default_value = "{\"allowed_tools\":[\"audit_log_event\"],\"max_hops\":0}"
        )]
        scope_json: String,
        #[arg(long, default_value_t = 25_000)]
        budget_micro_usd: u64,
        #[arg(long, default_value_t = 300_000)]
        ttl_ms: i64,
    },
    /// List all springboards
    List,
    /// Pause a single springboard
    Pause { name_or_id: String },
    /// Resume a single springboard
    Resume { name_or_id: String },
    /// Activate the global master kill switch (halts all triggers)
    PauseAll {
        #[arg(long, default_value = "sandra")]
        actor: String,
    },
    /// Human-only command to clear the global master kill switch
    ResumeAll {
        #[arg(long, default_value = "sandra")]
        actor: String,
    },
    /// Evaluate due triggers (single-shot, zero-watt idle)
    Tick {
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
    /// List recent execution history
    History {
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Show scheduler and kill-switch status
    Status,
    /// Export an atomic single-file SQLite VACUUM INTO snapshot
    Backup { dest: PathBuf },
    /// Inspect or export bundled Agent Skills
    Skills {
        #[command(subcommand)]
        action: SkillAction,
    },
}

#[derive(Subcommand)]
enum SkillAction {
    List,
    Show {
        name: String,
    },
    Export {
        #[arg(long)]
        to: PathBuf,
        #[arg(long, default_value_t = false)]
        force: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let db_path = cli.db.unwrap_or_else(default_db_path);
    let mut store = match SpringboardStore::open(&db_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "[springboardcraft-mcp] failed to open db {}: {e}",
                db_path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    if matches!(cli.command, Commands::Mcp) {
        return match mcp::run_mcp_stdio(&mut store) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("[springboardcraft-mcp] stdio error: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let cmd = match cli.command {
        Commands::Demo => Command::SeedDemo,
        Commands::Arm {
            name,
            kind,
            interval_ms,
            schedule,
            agent,
            scope_json,
            budget_micro_usd,
            ttl_ms,
        } => {
            let trigger_kind = match TriggerKind::from_str(&kind) {
                Ok(k) => k,
                Err(e) => {
                    eprintln!("[springboardcraft-mcp] {e}");
                    return ExitCode::FAILURE;
                }
            };
            Command::Arm(ArmSpringboardInput {
                name,
                trigger_kind,
                interval_ms,
                schedule_spec: schedule,
                target_agent: agent,
                capability_scope_json: scope_json,
                budget_cap_micro_usd: budget_micro_usd,
                ttl_ms,
                next_run_ms: None,
            })
        }
        Commands::List => Command::List,
        Commands::Pause { name_or_id } => Command::PauseOne { name_or_id },
        Commands::Resume { name_or_id } => Command::ResumeOne { name_or_id },
        Commands::PauseAll { actor } => Command::SetMasterPaused {
            paused: true,
            actor,
            is_human: true,
        },
        Commands::ResumeAll { actor } => Command::SetMasterPaused {
            paused: false,
            actor,
            is_human: true,
        },
        Commands::Tick { dry_run } => Command::Tick {
            now_ms: None,
            dry_run,
        },
        Commands::History { limit } => Command::History { limit: Some(limit) },
        Commands::Status => Command::Status,
        Commands::Backup { dest } => Command::BackupSnapshot {
            dest_path: dest.to_string_lossy().to_string(),
        },
        Commands::Skills { action } => match action {
            SkillAction::List => Command::SkillRead { name: None },
            SkillAction::Show { name } => Command::SkillRead { name: Some(name) },
            SkillAction::Export { to, force } => {
                match springboardcraft_core::skills::export_skills(&to, force) {
                    Ok(paths) => {
                        for p in paths {
                            println!("{p}");
                        }
                        return ExitCode::SUCCESS;
                    }
                    Err(e) => {
                        eprintln!("[springboardcraft-mcp] skills export failed: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
        },
        Commands::Mcp => return ExitCode::SUCCESS,
    };

    let res = dispatch(&mut store, cmd);
    let has_err = res.get("error").is_some();
    let rendered = if cli.json {
        serde_json::to_string(&res)
    } else {
        serde_json::to_string_pretty(&res)
    };
    match rendered {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("[springboardcraft-mcp] format error: {e}");
            return ExitCode::FAILURE;
        }
    }
    if has_err {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
