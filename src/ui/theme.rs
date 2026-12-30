//! Спокойный «стеклянный» стиль: приглушённый градиент, тихие панели, мягкий текст.
//! Настоящего размытия нет: стекло имитируется прозрачностью и светлой кромкой.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Frame, Margin, Mesh, Pos2, Rect, Shape, Stroke, TextStyle,
    Theme, Ui,
};

pub const ACCENT: Color32 = Color32::from_rgb(58, 111, 181);
/// Основной текст: не чисто белый, чтобы не уставали глаза.
const TEXT: Color32 = Color32::from_rgb(236, 237, 243);

fn white(alpha: u8) -> Color32 {
    Color32::from_white_alpha(alpha)
}

/// Настраивает цвета и формы всех виджетов.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        for (text_style, size) in [
            (TextStyle::Heading, 22.0),
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 12.0),
        ] {
            style.text_styles.insert(text_style, FontId::proportional(size));
        }

        let v = &mut style.visuals;
        let radius = CornerRadius::same(10);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = radius;
        }
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, white(24));
        v.widgets.inactive.fg_stroke.color = TEXT;
        v.widgets.inactive.bg_fill = white(30);
        v.widgets.inactive.weak_bg_fill = white(24);
        v.widgets.hovered.bg_fill = white(44);
        v.widgets.hovered.weak_bg_fill = white(38);
        v.widgets.active.bg_fill = white(58);
        v.widgets.active.weak_bg_fill = white(52);

        v.weak_text_color = Some(Color32::from_rgb(174, 176, 190));
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = Color32::from_rgb(170, 205, 240);
        v.extreme_bg_color = Color32::from_black_alpha(70);
        v.faint_bg_color = white(10);
        // Модальные окна должны читаться поверх любого участка фона.
        v.window_fill = Color32::from_rgb(38, 40, 56);
        v.window_stroke = Stroke::new(1.0, white(30));
        v.window_corner_radius = CornerRadius::same(16);
    });
}

/// Стеклянная панель.
pub fn glass() -> Frame {
    Frame::new()
        .fill(white(14))
        .stroke(Stroke::new(1.0, white(22)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
}

/// Мягкое цветное пятно: плотное в центре, прозрачное по краю.
fn glow(center: Pos2, radius: f32, color: Color32) -> Shape {
    const SEGMENTS: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for i in 0..SEGMENTS {
        let angle = TAU * i as f32 / SEGMENTS as f32;
        mesh.colored_vertex(center + radius * egui::vec2(angle.cos(), angle.sin()), Color32::TRANSPARENT);
    }
    for i in 0..SEGMENTS {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % SEGMENTS);
    }
    Shape::mesh(mesh)
}

/// Фон окна. Вызывать до панелей, чтобы они рисовались поверх.
pub fn background(ui: &Ui, rect: Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(27, 29, 43));
    let size = rect.width().max(rect.height());
    let at = |x: f32, y: f32| rect.min + egui::vec2(rect.width() * x, rect.height() * y);
    painter.add(glow(at(0.0, 0.0), size * 0.65, Color32::from_rgba_unmultiplied(44, 74, 114, 230)));
    painter.add(glow(at(1.0, 0.0), size * 0.60, Color32::from_rgba_unmultiplied(75, 58, 107, 230)));
    painter.add(glow(at(0.9, 1.0), size * 0.60, Color32::from_rgba_unmultiplied(99, 56, 79, 220)));
}
