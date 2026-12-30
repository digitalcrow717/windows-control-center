use std::collections::VecDeque;
use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Pos2, Sense, Shape, Stroke, Ui};

use crate::monitor::HISTORY;
use crate::sys::diagnostics::{Finding, Level};

pub const BLUE: Color32 = Color32::from_rgb(143, 193, 222);
pub const GREEN: Color32 = Color32::from_rgb(147, 207, 170);
pub const ORANGE: Color32 = Color32::from_rgb(217, 173, 120);
pub const RED: Color32 = Color32::from_rgb(222, 134, 140);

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
            .fill(load_color(percent).gamma_multiply(0.5))
            .text(text),
    );
}

/// Простой график истории. `max` — верх шкалы.
pub fn graph(ui: &mut Ui, data: &VecDeque<f32>, max: f32, height: f32, color: Color32) {
    let size = egui::vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, ui.visuals().extreme_bg_color);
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
    // Мягкая заливка под линией.
    if let (Some(first), Some(_)) = (points.first(), points.get(1)) {
        let mut area = egui::Mesh::default();
        let fill = color.gamma_multiply(0.22);
        let mut previous = *first;
        for &point in points.iter().skip(1) {
            let start = area.vertices.len() as u32;
            area.colored_vertex(previous, fill);
            area.colored_vertex(point, fill);
            area.colored_vertex(Pos2::new(point.x, rect.bottom()), Color32::TRANSPARENT);
            area.colored_vertex(Pos2::new(previous.x, rect.bottom()), Color32::TRANSPARENT);
            area.add_triangle(start, start + 1, start + 2);
            area.add_triangle(start, start + 2, start + 3);
            previous = point;
        }
        painter.add(Shape::mesh(area));
    }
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

/// Переключатель в духе iOS. Для программ чтения с экрана это флажок с подписью `label`.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(40.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let (enabled, state) = (ui.is_enabled(), *on);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, state, label)
    });
    let t = ui.ctx().animate_bool(response.id, *on);
    let track = if *on { Color32::from_rgb(63, 143, 95) } else { Color32::from_white_alpha(40) };
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, track);
    if response.has_focus() {
        painter.rect_stroke(rect, 12.0, ui.visuals().selection.stroke, egui::StrokeKind::Outside);
    }
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    painter.circle_filled(Pos2::new(x, rect.center().y), 10.0, Color32::from_rgb(240, 241, 245));
    response
}

/// Кольцевой индикатор с процентом в центре.
pub fn ring(ui: &mut Ui, percent: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(68.0, 68.0), Sense::hover());
    let painter = ui.painter();
    let (center, radius) = (rect.center(), 29.0);
    painter.circle_stroke(center, radius, Stroke::new(8.0, Color32::from_white_alpha(28)));
    let part = (percent / 100.0).clamp(0.0, 1.0);
    let steps = (part * 64.0).ceil() as usize;
    if steps > 0 {
        let arc = (0..=steps)
            .map(|i| {
                let angle = TAU * (part * i as f32 / steps as f32) - TAU / 4.0;
                center + radius * egui::vec2(angle.cos(), angle.sin())
            })
            .collect();
        painter.add(Shape::line(arc, Stroke::new(8.0, color)));
    }
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        format!("{percent:.0}%"),
        egui::FontId::proportional(15.0),
        ui.visuals().text_color(),
    );
}

/// Цветной квадрат с первой буквой вместо значка программы.
pub fn tile(ui: &mut Ui, name: &str, size: f32) {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(98, 105, 164),
        Color32::from_rgb(72, 122, 156),
        Color32::from_rgb(103, 130, 78),
        Color32::from_rgb(170, 115, 72),
        Color32::from_rgb(122, 100, 154),
        Color32::from_rgb(91, 98, 116),
    ];
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let hash = name.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
    let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    ui.painter().rect_filled(rect, size * 0.28, COLORS[hash % COLORS.len()]);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        egui::FontId::proportional(size * 0.5),
        Color32::WHITE,
    );
}
