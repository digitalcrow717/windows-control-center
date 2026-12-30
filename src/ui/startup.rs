use eframe::egui::{self, Ui};

use super::app_icons;
use super::theme;
use super::widgets;
use crate::sys::icon;
use crate::sys::startup::{self, Entry};

#[derive(Default)]
pub struct View {
    entries: Option<Result<Vec<Entry>, String>>,
    status: Option<Result<String, String>>,
    icons: app_icons::Cache,
}

impl View {
    pub fn show(&mut self, ui: &mut Ui) {
        let entries = self.entries.get_or_insert_with(startup::list);
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.heading("Автозагрузка");
            reload = ui.button("Обновить").clicked();
            if ui.button("Параметры Windows").clicked()
                && let Err(e) = crate::sys::shell::open_uri("ms-settings:startupapps")
            {
                self.status = Some(Err(e));
            }
        });
        ui.weak("Отключение обратимо: запись не удаляется. «Все» — нужны права администратора. Службы и планировщик задач здесь не показаны.");
        widgets::status(ui, &self.status);

        let mut change = None;
        match entries {
            Err(e) => {
                ui.colored_label(widgets::ORANGE, e.as_str());
            }
            Ok(list) if list.is_empty() => {
                ui.label("Записей нет.");
            }
            Ok(list) => {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    theme::glass().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (i, e) in list.iter().enumerate() {
                            ui.push_id(i, |ui| {
                                if i > 0 {
                                    ui.separator();
                                }
                                ui.horizontal(|ui| {
                                    let mut enabled = e.enabled;
                                    let label = format!("Автозапуск: {}", e.name);
                                    if widgets::switch(ui, &mut enabled, &label).changed() {
                                        change = Some((e.clone(), enabled));
                                    }
                                    let path = icon::command_path(&e.command);
                                    self.icons.show(ui, path.as_deref(), &e.name, 32.0);
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.strong(&e.name);
                                            ui.weak(e.source.label());
                                            if e.source.needs_admin() {
                                                ui.weak("· админ");
                                            }
                                        });
                                        let command = egui::RichText::new(&e.command).small().weak();
                                        ui.add(egui::Label::new(command).truncate());
                                    });
                                });
                            });
                        }
                    });
                });
            }
        }
        if let Some((entry, enabled)) = change {
            let word = if enabled { "включён" } else { "отключён" };
            self.status = Some(
                startup::set_enabled(&entry, enabled).map(|()| format!("{}: {word}", entry.name)),
            );
            reload = true;
        }
        if reload {
            self.entries = None;
            ui.ctx().request_repaint();
        }
    }
}
