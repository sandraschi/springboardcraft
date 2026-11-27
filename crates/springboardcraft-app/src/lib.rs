#![forbid(unsafe_code)]

pub mod help;
pub mod llm;
pub mod skins;

use std::path::PathBuf;

use chrono::Utc;
use egui::{RichText, ScrollArea, Ui};

use springboardcraft_core::bus::{Command, dispatch};
use springboardcraft_core::model::{
    SchedulerStatus, SpringboardRecord, SpringboardRunRecord, TickReport,
};
use springboardcraft_core::skills;
use springboardcraft_core::store::SpringboardStore;

use crate::llm::{ChatPersonality, ChatSession, LlmProvider, default_models_for_provider};
use crate::skins::{BackdropStyle, Palette, SkinId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Triggers,
    History,
    LlmSettings,
}

impl ActiveTab {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Triggers, "Armed Triggers"),
        (Self::History, "Run History"),
        (Self::LlmSettings, "LLM & Settings"),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPaneTab {
    AiChat,
    Metadata,
}

/// Embeddable Springboard Trigger Board + Master Kill Switch widget.
pub struct SpringboardCraftView {
    store: SpringboardStore,
    pub db_label: String,
    pub active_tab: ActiveTab,
    pub right_tab: RightPaneTab,
    pub skin: SkinId,
    pub backdrop: BackdropStyle,
    pub last_dark_skin: SkinId,
    pub show_left_sidebar: bool,
    pub show_right_sidebar: bool,
    pub show_tab_bar: bool,
    pub zoom: f32,
    pub status: SchedulerStatus,
    pub selected_trigger: Option<SpringboardRecord>,
    pub springboards: Vec<SpringboardRecord>,
    pub runs: Vec<SpringboardRunRecord>,
    pub last_tick: Option<TickReport>,
    pub chat: ChatSession,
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
            right_tab: RightPaneTab::AiChat,
            skin: SkinId::BattleConsole,
            backdrop: SkinId::BattleConsole.recommended_backdrop(),
            last_dark_skin: SkinId::BattleConsole,
            show_left_sidebar: true,
            show_right_sidebar: true,
            show_tab_bar: true,
            zoom: 1.0,
            status: SchedulerStatus {
                master_paused: false,
                total_springboards: 0,
                enabled_springboards: 0,
                total_runs: 0,
            },
            selected_trigger: None,
            springboards: Vec::new(),
            runs: Vec::new(),
            last_tick: None,
            chat: ChatSession::new("SpringboardCraft"),
            status_line: "Ready (0W idle)".to_string(),
        }
    }

    pub fn toggle_light_dark(&mut self) {
        if self.skin.is_light() {
            self.skin = self.last_dark_skin;
        } else {
            self.last_dark_skin = self.skin;
            self.skin = SkinId::DaylightStudio;
        }
    }

    pub fn cycle_skin(&mut self) {
        self.skin = self.skin.next();
        if !self.skin.is_light() {
            self.last_dark_skin = self.skin;
        }
    }

    pub fn seed_demo(&mut self) {
        let val = dispatch(&mut self.store, Command::SeedDemo);
        let n = val.get("inserted").and_then(|v| v.as_u64()).unwrap_or(0);
        self.status_line = format!("Seeded {n} demo springboards");
        self.refresh();
    }

    pub fn export_atomic_snapshot(&mut self) {
        let ts = Utc::now().format("%Y%m%d_%H%M%S");
        let dest = std::env::temp_dir().join(format!("springboardcraft-snapshot-{ts}.db"));
        match self.store.backup_snapshot(&dest) {
            Ok(p) => self.status_line = format!("Atomic WAL snapshot written: {p}"),
            Err(e) => self.status_line = format!("Snapshot failed: {e}"),
        }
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

    fn current_preprompt(&self) -> String {
        let live = serde_json::to_string(&self.status).unwrap_or_else(|_| "{}".to_string());
        let sel = self
            .selected_trigger
            .as_ref()
            .and_then(|t| serde_json::to_string_pretty(t).ok())
            .unwrap_or_default();
        self.chat.build_preprompt(
            "SpringboardCraft",
            &skills::combined_skills_prompt(),
            &live,
            &sel,
        )
    }

    pub fn show_left_sidebar(&mut self, ui: &mut Ui) {
        let pal = Palette::for_skin(self.skin);
        ui.heading(RichText::new("SpringboardCraft").color(pal.accent));
        ui.label(RichText::new("Zero-Watt Scheduler").color(pal.text_muted));
        ui.separator();
        for (tab, label) in ActiveTab::ALL {
            ui.selectable_value(&mut self.active_tab, tab, label);
        }
        ui.separator();
        ui.label(
            RichText::new("Quick Actions")
                .strong()
                .color(pal.text_muted),
        );
        if ui.button("Dry-Run Tick").clicked() {
            self.run_tick(true);
        }
        if ui.button("Seed Demo").clicked() {
            self.seed_demo();
        }
        if ui.button("Atomic Snapshot").clicked() {
            self.export_atomic_snapshot();
        }
    }

    pub fn show_right_sidebar(&mut self, ui: &mut Ui) {
        let pal = Palette::for_skin(self.skin);
        self.chat.poll();

        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.right_tab,
                RightPaneTab::AiChat,
                "AI Chat (Ctrl+J)",
            );
            ui.selectable_value(&mut self.right_tab, RightPaneTab::Metadata, "Metadata");
        });
        ui.separator();

        match self.right_tab {
            RightPaneTab::AiChat => {
                if !self
                    .chat
                    .settings
                    .provider
                    .is_local(&self.chat.settings.endpoint)
                {
                    ui.label(
                        RichText::new(format!("Cloud provider: {}", self.chat.settings.endpoint))
                            .strong()
                            .color(pal.warn),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            self.chat.settings.provider.label(),
                            self.chat.settings.model
                        ))
                        .color(pal.accent),
                    );
                    if ui.small_button("View Prompt").clicked() {
                        self.chat.show_prompt_modal = !self.chat.show_prompt_modal;
                    }
                    if ui.small_button("Clear").clicked() {
                        self.chat.messages.clear();
                    }
                });
                if self.chat.show_prompt_modal {
                    ui.group(|ui| {
                        ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                            ui.code(self.current_preprompt());
                        });
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("sb_chat_personality")
                        .selected_text(self.chat.settings.personality.label())
                        .width(148.0)
                        .show_ui(ui, |ui| {
                            for persona in ChatPersonality::ALL {
                                ui.selectable_value(
                                    &mut self.chat.settings.personality,
                                    persona,
                                    persona.label(),
                                );
                            }
                        });
                    if ui.small_button("Export .md").clicked() {
                        match self
                            .chat
                            .export_to_file("SpringboardCraft", "SpringboardCraft")
                        {
                            Ok(p) => self.status_line = format!("Exported chat: {}", p.display()),
                            Err(e) => self.status_line = format!("Export failed: {e}"),
                        }
                    }
                    if ui.small_button("Copy MD").clicked() {
                        ui.ctx()
                            .copy_text(self.chat.export_markdown("SpringboardCraft"));
                        self.status_line = "Copied chat Markdown to clipboard".to_string();
                    }
                });
                ui.separator();
                let mut copy_msg: Option<String> = None;
                let scroll_h = (ui.available_height() - 150.0).max(160.0);
                ScrollArea::vertical()
                    .id_salt("sb_chat_scroll")
                    .max_height(scroll_h)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.chat.messages.is_empty() {
                            ui.label(
                                RichText::new("Ask about armed triggers, budget caps, or master kill-switch state.")
                                    .color(pal.text_muted),
                            );
                        }
                        for msg in &self.chat.messages {
                            let color = if msg.is_error {
                                pal.danger
                            } else if msg.role == "user" {
                                pal.accent
                            } else {
                                pal.text_primary
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}:", msg.role))
                                        .strong()
                                        .color(color),
                                );
                                if msg.role == "assistant"
                                    && !msg.is_error
                                    && ui.small_button("Copy").clicked()
                                {
                                    copy_msg = Some(msg.content.clone());
                                }
                            });
                            ui.label(RichText::new(&msg.content).color(color));
                            ui.add_space(4.0);
                        }
                        if self.chat.busy {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Querying LLM...").color(pal.warn));
                            });
                        }
                    });
                if let Some(txt) = copy_msg {
                    ui.ctx().copy_text(txt);
                }
                ui.separator();
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut self.chat.draft)
                        .desired_rows(3)
                        .hint_text("Ask SpringboardCraft (Ctrl+Enter to send)..."),
                );
                let ctrl_enter = resp.has_focus()
                    && ui
                        .ctx()
                        .input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    let can_send = !self.chat.busy && !self.chat.draft.trim().is_empty();
                    if ui
                        .add_enabled(can_send, egui::Button::new("Send"))
                        .clicked()
                        || (ctrl_enter && can_send)
                    {
                        let pre = self.current_preprompt();
                        self.chat.send(pre);
                    }
                    let can_retry =
                        !self.chat.busy && self.chat.messages.iter().any(|m| m.role == "user");
                    if ui
                        .add_enabled(can_retry, egui::Button::new("Retry"))
                        .clicked()
                    {
                        let pre = self.current_preprompt();
                        self.chat.retry_last(pre);
                    }
                    if ui.button("LLM Settings").clicked() {
                        self.active_tab = ActiveTab::LlmSettings;
                    }
                });
            }
            RightPaneTab::Metadata => {
                if let Some(ref sb) = self.selected_trigger {
                    ui.label(RichText::new("Trigger Metadata").strong().color(pal.accent));
                    ui.label(format!("ID: {}", sb.springboard_id));
                    ui.label(format!("Name: {}", sb.name));
                    ui.label(format!("Kind: {}", sb.trigger_kind.as_str()));
                    ui.label(format!("Target: {}", sb.target_agent));
                    ui.label(format!("Interval: {} ms", sb.interval_ms));
                    ui.label(format!(
                        "Budget: {}/{} uUSD",
                        sb.spent_micro_usd, sb.budget_cap_micro_usd
                    ));
                    ui.label(format!("TTL: {} ms", sb.ttl_ms));
                    ui.separator();
                    ui.code(&sb.capability_scope_json);
                } else {
                    ui.label(
                        RichText::new("Select a trigger to inspect capability scope and budget.")
                            .color(pal.text_muted),
                    );
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let pal = Palette::for_skin(self.skin);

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
            ui.separator();
            if ui.button(format!("Skin: {}", self.skin.label())).clicked() {
                self.cycle_skin();
            }
            let mode_btn = if self.skin.is_light() {
                "Dark"
            } else {
                "Light"
            };
            if ui.button(mode_btn).clicked() {
                self.toggle_light_dark();
            }
            if ui.button("Refresh").clicked() {
                self.refresh();
            }
        });
        ui.separator();

        if self.show_tab_bar {
            ui.horizontal(|ui| {
                for (tab, label) in ActiveTab::ALL {
                    ui.selectable_value(&mut self.active_tab, tab, label);
                }
            });
            ui.separator();
        }

        match self.active_tab {
            ActiveTab::Triggers => self.show_triggers(ui, pal),
            ActiveTab::History => self.show_history(ui, pal),
            ActiveTab::LlmSettings => self.show_llm_settings(ui, pal),
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.status_line).color(pal.text_muted));
            ui.separator();
            ui.label(RichText::new(format!("DB: {}", self.db_label)).color(pal.text_muted));
            ui.separator();
            ui.label(
                RichText::new(format!("Zoom: {}%", (self.zoom * 100.0).round() as i32))
                    .color(pal.text_muted),
            );
        });
    }

    fn show_llm_settings(&mut self, ui: &mut Ui, pal: Palette) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Appearance, Trade Dress & AI Chat Settings");
            ui.separator();
            ui.label(RichText::new("Studio Skin (9 DJCraft Presets)").strong());
            ui.horizontal_wrapped(|ui| {
                for skin in SkinId::ALL {
                    if ui
                        .selectable_label(self.skin == skin, skin.label())
                        .clicked()
                    {
                        self.skin = skin;
                        self.backdrop = skin.recommended_backdrop();
                        if !skin.is_light() {
                            self.last_dark_skin = skin;
                        }
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Backdrop Pattern (7 Procedural Patterns)").strong());
            ui.horizontal_wrapped(|ui| {
                for bg in BackdropStyle::ALL {
                    if ui
                        .selectable_label(self.backdrop == bg, bg.label())
                        .clicked()
                    {
                        self.backdrop = bg;
                    }
                }
            });
            ui.separator();
            ui.label(RichText::new("AI Chat Personality").strong());
            ui.horizontal_wrapped(|ui| {
                for persona in ChatPersonality::ALL {
                    if ui
                        .selectable_label(
                            self.chat.settings.personality == persona,
                            persona.label(),
                        )
                        .clicked()
                    {
                        self.chat.settings.personality = persona;
                    }
                }
            });
            ui.label(
                RichText::new(self.chat.settings.personality.prompt_directive())
                    .color(pal.text_muted),
            );
            ui.separator();
            ui.label(
                RichText::new("Local Ollama is default. API keys stay in environment variables.")
                    .color(pal.text_muted),
            );
            ui.horizontal(|ui| {
                ui.label("Provider:");
                if ui
                    .selectable_value(
                        &mut self.chat.settings.provider,
                        LlmProvider::Ollama,
                        "Ollama (Local)",
                    )
                    .clicked()
                {
                    self.chat.available_models =
                        default_models_for_provider(LlmProvider::Ollama, &self.chat.settings.model);
                }
                if ui
                    .selectable_value(
                        &mut self.chat.settings.provider,
                        LlmProvider::OpenAiCompatible,
                        "OpenAI-Compatible",
                    )
                    .clicked()
                {
                    self.chat.available_models = default_models_for_provider(
                        LlmProvider::OpenAiCompatible,
                        &self.chat.settings.model,
                    );
                }
            });
            ui.horizontal(|ui| {
                ui.label("Endpoint URL:");
                ui.text_edit_singleline(&mut self.chat.settings.endpoint);
            });
            ui.horizontal(|ui| {
                ui.label("Model Selector:");
                egui::ComboBox::from_id_salt("sb_model_selector")
                    .selected_text(&self.chat.settings.model)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for m in &self.chat.available_models {
                            ui.selectable_value(&mut self.chat.settings.model, m.clone(), m);
                        }
                    });
                if ui.button("Refresh Models").clicked() {
                    match self.chat.refresh_models() {
                        Ok(n) => self.status_line = format!("Loaded {n} models"),
                        Err(e) => self.status_line = e,
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Custom Model Override:");
                ui.text_edit_singleline(&mut self.chat.settings.model);
            });
            ui.horizontal(|ui| {
                ui.label("Temperature:");
                ui.add(egui::Slider::new(
                    &mut self.chat.settings.temperature,
                    0.0..=1.5,
                ));
            });
            ui.horizontal(|ui| {
                ui.label("Context (num_ctx):");
                ui.add(egui::DragValue::new(&mut self.chat.settings.num_ctx).range(2048..=131072));
            });
            ui.horizontal(|ui| {
                ui.label("API Key Env Var:");
                ui.text_edit_singleline(&mut self.chat.settings.api_key_env);
            });
            ui.label("Extra User Instructions:");
            ui.text_edit_multiline(&mut self.chat.settings.extra_instructions);
            if ui.button("Save LLM Settings").clicked() {
                match self.chat.settings.save("SpringboardCraft") {
                    Ok(()) => self.status_line = "Saved LLM settings".to_string(),
                    Err(e) => self.status_line = format!("Save failed: {e}"),
                }
            }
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
            let list = self.springboards.clone();
            for sb in list {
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
                        if ui
                            .selectable_label(
                                self.selected_trigger
                                    .as_ref()
                                    .is_some_and(|s| s.springboard_id == sb.springboard_id),
                                RichText::new(&sb.name).strong().color(pal.text_primary),
                            )
                            .clicked()
                        {
                            self.selected_trigger = Some(sb.clone());
                            self.right_tab = RightPaneTab::Metadata;
                        }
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
    fn all_nine_trade_dress_skins_maintain_high_contrast() {
        let light = Palette::for_skin(SkinId::DaylightStudio);
        let lsum = u16::from(light.text_primary.r())
            + u16::from(light.text_primary.g())
            + u16::from(light.text_primary.b());
        assert!(lsum < 150);
        for skin in SkinId::ALL {
            if !skin.is_light() {
                let p = Palette::for_skin(skin);
                let sum = u16::from(p.text_primary.r())
                    + u16::from(p.text_primary.g())
                    + u16::from(p.text_primary.b());
                assert!(sum > 600);
            }
        }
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
