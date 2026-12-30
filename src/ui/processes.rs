use std::cmp::Ordering;

use eframe::egui::{self, Ui};
use egui_extras::{Column, TableBuilder};

use super::app_icons;
use super::widgets;
use crate::monitor::{ProcRow, Snapshot};
use crate::sys::process;
use crate::util;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Sort {
    Name,
    Pid,
    #[default]
    Cpu,
    Memory,
    Disk,
}

#[derive(Default)]
pub struct View {
    filter: String,
    sort: Sort,
    reverse: bool,
    selected: Option<(u32, u64)>,
    confirm: Option<ProcRow>,
    status: Option<Result<String, String>>,
    icons: app_icons::Cache,
}

fn compare(sort: Sort, a: &ProcRow, b: &ProcRow) -> Ordering {
    match sort {
        Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        Sort::Pid => a.pid.cmp(&b.pid),
        // Числовые столбцы: сначала самые прожорливые.
        Sort::Cpu => b.cpu.total_cmp(&a.cpu),
        Sort::Memory => b.memory.cmp(&a.memory),
        Sort::Disk => b.disk_per_sec.total_cmp(&a.disk_per_sec),
    }
}

impl View {
    pub fn show(&mut self, ui: &mut Ui, s: &Snapshot) {
        let needle = self.filter.to_lowercase();
        let mut rows: Vec<&ProcRow> = s
            .procs
            .iter()
            .filter(|p| {
                needle.is_empty()
                    || p.name.to_lowercase().contains(&needle)
                    || p.pid.to_string() == needle
            })
            .collect();
        rows.sort_by(|a, b| {
            let o = compare(self.sort, a, b).then(a.pid.cmp(&b.pid));
            if self.reverse { o.reverse() } else { o }
        });
        let selected = self
            .selected
            .and_then(|id| s.procs.iter().find(|p| (p.pid, p.start_time) == id));

        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Имя или PID"));
            ui.label(format!("{} из {}", rows.len(), s.procs.len()));
            let can_kill = selected.is_some_and(|p| !process::is_protected(p.pid, &p.name));
            if ui.add_enabled(can_kill, egui::Button::new("Завершить процесс")).clicked() {
                self.confirm = selected.cloned();
            }
            let has_path = selected.is_some_and(|p| !p.exe.is_empty());
            if ui.add_enabled(has_path, egui::Button::new("Показать файл")).clicked()
                && let Some(p) = selected
                && let Err(e) = crate::sys::shell::reveal(std::path::Path::new(&p.exe))
            {
                self.status = Some(Err(e));
            }
        });
        widgets::status(ui, &self.status);
        ui.weak(selected.map(|p| p.exe.as_str()).unwrap_or(" "));

        let mut clicked_sort = None;
        TableBuilder::new(ui)
            .striped(true)
            .sense(egui::Sense::click())
            .column(Column::remainder().at_least(200.0).clip(true))
            .column(Column::exact(70.0))
            .column(Column::exact(80.0))
            .column(Column::exact(100.0))
            .column(Column::exact(110.0))
            .header(22.0, |mut header| {
                for (sort, title) in [
                    (Sort::Name, "Процесс"),
                    (Sort::Pid, "PID"),
                    (Sort::Cpu, "CPU"),
                    (Sort::Memory, "Память"),
                    (Sort::Disk, "Диск/с"),
                ] {
                    header.col(|ui| {
                        if ui.selectable_label(self.sort == sort, title).clicked() {
                            clicked_sort = Some(sort);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, rows.len(), |mut row| {
                    let p = rows[row.index()];
                    row.set_selected(self.selected == Some((p.pid, p.start_time)));
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            self.icons.show(ui, Some(&p.exe), &p.name, 18.0);
                            ui.add(egui::Label::new(&p.name).selectable(false));
                        });
                    });
                    for text in [
                        p.pid.to_string(),
                        format!("{:.1}%", p.cpu),
                        util::bytes(p.memory),
                        util::bytes(p.disk_per_sec as u64),
                    ] {
                        row.col(|ui| {
                            ui.add(egui::Label::new(text).selectable(false));
                        });
                    }
                    if row.response().clicked() {
                        self.selected = Some((p.pid, p.start_time));
                        self.status = None;
                    }
                });
            });
        if let Some(sort) = clicked_sort {
            self.reverse = self.sort == sort && !self.reverse;
            self.sort = sort;
        }

        if let Some(p) = self.confirm.clone() {
            egui::Modal::new(egui::Id::unique("kill")).show(ui.ctx(), |ui| {
                ui.heading("Завершить процесс?");
                ui.label(format!("{} (PID {})", p.name, p.pid));
                ui.label("Несохранённые данные в нём будут потеряны.");
                ui.horizontal(|ui| {
                    if ui.button("Завершить").clicked() {
                        self.status = Some(
                            process::kill(p.pid, p.start_time)
                                .map(|()| format!("{} завершён", p.name)),
                        );
                        self.confirm = None;
                    }
                    if ui.button("Отмена").clicked() {
                        self.confirm = None;
                    }
                });
            });
        }
    }
}
