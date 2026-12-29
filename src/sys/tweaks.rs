//! «Безопасные настройки»: только HKCU, только DWORD, всё обратимо.
//! Перед первым изменением исходное значение сохраняется на диск.

use std::collections::BTreeMap;

pub struct Tweak {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub id: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub key: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub value: &'static str,
    pub on: u32,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub off: u32,
    /// Что действует, когда значения в реестре нет.
    pub default_on: bool,
}

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub const TWEAKS: &[Tweak] = &[
    Tweak { id: "extensions", title: "Показывать расширения файлов", hint: "Помогает заметить «photo.jpg.exe»", key: ADVANCED, value: "HideFileExt", on: 0, off: 1, default_on: false },
    Tweak { id: "hidden", title: "Показывать скрытые файлы", hint: "Системные защищённые файлы остаются скрытыми", key: ADVANCED, value: "Hidden", on: 1, off: 2, default_on: false },
    Tweak { id: "this_pc", title: "Проводник открывает «Этот компьютер»", hint: "Вместо «Главной»", key: ADVANCED, value: "LaunchTo", on: 1, off: 2, default_on: false },
    Tweak { id: "seconds", title: "Секунды на часах панели задач", hint: "Не все сборки Windows это поддерживают", key: ADVANCED, value: "ShowSecondsInSystemClock", on: 1, off: 0, default_on: false },
    Tweak { id: "dark_apps", title: "Тёмная тема приложений", hint: "", key: THEME, value: "AppsUseLightTheme", on: 0, off: 1, default_on: false },
    Tweak { id: "dark_system", title: "Тёмная тема Windows", hint: "Пуск и панель задач", key: THEME, value: "SystemUsesLightTheme", on: 0, off: 1, default_on: false },
    Tweak { id: "transparency", title: "Эффекты прозрачности", hint: "Выключение чуть разгружает слабую графику", key: THEME, value: "EnableTransparency", on: 1, off: 0, default_on: true },
    Tweak { id: "ad_id", title: "Рекламный идентификатор", hint: "Выключите, чтобы приложения не использовали его для рекламы", key: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", value: "Enabled", on: 1, off: 0, default_on: true },
    Tweak { id: "tips", title: "Советы и подсказки Windows", hint: "Всплывающие «рекомендации»", key: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", value: "SubscribedContent-338389Enabled", on: 1, off: 0, default_on: true },
];

impl Tweak {
    pub fn is_on(&self, raw: Option<u32>) -> bool {
        raw.map_or(self.default_on, |v| v == self.on)
    }
}

/// id -> исходное значение (`None` — значения в реестре не было).
type Backup = BTreeMap<String, Option<u32>>;

#[cfg_attr(not(windows), allow(dead_code))]
fn parse_backup(text: &str) -> Result<Backup, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let (id, raw) = line.split_once('\t').ok_or("повреждён файл резервной копии")?;
            let value = match raw.trim() {
                "-" => None,
                n => Some(n.parse().map_err(|_| "повреждён файл резервной копии")?),
            };
            Ok((id.to_string(), value))
        })
        .collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
fn write_backup(backup: &Backup) -> String {
    backup
        .iter()
        .map(|(id, v)| match v {
            Some(n) => format!("{id}\t{n}\n"),
            None => format!("{id}\t-\n"),
        })
        .collect()
}

#[cfg(windows)]
mod imp {
    use super::{Backup, Tweak, parse_backup, write_backup};
    use std::io::ErrorKind;
    use std::path::PathBuf;
    use winreg::RegKey;
    use winreg::enums::*;

    fn backup_path() -> Result<PathBuf, String> {
        let base = std::env::var_os("APPDATA").ok_or("нет %APPDATA%")?;
        Ok(PathBuf::from(base).join("wcc").join("tweaks-backup.txt"))
    }

    fn load_backup() -> Result<Backup, String> {
        match std::fs::read_to_string(backup_path()?) {
            Ok(text) => parse_backup(&text),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Backup::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn save_backup(backup: &Backup) -> Result<(), String> {
        let path = backup_path()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // Через временный файл, чтобы сбой не оставил половину копии.
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, write_backup(backup)).map_err(|e| e.to_string())?;
        std::fs::rename(tmp, path).map_err(|e| e.to_string())
    }

    pub fn read(t: &Tweak) -> Result<Option<u32>, String> {
        let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(t.key) {
            Ok(k) => k,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        match key.get_value::<u32, _>(t.value) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            // Неожиданный тип значения: лучше не трогать.
            Err(e) => Err(e.to_string()),
        }
    }

    fn write(t: &Tweak, value: Option<u32>) -> Result<(), String> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(t.key)
            .map_err(|e| e.to_string())?;
        match value {
            Some(v) => key.set_value(t.value, &v).map_err(|e| e.to_string()),
            None => match key.delete_value(t.value) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            },
        }
    }

    pub fn set(t: &Tweak, on: bool) -> Result<(), String> {
        let current = read(t)?;
        let mut backup = load_backup()?;
        if !backup.contains_key(t.id) {
            backup.insert(t.id.to_string(), current);
            save_backup(&backup)?;
        }
        write(t, Some(if on { t.on } else { t.off }))
    }

    pub fn has_backup(t: &Tweak) -> bool {
        load_backup().is_ok_and(|b| b.contains_key(t.id))
    }

    pub fn restore(t: &Tweak) -> Result<(), String> {
        let mut backup = load_backup()?;
        let original = *backup.get(t.id).ok_or("для этой настройки нет копии")?;
        write(t, original)?;
        backup.remove(t.id);
        save_backup(&backup)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Tweak;

    pub fn read(_: &Tweak) -> Result<Option<u32>, String> {
        Err("только Windows".into())
    }
    pub fn set(_: &Tweak, _: bool) -> Result<(), String> {
        Err("только Windows".into())
    }
    pub fn has_backup(_: &Tweak) -> bool {
        false
    }
    pub fn restore(_: &Tweak) -> Result<(), String> {
        Err("только Windows".into())
    }
}

pub use imp::{has_backup, read, restore, set};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_roundtrip() {
        let mut b = Backup::new();
        b.insert("a".into(), Some(1));
        b.insert("b".into(), None);
        assert_eq!(parse_backup(&write_backup(&b)).unwrap(), b);
        assert!(parse_backup("мусор").is_err());
    }

    #[test]
    fn ids_unique_and_states_distinct() {
        let ids: std::collections::HashSet<_> = TWEAKS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), TWEAKS.len());
        for t in TWEAKS {
            assert_ne!(t.on, t.off);
            assert!(t.is_on(Some(t.on)) && !t.is_on(Some(t.off)));
        }
    }
}
