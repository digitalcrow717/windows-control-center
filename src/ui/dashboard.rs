use std::collections::VecDeque;

use eframe::egui::{self, Color32, Ui};

use super::Page;
use super::theme;
use super::widgets::{self, BLUE, GREEN};
use crate::monitor::Snapshot;
use crate::sys::diagnostics;
use crate::util;

pub fn show(ui: &mut Ui, s: &Snapshot, page: &mut Page) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        // Отступ, чтобы карточки не заезжали под полосу прокрутки.
        ui.set_max_width(ui.available_width() - 12.0);
        ui.heading("Обзор");
        ui.weak(format!("{}  ·  {}  ·  работает {}", s.host, s.os, util::duration(s.uptime)));
        ui.weak(&s.cpu_brand);
        ui.add_space(8.0);

        let ram = util::percent(s.mem_used, s.mem_total);
        // Системный диск: C:, а если такого нет, то первый в списке.
        let disk = s.disks.iter().find(|d| d.mount.starts_with("C:")).or_else(|| s.disks.first());
        ui.columns(3, |c| {
            gauge(&mut c[0], s.cpu, BLUE, "Процессор", format!("{:.0}%", s.cpu), format!("{} потоков", s.cores.len()));
            gauge(&mut c[1], ram, GREEN, "Память", util::bytes(s.mem_used), format!("из {}", util::bytes(s.mem_total)));
            if let Some(d) = disk {
                let used = util::percent(d.total.saturating_sub(d.free), d.total);
                let title = format!("Диск {}", d.mount);
                let total = format!("свободно из {}", util::bytes(d.total));
                gauge(&mut c[2], used, widgets::load_color(used), &title, util::bytes(d.free), total);
            }
        });

        ui.add_space(6.0);
        ui.columns(2, |c| {
            chart(&mut c[0], "Нагрузка CPU", &s.history.cpu, BLUE);
            chart(&mut c[1], "Использование памяти", &s.history.ram, GREEN);
        });

        ui.add_space(6.0);
        theme::glass().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong("Диски");
            for d in &s.disks {
                let used = util::percent(d.total.saturating_sub(d.free), d.total);
                widgets::bar(
                    ui,
                    used,
                    format!("{}  свободно {} из {}", d.mount, util::bytes(d.free), util::bytes(d.total)),
                );
            }
        });

        ui.add_space(10.0);
        let rx: f64 = s.nets.iter().map(|n| n.rx_per_sec).sum();
        let tx: f64 = s.nets.iter().map(|n| n.tx_per_sec).sum();
        ui.label(format!(
            "Сеть: ↓ {}/с   ↑ {}/с   ·   процессов: {}",
            util::bytes(rx as u64),
            util::bytes(tx as u64),
            s.procs.len()
        ));

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.strong("Состояние");
            if ui.button("Полная диагностика").clicked() {
                *page = Page::Diagnostics;
            }
        });
        widgets::findings(ui, &diagnostics::quick(s));
    });
}

fn gauge(ui: &mut Ui, percent: f32, color: Color32, title: &str, value: String, note: String) {
    theme::glass().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            widgets::ring(ui, percent, color);
            ui.vertical(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(title).small().weak()).truncate());
                ui.add(egui::Label::new(egui::RichText::new(value).size(20.0).strong()).truncate());
                ui.add(egui::Label::new(egui::RichText::new(note).small().weak()).truncate());
            });
        });
    });
}

fn chart(ui: &mut Ui, title: &str, data: &VecDeque<f32>, color: Color32) {
    theme::glass().show(ui, |ui| {
        ui.strong(title);
        widgets::graph(ui, data, 100.0, 100.0, color);
    });
}
