use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui::{self, Ui};

use super::widgets;
use crate::monitor::Snapshot;
use crate::sys::{shell, storage};
use crate::util::{self, Job};

#[derive(Default)]
pub struct View {
    path: String,
    job: Option<(Job<storage::Report>, Arc<storage::Progress>)>,
    report: Option<storage::Report>,
    status: Option<Result<String, String>>,
}

impl View {
    fn start(&mut self, ctx: &egui::Context, root: PathBuf) {
        if !root.is_dir() {
            self.status = Some(Err(format!("Папка не найдена: {}", root.display())));
            return;
        }
        self.status = None;
        self.path = root.display().to_string();
        let progress = Arc::new(storage::Progress::default());
        let p = progress.clone();
        self.job = Some((Job::spawn(ctx, move || storage::scan(&root, &p)), progress));
    }

    pub fn show(&mut self, ui: &mut Ui, s: &Snapshot) {
        if let Some((job, _)) = &self.job
            && let Some(result) = job.poll()
        {
            self.report = result;
            self.job = None;
        }
        if self.path.is_empty() {
            let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
            self.path = home.map(|h| h.to_string_lossy().into_owned()).unwrap_or_default();
        }

        let mut next: Option<PathBuf> = None;
        let busy = self.job.is_some();
        ui.heading("Анализ дисков");
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(360.0));
            if ui.add_enabled(!busy, egui::Button::new("Сканировать")).clicked() {
                next = Some(PathBuf::from(self.path.trim()));
            }
            for d in &s.disks {
                if ui.add_enabled(!busy, egui::Button::new(&d.mount)).clicked() {
                    next = Some(PathBuf::from(&d.mount));
                }
            }
        });
        widgets::status(ui, &self.status);

        if let Some((_, progress)) = &self.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Файлов: {} · {}",
                    progress.files.load(Ordering::Relaxed),
                    util::bytes(progress.bytes.load(Ordering::Relaxed))
                ));
                if ui.button("Остановить").clicked() {
                    progress.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else if let Some(r) = &self.report {
            let mut reveal = None;
            ui.label(format!(
                "{} — {} в {} файлах{}{}",
                r.root.display(),
                util::bytes(r.total),
                r.files,
                if r.errors > 0 { format!(" · недоступно объектов: {}", r.errors) } else { String::new() },
                if r.cancelled { " · остановлено, данные неполные" } else { "" },
            ));
            if let Some(parent) = r.root.parent()
                && ui.button("⬆ Выше").clicked()
            {
                next = Some(parent.to_path_buf());
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.strong("Содержимое (по размеру)");
                for c in r.children.iter().take(100) {
                    let name = c.path.file_name().unwrap_or_default().to_string_lossy();
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new(util::percent(c.size, r.total) / 100.0)
                                .desired_width(160.0)
                                .text(util::bytes(c.size)),
                        );
                        if c.is_dir {
                            if ui.link(format!("{name}/")).clicked() {
                                next = Some(c.path.clone());
                            }
                        } else {
                            ui.label(name.as_ref());
                        }
                    });
                }
                ui.add_space(8.0);
                ui.collapsing("Самые большие файлы", |ui| {
                    for (i, (size, path)) in r.largest.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                if ui.small_button("Показать").clicked() {
                                    reveal = Some(path.clone());
                                }
                                ui.strong(util::bytes(*size));
                                ui.add(egui::Label::new(path.display().to_string()).truncate());
                            });
                        });
                    }
                });
                ui.collapsing("По типам файлов", |ui| {
                    for (ext, size) in &r.extensions {
                        ui.label(format!("{ext}: {}", util::bytes(*size)));
                    }
                });
            });
            if let Some(path) = reveal
                && let Err(e) = shell::reveal(&path)
            {
                self.status = Some(Err(e));
            }
        }

        if let Some(root) = next
            && !busy
        {
            self.start(ui.ctx(), root);
        }
    }
}
