mod app_icons;
mod dashboard;
mod diagnostics;
mod icons;
mod network;
mod performance;
mod processes;
mod startup;
mod storage;
mod theme;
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

/// Разделы бокового меню по группам.
const GROUPS: [(&str, &[(Page, &str)]); 3] = [
    (
        "Обзор",
        &[(Page::Dashboard, "Dashboard"), (Page::Processes, "Processes"), (Page::Performance, "Performance")],
    ),
    (
        "Система",
        &[
            (Page::Startup, "Startup"),
            (Page::Storage, "Storage"),
            (Page::Network, "Network"),
            (Page::Tweaks, "Tweaks"),
        ],
    ),
    ("Помощь", &[(Page::Diagnostics, "Diagnostics")]),
];

fn nav_item(ui: &mut egui::Ui, page: Page, title: &str, selected: bool) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, title)
    });
    let fill = if selected {
        egui::Color32::from_white_alpha(40)
    } else if response.hovered() || response.has_focus() {
        egui::Color32::from_white_alpha(18)
    } else {
        egui::Color32::TRANSPARENT
    };
    let color = ui.visuals().text_color();
    ui.painter().rect_filled(rect, 9.0, fill);
    let icon = egui::Rect::from_center_size(rect.left_center() + egui::vec2(18.0, 0.0), egui::vec2(16.0, 16.0));
    icons::paint(ui.painter(), icon, page, color);
    ui.painter().text(
        rect.left_center() + egui::vec2(36.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    response
}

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
        theme::apply(&cc.egui_ctx);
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

        theme::background(ui, ui.max_rect());

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(186.0)
            .show_separator_line(false)
            .frame(theme::glass().outer_margin(egui::Margin { left: 10, top: 10, bottom: 10, right: 0 }))
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.heading("Control Center");
                for (group, pages) in GROUPS {
                    ui.add_space(10.0);
                    ui.weak(egui::RichText::new(group).small().strong());
                    for &(page, title) in pages {
                        if nav_item(ui, page, title, self.page == page).clicked() {
                            self.page = page;
                        }
                    }
                }
                // Растягиваем стеклянную панель на всю высоту окна.
                ui.set_min_height(ui.available_height());
                ui.add_space(12.0);
                if s.ready {
                    ui.small(format!("CPU {:.0}%", s.cpu));
                    ui.small(format!(
                        "RAM {:.0}%",
                        crate::util::percent(s.mem_used, s.mem_total)
                    ));
                }
            });

        let content = egui::Frame::new().inner_margin(egui::Margin::same(10));
        egui::CentralPanel::default().frame(content).show(ui, |ui| {
            theme::glass().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                if s.ready {
                    self.page(ui, &s);
                } else if let Some(e) = &s.error {
                    ui.colored_label(widgets::RED, format!("Не удалось получить данные системы: {e}"));
                } else {
                    ui.centered_and_justified(|ui| ui.spinner());
                }
            });
        });
    }
}
