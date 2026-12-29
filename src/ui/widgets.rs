use std::collections::VecDeque;

use eframe::egui::{self, Color32, Pos2, Sense, Shape, Stroke, Ui};

use crate::monitor::HISTORY;
use crate::sys::diagnostics::{Finding, Level};

pub const BLUE: Color32 = Color32::from_rgb(70, 140, 230);
pub const GREEN: Color32 = Color32::from_rgb(80, 180, 110);
pub const ORANGE: Color32 = Color32::from_rgb(225, 150, 50);
pub const RED: Color32 = Color32::from_rgb(215, 80, 75);

pub fn load_color(percent: f32) -> Color32 {
    match percent {
        p if p >= 90.0 => RED,
        p if p >= 75.0 => ORANGE,
        _ => BLUE,
    }
}

pub fn bar(ui: &mut Ui, percent: f32, text: String) {
    ui.add(
        egui::ProgressBar::new(percent / 100.0)
            .fill(load_color(percent).gamma_multiply(0.7))
            .text(text),
    );
}

/// Простой график истории. `max` — верх шкалы.
pub fn graph(ui: &mut Ui, data: &VecDeque<f32>, max: f32, height: f32, color: Color32) {
    let size = egui::vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
    let grid = Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.25));
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.hline(rect.x_range(), y, grid);
    }
    let step = rect.width() / (HISTORY - 1) as f32;
    let points: Vec<Pos2> = data
        .iter()
        .rev()
        .enumerate()
        .map(|(age, v)| {
            let x = rect.right() - age as f32 * step;
            let y = rect.bottom() - (v / max.max(1.0)).clamp(0.0, 1.0) * (rect.height() - 2.0) - 1.0;
            Pos2::new(x, y)
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(1.8, color)));
}

pub fn findings(ui: &mut Ui, list: &[Finding]) {
    for f in list {
        let (mark, color) = match f.level {
            Level::Problem => ("ПРОБЛЕМА", RED),
            Level::Warning => ("ВНИМАНИЕ", ORANGE),
            Level::Ok => ("OK", GREEN),
            Level::Info => ("ИНФО", BLUE),
        };
        ui.horizontal_wrapped(|ui| {
            ui.add_sized([80.0, 18.0], egui::Label::new(egui::RichText::new(mark).color(color).strong()));
            ui.label(&f.title);
            ui.weak(&f.detail);
        });
    }
}

/// Сообщение о результате последнего действия.
pub fn status(ui: &mut Ui, status: &Option<Result<String, String>>) {
    match status {
        Some(Ok(m)) => {
            ui.colored_label(GREEN, m);
        }
        Some(Err(m)) => {
            ui.colored_label(RED, m);
        }
        None => {}
    }
}
