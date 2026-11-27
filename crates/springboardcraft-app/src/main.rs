#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use eframe::egui;
use springboardcraft_app::SpringboardCraftView;
use springboardcraft_core::default_db_path;

struct SpringboardCraftApp {
    view: SpringboardCraftView,
    show_about: bool,
}

impl eframe::App for SpringboardCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let scroll_delta = ctx.input(|i| {
            if i.modifiers.ctrl {
                i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if scroll_delta.abs() > f32::EPSILON {
            let step = if scroll_delta > 0.0 { 0.1 } else { -0.1 };
            self.view.zoom = (self.view.zoom + step).clamp(0.7, 2.2);
        }
        ctx.set_pixels_per_point(self.view.zoom);

        if self.view.dark_mode {
            ctx.set_visuals(egui::Visuals::dark());
        } else {
            ctx.set_visuals(egui::Visuals::light());
        }

        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Seed Demo Triggers").clicked() {
                        self.view.seed_demo();
                        ui.close();
                    }
                    if ui.button("Dry-Run Tick").clicked() {
                        self.view.run_tick(true);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("View", |ui| {
                    let lbl = if self.view.dark_mode {
                        "Switch to Light Mode"
                    } else {
                        "Switch to Dark Mode"
                    };
                    if ui.button(lbl).clicked() {
                        self.view.dark_mode = !self.view.dark_mode;
                        ui.close();
                    }
                    if ui.button("Reset Zoom (100%)").clicked() {
                        self.view.zoom = 1.0;
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("About SpringboardCraft").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            self.view.show(ui);
        });

        if self.show_about {
            egui::Window::new("About SpringboardCraft")
                .open(&mut self.show_about)
                .collapsible(false)
                .show(&ctx, |ui| {
                    ui.label(format!("SpringboardCraft v{}", env!("CARGO_PKG_VERSION")));
                    ui.label("Zero-watt deterministic trigger scheduler & master kill switch.");
                    ui.label("License: MIT OR Apache-2.0");
                });
        }
    }
}

fn parse_args() -> (bool, Option<PathBuf>) {
    let mut smoke = false;
    let mut db_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "--db" => {
                if let Some(p) = args.next() {
                    db_path = Some(PathBuf::from(p));
                }
            }
            _ => {}
        }
    }
    (smoke, db_path)
}

fn main() -> ExitCode {
    let (smoke, db_override) = parse_args();
    if smoke {
        match SpringboardCraftView::new_in_memory() {
            Ok(mut view) => {
                view.seed_demo();
                view.run_tick(true);
                eprintln!(
                    "[springboardcraft] smoke ok: {} springboards, dry-run fired={}",
                    view.springboards.len(),
                    view.last_tick.as_ref().map_or(0, |r| r.fired_count)
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("[springboardcraft] smoke failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    let db_path = db_override.unwrap_or_else(default_db_path);
    let view = match SpringboardCraftView::from_db_path(db_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[springboardcraft] open db failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1140.0, 700.0])
            .with_title("SpringboardCraft - Zero-Watt Trigger Scheduler"),
        ..Default::default()
    };

    match eframe::run_native(
        "SpringboardCraft",
        options,
        Box::new(|_cc| {
            Ok(Box::new(SpringboardCraftApp {
                view,
                show_about: false,
            }))
        }),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[springboardcraft] eframe error: {e}");
            ExitCode::FAILURE
        }
    }
}
