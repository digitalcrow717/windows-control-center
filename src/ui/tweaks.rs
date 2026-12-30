use eframe::egui::Ui;

use super::widgets;
use crate::sys::{shell, tweaks};

struct State {
    on: Result<bool, String>,
    can_restore: bool,
}

#[derive(Default)]
pub struct View {
    states: Option<Vec<State>>,
    status: Option<Result<String, String>>,
}

fn load() -> Vec<State> {
    tweaks::TWEAKS
        .iter()
        .map(|t| State {
            on: tweaks::read(t).map(|raw| t.is_on(raw)),
            can_restore: tweaks::has_backup(t),
        })
        .collect()
}

const LINKS: [(&str, &str); 6] = [
    ("Дисплей", "ms-settings:display"),
    ("Электропитание", "ms-settings:powersleep"),
    ("Память и очистка", "ms-settings:storagesense"),
    ("Конфиденциальность", "ms-settings:privacy"),
    ("Обновления", "ms-settings:windowsupdate"),
    ("Приложения", "ms-settings:appsfeatures"),
];

impl View {
    pub fn show(&mut self, ui: &mut Ui) {
        let states = self.states.get_or_insert_with(load);
        ui.heading("Настройки");
        ui.weak("Меняются только настройки текущего пользователя. Исходные значения сохраняются в %APPDATA%\\wcc. Часть изменений видна после перезахода в систему или перезапуска проводника.");
        widgets::status(ui, &self.status);
        ui.separator();

        let mut action = None;
        for (t, state) in tweaks::TWEAKS.iter().zip(states.iter()) {
            ui.horizontal(|ui| {
                match &state.on {
                    Ok(current) => {
                        let mut on = *current;
                        if widgets::switch(ui, &mut on, t.title).changed() {
                            action = Some((t, Some(on)));
                        }
                        ui.label(t.title);
                    }
                    Err(e) => {
                        ui.add_enabled_ui(false, |ui| widgets::switch(ui, &mut false, t.title))
                            .response
                            .on_disabled_hover_text(e);
                        ui.label(t.title);
                    }
                }
                ui.weak(t.hint);
                if state.can_restore && ui.small_button("Вернуть как было").clicked() {
                    action = Some((t, None));
                }
            });
        }

        ui.separator();
        ui.strong("Параметры Windows");
        ui.horizontal_wrapped(|ui| {
            for (title, uri) in LINKS {
                if ui.button(title).clicked()
                    && let Err(e) = shell::open_uri(uri)
                {
                    self.status = Some(Err(e));
                }
            }
        });

        if let Some((tweak, value)) = action {
            let result = match value {
                Some(on) => tweaks::set(tweak, on),
                None => tweaks::restore(tweak),
            };
            self.status = Some(result.map(|()| format!("Сохранено: {}", tweak.title)));
            self.states = None;
            ui.ctx().request_repaint();
        }
    }
}
