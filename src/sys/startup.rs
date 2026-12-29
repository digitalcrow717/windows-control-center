//! Автозагрузка: ключи Run и папки Startup.
//! Отключение — тот же механизм StartupApproved, что и в диспетчере задач:
//! запись не удаляется, её всегда можно включить обратно.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Source {
    UserRun,
    MachineRun,
    MachineRun32,
    UserFolder,
    CommonFolder,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::UserRun => "Реестр (пользователь)",
            Source::MachineRun => "Реестр (все)",
            Source::MachineRun32 => "Реестр (все, 32-бит)",
            Source::UserFolder => "Папка (пользователь)",
            Source::CommonFolder => "Папка (все)",
        }
    }

    pub fn needs_admin(self) -> bool {
        !matches!(self, Source::UserRun | Source::UserFolder)
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub command: String,
    pub source: Source,
    pub enabled: bool,
}

/// Младший бит первого байта = «отключено» (02/06 — включено, 03 — отключено).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn approved_enabled(data: &[u8]) -> bool {
    data.first().is_none_or(|b| b & 1 == 0)
}

#[cfg(windows)]
mod imp {
    use super::{Entry, Source, approved_enabled};
    use std::borrow::Cow;
    use std::path::PathBuf;
    use winreg::enums::*;
    use winreg::{RegKey, RegValue};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    fn approved_location(source: Source) -> (RegKey, String) {
        let (hive, leaf) = match source {
            Source::UserRun => (HKEY_CURRENT_USER, "Run"),
            Source::MachineRun => (HKEY_LOCAL_MACHINE, "Run"),
            Source::MachineRun32 => (HKEY_LOCAL_MACHINE, "Run32"),
            Source::UserFolder => (HKEY_CURRENT_USER, "StartupFolder"),
            Source::CommonFolder => (HKEY_LOCAL_MACHINE, "StartupFolder"),
        };
        (RegKey::predef(hive), format!(r"{APPROVED}\{leaf}"))
    }

    fn is_enabled(source: Source, name: &str) -> bool {
        let (root, path) = approved_location(source);
        root.open_subkey(path)
            .and_then(|k| k.get_raw_value(name))
            .map(|v| approved_enabled(&v.bytes))
            .unwrap_or(true)
    }

    fn folder(source: Source) -> Option<PathBuf> {
        let var = match source {
            Source::UserFolder => "APPDATA",
            _ => "ProgramData",
        };
        let base = PathBuf::from(std::env::var_os(var)?);
        Some(base.join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
    }

    pub fn list() -> Result<Vec<Entry>, String> {
        let mut out = Vec::new();
        for (source, hive, path) in [
            (Source::UserRun, HKEY_CURRENT_USER, RUN),
            (Source::MachineRun, HKEY_LOCAL_MACHINE, RUN),
            (Source::MachineRun32, HKEY_LOCAL_MACHINE, RUN32),
        ] {
            let Ok(key) = RegKey::predef(hive).open_subkey(path) else {
                continue;
            };
            for (name, _) in key.enum_values().flatten() {
                let command: String = key.get_value(&name).unwrap_or_default();
                let enabled = is_enabled(source, &name);
                out.push(Entry { name, command, source, enabled });
            }
        }
        for source in [Source::UserFolder, Source::CommonFolder] {
            let Some(dir) = folder(source) else { continue };
            let Ok(files) = std::fs::read_dir(dir) else { continue };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let enabled = is_enabled(source, &name);
                let command = file.path().display().to_string();
                out.push(Entry { name, command, source, enabled });
            }
        }
        out.sort_by_key(|e| e.name.to_lowercase());
        Ok(out)
    }

    pub fn set_enabled(entry: &Entry, enabled: bool) -> Result<(), String> {
        let (root, path) = approved_location(entry.source);
        let mut bytes = vec![0u8; 12];
        bytes[0] = if enabled { 2 } else { 3 };
        if !enabled {
            // FILETIME момента отключения: сотни наносекунд с 1601 года.
            let unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?;
            let filetime = (unix.as_secs() + 11_644_473_600) * 10_000_000;
            bytes[4..].copy_from_slice(&filetime.to_le_bytes());
        }
        let (key, _) = root
            .create_subkey_with_flags(path, KEY_SET_VALUE)
            .map_err(|e| format!("Нет доступа к реестру: {e}"))?;
        let value = RegValue { bytes: Cow::Owned(bytes), vtype: REG_BINARY };
        key.set_raw_value(&entry.name, &value)
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Entry;

    pub fn list() -> Result<Vec<Entry>, String> {
        Err("Автозагрузка читается только в Windows".into())
    }

    pub fn set_enabled(_: &Entry, _: bool) -> Result<(), String> {
        Err("Только Windows".into())
    }
}

pub use imp::{list, set_enabled};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_flags() {
        assert!(approved_enabled(&[]));
        assert!(approved_enabled(&[2, 0, 0]));
        assert!(approved_enabled(&[6]));
        assert!(!approved_enabled(&[3, 0, 0]));
    }
}
