//! Запуск системных программ по полному пути (без поиска в PATH).

use std::path::Path;
use std::process::Command;

#[cfg(windows)]
fn windows_dir() -> std::path::PathBuf {
    std::env::var_os("SystemRoot")
        .unwrap_or_else(|| "C:\\Windows".into())
        .into()
}

/// Открывает страницу «Параметров», например `ms-settings:display`.
pub fn open_uri(uri: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new(windows_dir().join("explorer.exe"))
            .arg(uri)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err(format!("{uri}: доступно только в Windows"))
    }
}

/// Показывает файл или папку в проводнике (ничего не запускает).
pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new(windows_dir().join("explorer.exe"))
            // explorer разбирает кавычки по-своему, поэтому raw_arg.
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let dir = path.parent().unwrap_or(path);
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

/// Число критических ошибок и ошибок в журнале System за сутки.
#[cfg(windows)]
pub fn recent_system_errors() -> Result<usize, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new(windows_dir().join("System32").join("wevtutil.exe"))
        .args([
            "qe",
            "System",
            "/q:*[System[(Level=1 or Level=2) and TimeCreated[timediff(@SystemTime) <= 86400000]]]",
            "/c:200",
            "/f:xml",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("wevtutil вернул ошибку".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).matches("<Event ").count())
}

#[cfg(not(windows))]
pub fn recent_system_errors() -> Result<usize, String> {
    Err("журнал событий есть только в Windows".into())
}
