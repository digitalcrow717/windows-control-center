use eframe::egui::{self, Ui};

use super::widgets::{self, BLUE, GREEN, ORANGE};
use crate::monitor::Snapshot;
use crate::util;

pub fn show(ui: &mut Ui, s: &Snapshot) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.heading("Процессор");
        ui.label(format!("{} · {} потоков · {:.0}%", s.cpu_brand, s.cores.len(), s.cpu));
        widgets::graph(ui, &s.history.cpu, 100.0, 120.0, BLUE);
        egui::Grid::new("cores").num_columns(4).show(ui, |ui| {
            for (i, usage) in s.cores.iter().enumerate() {
                ui.add(
                    egui::ProgressBar::new(usage / 100.0)
                        .desired_width(200.0)
                        .fill(widgets::load_color(*usage).gamma_multiply(0.7))
                        .text(format!("#{i}  {usage:.0}%")),
                );
                if i % 4 == 3 {
                    ui.end_row();
                }
            }
        });

        ui.separator();
        ui.heading("Память");
        widgets::graph(ui, &s.history.ram, 100.0, 90.0, GREEN);
        widgets::bar(
            ui,
            util::percent(s.mem_used, s.mem_total),
            format!("RAM: {} / {}", util::bytes(s.mem_used), util::bytes(s.mem_total)),
        );
        widgets::bar(
            ui,
            util::percent(s.swap_used, s.swap_total),
            format!("Файл подкачки: {} / {}", util::bytes(s.swap_used), util::bytes(s.swap_total)),
        );

        ui.separator();
        ui.heading("Диски");
        egui::Grid::new("disk_io").striped(true).show(ui, |ui| {
            for h in ["Том", "Тип", "ФС", "Чтение/с", "Запись/с"] {
                ui.strong(h);
            }
            ui.end_row();
            for d in &s.disks {
                ui.label(format!("{} {}", d.mount, d.name));
                ui.label(&d.kind);
                ui.label(&d.fs);
                ui.label(util::bytes(d.read_per_sec as u64));
                ui.label(util::bytes(d.write_per_sec as u64));
                ui.end_row();
            }
        });

        ui.separator();
        ui.heading("Сеть");
        for (title, data, color) in [("Приём", &s.history.rx, BLUE), ("Отдача", &s.history.tx, ORANGE)] {
            let max = data.iter().copied().fold(1024.0, f32::max);
            let now = data.back().copied().unwrap_or(0.0);
            ui.label(format!(
                "{title}: {}/с (пик на графике {}/с)",
                util::bytes(now as u64),
                util::bytes(max as u64)
            ));
            widgets::graph(ui, data, max, 60.0, color);
        }

        ui.separator();
        ui.heading("Видеокарта");
        if s.gpus.is_empty() {
            ui.weak("Система не отдаёт данные о GPU.");
        }
        for g in &s.gpus {
            let usage = g.usage.map_or("н/д".into(), |u| format!("{u:.0}%"));
            let memory = match (g.used, g.total) {
                (Some(u), Some(t)) => format!("{} / {}", util::bytes(u), util::bytes(t)),
                (None, Some(t)) => util::bytes(t),
                _ => "н/д".into(),
            };
            ui.label(format!("{}: загрузка {usage}, видеопамять {memory}", g.name));
        }

        ui.separator();
        ui.heading("Температуры");
        if s.temps.is_empty() {
            ui.weak("Датчики недоступны. В Windows обычно нужны права администратора, и не все платы их отдают.");
        }
        for (name, t) in &s.temps {
            ui.label(format!("{name}: {t:.0} °C"));
        }
    });
}
