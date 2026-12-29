// В release-сборке не открываем чёрное окно консоли.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod monitor;
mod sys;
mod ui;
mod util;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Windows Control Center",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}

/// Проверка реестра на настоящей Windows. Запускается только в GitHub Actions:
/// она меняет настройки пользователя, поэтому на личном ПК пропускается.
#[cfg(all(test, windows))]
mod windows_registry_tests {
    use crate::sys::{startup, tweaks};

    #[test]
    #[ignore = "меняет реестр; только для CI"]
    fn registry_roundtrip() {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        for t in tweaks::TWEAKS {
            let before = tweaks::read(t).unwrap();
            tweaks::set(t, true).unwrap();
            assert_eq!(tweaks::read(t).unwrap(), Some(t.on), "{}", t.id);
            tweaks::set(t, false).unwrap();
            assert_eq!(tweaks::read(t).unwrap(), Some(t.off), "{}", t.id);
            tweaks::restore(t).unwrap();
            assert_eq!(tweaks::read(t).unwrap(), before, "restore {}", t.id);
        }

        let (run, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .unwrap();
        run.set_value("wcc-test", &r"C:\x.exe").unwrap();
        let find = || {
            let list = startup::list().unwrap();
            list.into_iter().find(|e| e.name == "wcc-test").unwrap()
        };
        assert!(find().enabled);
        startup::set_enabled(&find(), false).unwrap();
        assert!(!find().enabled);
        startup::set_enabled(&find(), true).unwrap();
        assert!(find().enabled);
        run.delete_value("wcc-test").unwrap();
    }
}
