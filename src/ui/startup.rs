use eframe::egui::{self, Ui};

use super::widgets;
use crate::sys::startup::{self, Entry};

#[derive(Default)]
pub struct View {
    entries: Option<Result<Vec<Entry>, String>>,
    status: Option<Result<String, String>>,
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
                    for (i, e) in list.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                let mut enabled = e.enabled;
                                if ui.checkbox(&mut enabled, "").changed() {
                                    change = Some((e.clone(), enabled));
                                }
                                ui.strong(&e.name);
                                ui.weak(e.source.label());
                                if e.source.needs_admin() {
                                    ui.weak("· админ");
                                }
                            });
                            ui.add(egui::Label::new(egui::RichText::new(&e.command).small().weak()).truncate());
                            ui.separator();
                        });
                    }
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
