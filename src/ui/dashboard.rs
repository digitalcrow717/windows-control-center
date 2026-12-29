use eframe::egui::{self, Ui};

use super::Page;
use super::widgets::{self, BLUE, GREEN};
use crate::monitor::Snapshot;
use crate::sys::diagnostics;
use crate::util;

pub fn show(ui: &mut Ui, s: &Snapshot, page: &mut Page) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.heading(format!("{}  ·  {}", s.host, s.os));
        ui.weak(format!("{}  ·  работает {}", s.cpu_brand, util::duration(s.uptime)));
        ui.add_space(10.0);

        ui.columns(2, |c| {
            c[0].strong(format!("Процессор: {:.0}%", s.cpu));
            widgets::graph(&mut c[0], &s.history.cpu, 100.0, 110.0, BLUE);
            let ram = util::percent(s.mem_used, s.mem_total);
            c[1].strong(format!(
                "Память: {} из {} ({ram:.0}%)",
                util::bytes(s.mem_used),
                util::bytes(s.mem_total)
            ));
            widgets::graph(&mut c[1], &s.history.ram, 100.0, 110.0, GREEN);
        });

        ui.add_space(10.0);
        ui.strong("Диски");
        for d in &s.disks {
            let used = util::percent(d.total.saturating_sub(d.free), d.total);
            widgets::bar(
                ui,
                used,
                format!("{}  свободно {} из {}", d.mount, util::bytes(d.free), util::bytes(d.total)),
            );
        }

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
