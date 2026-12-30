//! Значки программ из exe и ярлыков.

/// Картинка значка: ширина, высота и пиксели RGBA без предумножения.
pub struct Icon {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// Подставляет переменные вида `%APPDATA%`. Неизвестные остаются как есть.
fn expand(text: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%').and_then(|end| var(&tail[..end]).map(|value| (value, end))) {
            Some((value, end)) => {
                out.push_str(&value);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('%');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Достаёт путь к программе из строки запуска: `"C:\a b\x.exe" --tray` и т. п.
pub fn command_path(command: &str) -> Option<String> {
    let full = expand(command.trim(), |name| std::env::var(name).ok());
    let path = if let Some(quoted) = full.strip_prefix('"') {
        quoted.split('"').next().unwrap_or_default()
    } else {
        // Без кавычек в пути могут быть пробелы, поэтому ищем конец по расширению.
        let lower = full.to_ascii_lowercase();
        [".exe", ".lnk"]
            .iter()
            .flat_map(|ext| lower.match_indices(ext).map(|(i, _)| i + ext.len()))
            .filter(|&end| lower[end..].is_empty() || lower[end..].starts_with(' '))
            .min()
            .map_or(full.as_str(), |end| &full[..end])
    };
    (!path.is_empty()).then(|| path.to_string())
}

#[cfg(windows)]
pub fn load(path: &str) -> Option<Icon> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    // Только полные пути к существующим файлам: иначе Windows даст значок-заглушку.
    let file = std::path::Path::new(path);
    if !file.is_absolute() || !file.is_file() {
        return None;
    }
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` заканчивается нулём, `info` имеет указанный размер,
    // а полученный значок освобождается ровно один раз.
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let size = size_of::<SHFILEINFOW>() as u32;
        let found = SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size, SHGFI_ICON | SHGFI_LARGEICON);
        if found == 0 || info.hIcon.is_null() {
            return None;
        }
        let icon = pixels(info.hIcon);
        DestroyIcon(info.hIcon);
        icon
    }
}

/// SAFETY: `icon` должен быть действующим значком.
#[cfg(windows)]
unsafe fn pixels(icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> Option<Icon> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
        GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    // SAFETY: все структуры заполняются функциями Windows, буферы имеют нужный размер,
    // обе битовые карты и контекст освобождаются до выхода.
    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(icon, &mut info) == 0 {
            return None;
        }
        let read = || {
            let mut bitmap: BITMAP = std::mem::zeroed();
            let wanted = size_of::<BITMAP>() as i32;
            if info.hbmColor.is_null()
                || GetObjectW(info.hbmColor, wanted, (&raw mut bitmap).cast()) == 0
            {
                return None;
            }
            let (width, height) = (bitmap.bmWidth, bitmap.bmHeight);
            if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
                return None;
            }
            let dc = GetDC(std::ptr::null_mut());
            let bits = |source: HBITMAP| {
                let mut header: BITMAPINFO = std::mem::zeroed();
                header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                header.bmiHeader.biWidth = width;
                // Отрицательная высота: строки идут сверху вниз.
                header.bmiHeader.biHeight = -height;
                header.bmiHeader.biPlanes = 1;
                header.bmiHeader.biBitCount = 32;
                header.bmiHeader.biCompression = BI_RGB;
                let mut data = vec![0u8; (width * height * 4) as usize];
                let lines = GetDIBits(
                    dc,
                    source,
                    0,
                    height as u32,
                    data.as_mut_ptr().cast(),
                    &mut header,
                    DIB_RGB_COLORS,
                );
                (lines == height).then_some(data)
            };
            let color = bits(info.hbmColor);
            let mask = bits(info.hbmMask);
            ReleaseDC(std::ptr::null_mut(), dc);
            let mut rgba = color?;
            // Старые значки без альфа-канала: прозрачность берём из маски.
            if rgba.chunks_exact(4).all(|p| p[3] == 0) {
                let mask = mask?;
                for (p, m) in rgba.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                    p[3] = if m[0] == 0 { 255 } else { 0 };
                }
            }
            for p in rgba.chunks_exact_mut(4) {
                p.swap(0, 2); // BGRA -> RGBA
            }
            Some(Icon { size: [width as usize, height as usize], rgba })
        };
        let result = read();
        for bitmap in [info.hbmColor, info.hbmMask] {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
        }
        result
    }
}

#[cfg(not(windows))]
pub fn load(_path: &str) -> Option<Icon> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        let cases = [
            (r#""C:\Program Files\A\a.exe" --tray"#, r"C:\Program Files\A\a.exe"),
            (r"C:\Program Files\B\b.EXE /background", r"C:\Program Files\B\b.EXE"),
            (r"C:\Start Menu\Startup\c.lnk", r"C:\Start Menu\Startup\c.lnk"),
            (r"C:\x.exe.d\y.exe -a", r"C:\x.exe.d\y.exe"),
        ];
        for (command, path) in cases {
            assert_eq!(command_path(command).as_deref(), Some(path), "{command}");
        }
        assert_eq!(command_path("  "), None);
        assert_eq!(expand(r"%A%\x %B% 100%", |n| (n == "A").then(|| "C:".into())), r"C:\x %B% 100%");
    }

    /// Значок настоящей программы. Выполняется там, где есть Windows.
    #[cfg(windows)]
    #[test]
    fn loads_explorer_icon() {
        let explorer = format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap());
        let icon = load(&explorer).expect("значок explorer.exe");
        assert_eq!(icon.rgba.len(), icon.size[0] * icon.size[1] * 4);
        assert!(icon.rgba.chunks_exact(4).any(|p| p[3] != 0));
    }
}
