//! Кэш значков программ. Если значка нет, рисуется квадрат с буквой.

use std::collections::HashMap;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Ui};

use super::widgets;
use crate::sys::icon;

/// Сколько значков читать за один кадр, чтобы интерфейс не подвисал.
const PER_FRAME: usize = 6;

#[derive(Default)]
pub struct Cache {
    textures: HashMap<String, Option<TextureHandle>>,
    frame: u64,
    loaded: usize,
}

impl Cache {
    fn texture(&mut self, ctx: &egui::Context, path: &str) -> Option<&TextureHandle> {
        if !self.textures.contains_key(path) {
            let frame = ctx.cumulative_pass_nr();
            if frame != self.frame {
                (self.frame, self.loaded) = (frame, 0);
            }
            if self.loaded >= PER_FRAME {
                ctx.request_repaint();
                return None;
            }
            self.loaded += 1;
            let texture = icon::load(path).map(|i| {
                let image = ColorImage::from_rgba_unmultiplied(i.size, &i.rgba);
                ctx.load_texture(path, image, TextureOptions::LINEAR)
            });
            self.textures.insert(path.to_string(), texture);
        }
        self.textures.get(path)?.as_ref()
    }

    pub fn show(&mut self, ui: &mut Ui, path: Option<&str>, name: &str, size: f32) {
        let ctx = ui.ctx().clone();
        match path.filter(|p| !p.is_empty()).and_then(|p| self.texture(&ctx, p)) {
            Some(t) => {
                ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(size, size)));
            }
            None => widgets::tile(ui, name, size),
        }
    }
}
