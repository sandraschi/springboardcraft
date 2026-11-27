#![forbid(unsafe_code)]

use std::path::PathBuf;

use chrono::Utc;
use egui::{Color32, RichText, ScrollArea, Ui};

use springboardcraft_core::bus::{Command, dispatch};
use springboardcraft_core::model::{
    SchedulerStatus, SpringboardRecord, SpringboardRunRecord, TickReport,
};
use springboardcraft_core::store::SpringboardStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Triggers,
    History,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub ok: Color32,
}

impl Palette {
    pub fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                text_primary: Color32::from_rgb(235, 240, 248),
                text_muted: Color32::from_rgb(165, 178, 198),
                accent: Color32::from_rgb(96, 165, 250),
                danger: Color32::from_rgb(248, 113, 113),
                warn: Color32::from_rgb(251, 191, 36),
                ok: Color32::from_rgb(74, 222, 128),
            }
        } else {
            Self {
                text_primary: Color32::from_rgb(17, 24, 39),
                text_muted: Color32::from_rgb(55, 65, 81),
                accent: Color32::from_rgb(29, 78, 216),
                danger: Color32::from_rgb(185, 28, 28),
                warn: Color32::from_rgb(161, 98, 7),
                ok: Color32::from_rgb(21, 128, 61),
            }
        }
    }
}

/// Embeddable Springboard Trigger Board + Master Kill Switch widget.
pub struct SpringboardCraftView {
    store: SpringboardStore,
    pub db_label: String,
    pub active_tab: ActiveTab,
    pub dark_mode: bool,
    pub zoom: f32,
    pub status: SchedulerStatus,
    pub springboards: Vec<SpringboardRecord>,
    pub runs: Vec<SpringboardRunRecord>,
    pub last_tick: Option<TickReport>,
    pub status_line: String,
}

impl SpringboardCraftView {
    pub fn from_db_path(path: PathBuf) -> Result<Self, String> {
        let label = path.display().to_string();
        let store = SpringboardStore::open(&path).map_err(|e| format!("open db: {e}"))?;
        let mut view = Self::new_with_store(store, label);
        view.refresh();
        Ok(view)
    }

    pub fn new_in_memory() -> Result<Self, String> {
        let store = SpringboardStore::open_in_memory().map_err(|e| format!("mem db: {e}"))?;
        let mut view = Self::new_with_store(store, ":memory:".to_string());
        view.refresh();
        Ok(view)
    }

    fn new_with_store(store: SpringboardStore, db_label: String) -> Self {
        Self {
            store,
            db_label,
            active_tab: ActiveTab::Triggers,
            dark_mode: true,
            zoom: 1.0,
            status: SchedulerStatus {
                master_paused: false,
                total_springboards: 0,
                enabled_springboards: 0,
                total_runs: 0,
            },
            springboards: Vec::new(),
            runs: Vec::new(),
            last_tick: None,
            status_line: "Ready (0W idle)".to_string(),
        }
    }

    pub fn seed_demo(&mut self) {
        let val = dispatch(&mut self.store, Command::SeedDemo);
        let n = val.get("inserted").and_then(|v| v.as_u64()).unwrap_or(0);
        self.status_line = format!("Seeded {n} demo springboards");
        self.refresh();
    }

    pub fn toggle_master_kill_switch_human(&mut self) {
        let next = !self.status.master_paused;
        match self.store.set_master_paused(next, "sandra", true) {
            Ok(p) => {
                self.status_line = if p {
                    "MASTER KILL SWITCH ENGAGED (all triggers halted)".to_string()
                } else {
                    "Master kill switch cleared by human".to_string()
                };
                self.refresh();
            }
            Err(e) => self.status_line = format!("Kill switch error: {e}"),
        }
    }

    pub fn run_tick(&mut self, dry_run: bool) {
        match self.store.tick(Utc::now().timestamp_millis(), dry_run) {
            Ok(rep) => {
                self.status_line = format!(
                    "Tick (dry_run={}): {} fired, {} skipped",
                    rep.dry_run, rep.fired_count, rep.skipped_count
                );
                self.last_tick = Some(rep);
                self.refresh();
            }
            Err(e) => self.status_line = format!("Tick error: {e}"),
        }
    }

    pub fn refresh(&mut self) {
        self.status = self.store.status().unwrap_or(SchedulerStatus {
            master_paused: false,
            total_springboards: 0,
            enabled_springboards: 0,
            total_runs: 0,
        });
        self.springboards = self.store.list().unwrap_or_default();
        self.runs = self.store.history(100).unwrap_or_default();
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let pal = Palette::for_theme(self.dark_mode);

        // Master Kill Switch banner
        ui.horizontal_wrapped(|ui| {
            let (ks_label, ks_color) = if self.status.master_paused {
                ("MASTER KILL SWITCH: PAUSED (Click to Resume)", pal.danger)
            } else {
                ("System Armed (Click for Master Kill Switch)", pal.ok)
            };
            if ui
                .button(RichText::new(ks_label).strong().color(ks_color))
                .clicked()
            {
                self.toggle_master_kill_switch_human();
            }
            ui.separator();
            if ui.button("Dry-Run Tick").clicked() {
                self.run_tick(true);
            }
            if ui.button("Fire Due Triggers").clicked() {
                self.run_tick(false);
            }
            if ui.button("Seed Demo").clicked() {
                self.seed_demo();
            }
            if ui.button("Refresh").clicked() {
                self.refresh();
            }
            ui.separator();
            ui.label(
                RichText::new(format!("Zoom: {}%", (self.zoom * 100.0).round() as i32))
                    .color(pal.text_muted),
            );
        });
        ui.separator();

        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.active_tab,
                ActiveTab::Triggers,
                format!("Armed Triggers ({})", self.springboards.len()),
            );
            ui.selectable_value(
                &mut self.active_tab,
                ActiveTab::History,
                format!("Run History ({})", self.runs.len()),
            );
        });
        ui.separator();

        match self.active_tab {
            ActiveTab::Triggers => self.show_triggers(ui, pal),
            ActiveTab::History => self.show_history(ui, pal),
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status_line).color(pal.text_muted));
            ui.separator();
            ui.label(RichText::new(format!("DB: {}", self.db_label)).color(pal.text_muted));
        });
    }

    fn show_triggers(&mut self, ui: &mut Ui, pal: Palette) {
        let mut toggle: Option<(String, bool)> = None;
        ScrollArea::vertical().show(ui, |ui| {
            if self.springboards.is_empty() {
                ui.label(
                    RichText::new("No springboards armed. Click 'Seed Demo' to populate.")
                        .color(pal.text_muted),
                );
            }
            for sb in &self.springboards {
                let over_budget = sb.spent_micro_usd >= sb.budget_cap_micro_usd;
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let st_color = if !sb.enabled {
                            pal.text_muted
                        } else if over_budget {
                            pal.danger
                        } else {
                            pal.ok
                        };
                        ui.label(RichText::new(&sb.name).strong().color(pal.text_primary));
                        ui.label(
                            RichText::new(format!(
                                "[{} -> {}]",
                                sb.trigger_kind.as_str(),
                                sb.target_agent
                            ))
                            .color(pal.accent),
                        );
                        ui.label(
                            RichText::new(format!(
                                "budget: {}/{} uUSD | status: {}",
                                sb.spent_micro_usd, sb.budget_cap_micro_usd, sb.last_status
                            ))
                            .color(st_color),
                        );
                        let btn = if sb.enabled { "Pause" } else { "Resume" };
                        if ui.button(btn).clicked() {
                            toggle = Some((sb.name.clone(), !sb.enabled));
                        }
                    });
                    ui.code(&sb.capability_scope_json);
                });
            }
        });
        if let Some((name, en)) = toggle {
            let _ = self.store.set_enabled(&name, en);
            self.refresh();
        }
    }

    fn show_history(&self, ui: &mut Ui, pal: Palette) {
        ScrollArea::vertical().show(ui, |ui| {
            if self.runs.is_empty() {
                ui.label(RichText::new("No runs recorded yet.").color(pal.text_muted));
            }
            for r in &self.runs {
                ui.label(
                    RichText::new(format!(
                        "[{}] {} | trace={} | {}",
                        r.exit_status, r.springboard_name, r.trace_id, r.detail
                    ))
                    .color(pal.text_primary),
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_view_seed_tick_and_kill_switch_parity() {
        let mut view = SpringboardCraftView::new_in_memory()
            .ok()
            .unwrap_or_else(|| std::process::abort());
        view.seed_demo();
        assert_eq!(view.springboards.len(), 3);

        view.run_tick(true);
        assert!(
            view.last_tick
                .as_ref()
                .is_some_and(|r| r.fired_count == 1 && r.dry_run)
        );
        assert!(view.runs.is_empty());

        view.toggle_master_kill_switch_human();
        assert!(view.status.master_paused);
        view.run_tick(false);
        assert!(view.last_tick.as_ref().is_some_and(|r| r.fired_count == 0));

        view.toggle_master_kill_switch_human();
        assert!(!view.status.master_paused);
        view.run_tick(false);
        assert_eq!(view.runs.len(), 1);
    }

    #[test]
    fn light_and_dark_palettes_maintain_high_contrast() {
        let light = Palette::for_theme(false);
        let dark = Palette::for_theme(true);
        let lsum = u16::from(light.text_primary.r())
            + u16::from(light.text_primary.g())
            + u16::from(light.text_primary.b());
        let dsum = u16::from(dark.text_primary.r())
            + u16::from(dark.text_primary.g())
            + u16::from(dark.text_primary.b());
        assert!(lsum < 150);
        assert!(dsum > 600);
    }

    #[test]
    fn default_zoom_and_idle_status_initialized() {
        let view = SpringboardCraftView::new_in_memory()
            .ok()
            .unwrap_or_else(|| std::process::abort());
        assert!((view.zoom - 1.0).abs() < f32::EPSILON);
        assert!(!view.status.master_paused);
    }

    #[test]
    fn empty_tick_produces_zero_fired_and_zero_skipped() {
        let mut view = SpringboardCraftView::new_in_memory()
            .ok()
            .unwrap_or_else(|| std::process::abort());
        view.run_tick(true);
        assert!(
            view.last_tick
                .as_ref()
                .is_some_and(|r| r.fired_count == 0 && r.skipped_count == 0)
        );
    }
}
