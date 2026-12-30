use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui::{self, Ui};

use super::widgets;
use crate::monitor::Snapshot;
use crate::sys::{delete, shell, storage};
use crate::util::{self, Job};

#[derive(Default)]
pub struct View {
    path: String,
    job: Option<(Job<storage::Report>, Arc<storage::Progress>)>,
    report: Option<storage::Report>,
    status: Option<Result<String, String>>,
    confirm: Option<Confirm>,
    deleting: Option<Deleting>,
}

/// Ожидает подтверждения: сначала считаем, что именно будет удалено.
struct Confirm {
    path: PathBuf,
    size: Option<(u64, u64)>,
    counting: Option<(Job<storage::Report>, Arc<storage::Progress>)>,
}

struct Deleting {
    path: PathBuf,
    size: u64,
    job: Job<Result<delete::Outcome, String>>,
    progress: Arc<delete::Progress>,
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

    fn ask_delete(&mut self, ctx: &egui::Context, path: PathBuf) {
        if let Err(e) = delete::check(&path) {
            self.status = Some(Err(e));
            return;
        }
        self.status = None;
        let mut confirm = Confirm { path: path.clone(), size: None, counting: None };
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => {
                let progress = Arc::new(storage::Progress::default());
                let p = progress.clone();
                confirm.counting = Some((Job::spawn(ctx, move || storage::scan(&path, &p)), progress));
            }
            Ok(m) => confirm.size = Some((m.len(), 1)),
            Err(e) => {
                self.status = Some(Err(e.to_string()));
                return;
            }
        }
        self.confirm = Some(confirm);
    }

    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(c) = &mut self.confirm else { return };
        if let Some((job, _)) = &c.counting
            && let Some(result) = job.poll()
        {
            c.size = result.map(|r| (r.total, r.files));
            c.counting = None;
        }
        let (mut start, mut close) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("delete")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("Удалить навсегда?");
            ui.strong(c.path.display().to_string());
            match c.size {
                Some((bytes, files)) => {
                    ui.label(format!("{} · файлов: {files}", util::bytes(bytes)));
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Считаю размер…");
                    });
                }
            }
            ui.colored_label(widgets::ORANGE, "Мимо корзины. Восстановить не получится.");
            ui.horizontal(|ui| {
                close = ui.button("Отмена").clicked();
                let delete = egui::Button::new(egui::RichText::new("Удалить").color(widgets::RED));
                start = ui.add_enabled(c.size.is_some(), delete).clicked();
            });
        });
        if start && let Some((size, _)) = c.size {
            let path = c.path.clone();
            let progress = Arc::new(delete::Progress::default());
            let (target, p) = (path.clone(), progress.clone());
            let job = Job::spawn(ctx, move || delete::delete(&target, &p));
            self.deleting = Some(Deleting { path, size, job, progress });
            self.confirm = None;
        } else if close || modal.should_close() {
            if let Some((_, progress)) = &c.counting {
                progress.cancel.store(true, Ordering::Relaxed);
            }
            self.confirm = None;
        }
    }

    fn finish_delete(&mut self) {
        let Some(d) = &self.deleting else { return };
        let Some(result) = d.job.poll() else { return };
        self.status = Some(match result {
            None => Err("Удаление прервалось из-за внутренней ошибки.".into()),
            Some(Err(e)) => Err(e),
            Some(Ok(out)) if out.removed => {
                // Убираем удалённое из отчёта без повторного сканирования.
                if let Some(r) = &mut self.report {
                    r.total = r.total.saturating_sub(d.size);
                    r.files = r.files.saturating_sub(out.files);
                    r.children.retain(|c| !c.path.starts_with(&d.path));
                    for c in &mut r.children {
                        if d.path.starts_with(&c.path) {
                            c.size = c.size.saturating_sub(d.size);
                        }
                    }
                    r.largest.retain(|(_, p)| !p.starts_with(&d.path));
                }
                Ok(format!("Удалено: {} (файлов: {})", d.path.display(), out.files))
            }
            Some(Ok(out)) => Err(format!(
                "{} Удалено файлов: {}, ошибок: {}. {} Отсканируйте заново.",
                if out.cancelled { "Остановлено." } else { "Удалено не всё." },
                out.files,
                out.errors,
                out.first_error.unwrap_or_default(),
            )),
        });
        self.deleting = None;
    }

    pub fn show(&mut self, ui: &mut Ui, s: &Snapshot) {
        self.finish_delete();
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
        let busy = self.job.is_some() || self.deleting.is_some();
        let mut remove: Option<PathBuf> = None;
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
        if let Some(d) = &self.deleting {
            let done = d.progress.done.load(Ordering::Relaxed);
            let total = d.progress.total.load(Ordering::Relaxed);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Удаляю {}: {done} из {total}", d.path.display()));
                if ui.button("Остановить").clicked() {
                    d.progress.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }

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
                        if ui.add_enabled(!busy, egui::Button::new("Удалить…").small()).clicked() {
                            remove = Some(c.path.clone());
                        }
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
                                if ui.add_enabled(!busy, egui::Button::new("Удалить…").small()).clicked() {
                                    remove = Some(path.clone());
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

        if let Some(path) = remove {
            self.ask_delete(ui.ctx(), path);
        }
        self.confirm_window(ui.ctx());

        if let Some(root) = next
            && !busy
        {
            self.start(ui.ctx(), root);
        }
    }
}
