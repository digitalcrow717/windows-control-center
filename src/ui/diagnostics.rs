use std::sync::Arc;

use eframe::egui::{self, Ui};

use super::widgets;
use crate::monitor::Snapshot;
use crate::sys::diagnostics::{self, Finding};
use crate::util::Job;

#[derive(Default)]
pub struct View {
    job: Option<Job<Vec<Finding>>>,
    results: Option<Vec<Finding>>,
}

impl View {
    pub fn show(&mut self, ui: &mut Ui, s: &Arc<Snapshot>) {
        if let Some(job) = &self.job
            && let Some(result) = job.poll()
        {
            self.results = result;
            self.job = None;
        }
        ui.heading("Диагностика");
        ui.weak("Проверка ничего не меняет. Для теста интернета идёт подключение к 1.1.1.1 и DNS-запрос www.microsoft.com.");
        ui.horizontal(|ui| {
            let idle = self.job.is_none();
            if ui.add_enabled(idle, egui::Button::new("Запустить проверку")).clicked() {
                let snapshot = s.clone();
                self.job = Some(Job::spawn(ui.ctx(), move || diagnostics::full(&snapshot)));
            }
            if !idle {
                ui.spinner();
            }
            if let Some(list) = &self.results
                && ui.button("Копировать отчёт").clicked()
            {
                let report: String = list
                    .iter()
                    .map(|f| format!("[{:?}] {} — {}\n", f.level, f.title, f.detail))
                    .collect();
                ui.ctx().copy_text(report);
            }
        });
        ui.separator();
        if let Some(list) = &self.results {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                widgets::findings(ui, list);
            });
        }
    }
}
