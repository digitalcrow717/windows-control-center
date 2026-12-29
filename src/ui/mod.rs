mod dashboard;
mod diagnostics;
mod network;
mod performance;
mod processes;
mod startup;
mod storage;
mod tweaks;
mod widgets;

use std::sync::Arc;

use eframe::egui;

use crate::monitor::{self, Shared, Snapshot};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Processes,
    Performance,
    Startup,
    Storage,
    Network,
    Tweaks,
    Diagnostics,
}

const PAGES: [(Page, &str); 8] = [
    (Page::Dashboard, "Dashboard"),
    (Page::Processes, "Processes"),
    (Page::Performance, "Performance"),
    (Page::Startup, "Startup"),
    (Page::Storage, "Storage"),
    (Page::Network, "Network"),
    (Page::Tweaks, "Tweaks"),
    (Page::Diagnostics, "Diagnostics"),
];

pub struct App {
    shared: Shared,
    page: Page,
    processes: processes::View,
    startup: startup::View,
    storage: storage::View,
    network: network::View,
    tweaks: tweaks::View,
    diagnostics: diagnostics::View,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            shared: monitor::start(cc.egui_ctx.clone()),
            page: Page::Dashboard,
            processes: Default::default(),
            startup: Default::default(),
            storage: Default::default(),
            network: Default::default(),
            tweaks: Default::default(),
            diagnostics: Default::default(),
        }
    }

    fn page(&mut self, ui: &mut egui::Ui, s: &Arc<Snapshot>) {
        match self.page {
            Page::Dashboard => dashboard::show(ui, s, &mut self.page),
            Page::Processes => self.processes.show(ui, s),
            Page::Performance => performance::show(ui, s),
            Page::Startup => self.startup.show(ui),
            Page::Storage => self.storage.show(ui, s),
            Page::Network => self.network.show(ui, s),
            Page::Tweaks => self.tweaks.show(ui),
            Page::Diagnostics => self.diagnostics.show(ui, s),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let s = monitor::latest(&self.shared);

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(170.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("Control Center");
                ui.separator();
                for (page, title) in PAGES {
                    let button = egui::Button::selectable(self.page == page, title)
                        .min_size(egui::vec2(ui.available_width(), 30.0));
                    if ui.add(button).clicked() {
                        self.page = page;
                    }
                }
                ui.add_space(12.0);
                if s.ready {
                    ui.small(format!("CPU {:.0}%", s.cpu));
                    ui.small(format!(
                        "RAM {:.0}%",
                        crate::util::percent(s.mem_used, s.mem_total)
                    ));
                }
            });

        egui::CentralPanel::default().show(ui, |ui| {
            if s.ready {
                self.page(ui, &s);
            } else if let Some(e) = &s.error {
                ui.colored_label(widgets::RED, format!("Не удалось получить данные системы: {e}"));
            } else {
                ui.centered_and_justified(|ui| ui.spinner());
            }
        });
    }
}
