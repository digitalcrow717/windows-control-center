//! Быстрое удаление без корзины: файлы удаляются в несколько потоков.
//! Ссылки и junction удаляются сами по себе, внутрь них мы не заходим.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use walkdir::WalkDir;

#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub cancel: AtomicBool,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub files: u64,
    pub errors: u64,
    pub first_error: Option<String>,
    pub cancelled: bool,
    /// Объект исчез полностью.
    pub removed: bool,
}

/// Что нельзя удалять.
#[derive(Default)]
struct Protected {
    /// Эти папки и всё внутри них.
    trees: Vec<PathBuf>,
    /// Только сами эти пути и всё, что выше них.
    exact: Vec<PathBuf>,
}

impl Protected {
    fn system() -> Self {
        let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let mut p = Self::default();
        if cfg!(windows) {
            for name in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"] {
                p.trees.extend(env(name));
            }
            for name in ["USERPROFILE", "PUBLIC", "APPDATA", "LOCALAPPDATA", "OneDrive"] {
                p.exact.extend(env(name));
            }
        } else {
            p.trees.extend(["/bin", "/boot", "/etc", "/lib", "/sbin", "/usr"].map(PathBuf::from));
            p.exact.extend(env("HOME"));
        }
        p.exact.extend(std::env::current_exe().ok());
        // Сравниваем пути в одном и том же виде.
        for list in [&mut p.trees, &mut p.exact] {
            for path in list.iter_mut() {
                if let Ok(real) = fs::canonicalize(&*path) {
                    *path = real;
                }
            }
        }
        p
    }

    fn forbids(&self, target: &Path) -> bool {
        let target = key(target);
        // Корень диска или сетевой папки.
        if target.len() <= 1 {
            return true;
        }
        // Служебные папки в корне любого диска.
        const AT_ROOT: [&str; 7] = [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "system volume information",
            "$recycle.bin",
            "recovery",
        ];
        if cfg!(windows) && AT_ROOT.contains(&target[1].as_str()) {
            return true;
        }
        // Корень профилей и чей-то профиль целиком.
        if cfg!(windows) && target[1] == "users" && target.len() <= 3 {
            return true;
        }
        self.trees.iter().any(|t| target.starts_with(&key(t)))
            || self.trees.iter().chain(&self.exact).any(|p| key(p).starts_with(&target))
    }
}

/// Путь по частям: первым идёт диск (в Unix пустая строка), дальше имена.
/// В Windows без учёта регистра.
fn key(path: &Path) -> Vec<String> {
    let mut parts = if cfg!(windows) { Vec::new() } else { vec![String::new()] };
    for c in path.components().filter(|c| !matches!(c, Component::RootDir)) {
        let s = c.as_os_str().to_string_lossy().into_owned();
        parts.push(if cfg!(windows) { s.to_lowercase() } else { s });
    }
    parts
}

/// Проверяет путь и возвращает его настоящий вид. Саму ссылку не разыменовывает.
pub fn check(path: &Path) -> Result<PathBuf, String> {
    let refuse = || format!("Эту папку или файл удалять нельзя: {}", path.display());
    if !path.is_absolute() {
        return Err(refuse());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let real = if meta.file_type().is_symlink() {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(refuse());
        };
        fs::canonicalize(parent).map_err(|e| e.to_string())?.join(name)
    } else {
        fs::canonicalize(path).map_err(|e| e.to_string())?
    };
    if Protected::system().forbids(&real) {
        return Err(refuse());
    }
    Ok(real)
}

/// Ссылка на папку или junction: удаляется как пустая папка, цель не трогается.
fn is_dir_link(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink_dir())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

#[derive(Clone, Copy)]
struct Kind {
    /// Настоящая папка или ссылка на папку.
    directory: bool,
    link: bool,
}

/// Удаляет один файл, ссылку или пустую папку; атрибут «только чтение» снимает.
fn remove(path: &Path, kind: Kind) -> io::Result<()> {
    let delete = || {
        if kind.directory {
            fs::remove_dir(path)
        } else {
            fs::remove_file(path)
        }
    };
    match delete() {
        // Права меняем только не у ссылок, иначе изменим цель ссылки.
        Err(e) if cfg!(windows) && e.kind() == ErrorKind::PermissionDenied && !kind.link => {
            let mut permissions = fs::symlink_metadata(path)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
            delete()
        }
        other => other,
    }
}

/// Удаляет файл или папку со всем содержимым. Отмена не возвращает уже удалённое.
pub fn delete(path: &Path, progress: &Progress) -> Result<Outcome, String> {
    let root = check(path)?;
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let errors = AtomicU64::new(0);
    let first_error = Mutex::new(None);
    let fail = |at: &Path, e: &dyn std::fmt::Display| {
        errors.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut first) = first_error.lock() {
            first.get_or_insert_with(|| format!("{}: {e}", at.display()));
        }
    };

    for entry in WalkDir::new(&root).follow_links(false).follow_root_links(false) {
        if progress.cancel.load(Ordering::Relaxed) {
            break;
        }
        match entry {
            Err(e) => fail(e.path().unwrap_or(&root), &e),
            // Тип берём из метаданных самой записи: ссылки не разыменовываются.
            Ok(e) => match e.metadata() {
                Err(error) => fail(e.path(), &error),
                Ok(m) if m.is_dir() => {
                    let kind = Kind { directory: true, link: false };
                    dirs.push((e.depth(), kind, e.into_path()));
                }
                Ok(m) => {
                    let link = m.is_symlink();
                    let directory = link && is_dir_link(e.path());
                    files.push((Kind { directory, link }, e.into_path()));
                }
            },
        }
    }
    progress.total.store(files.len() as u64, Ordering::Relaxed);

    let next = AtomicUsize::new(0);
    let deleted = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !progress.cancel.load(Ordering::Relaxed) {
                    let Some((kind, path)) = files.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    match remove(path, *kind) {
                        Ok(()) => {
                            deleted.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(e) => fail(path, &e),
                    }
                    progress.done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });

    let cancelled = progress.cancel.load(Ordering::Relaxed);
    if !cancelled {
        // Сначала самые глубокие, чтобы родители успевали опустеть.
        dirs.sort_by_key(|d| std::cmp::Reverse(d.0));
        for (_, kind, path) in &dirs {
            if let Err(e) = remove(path, *kind) {
                fail(path, &e);
            }
        }
    }

    Ok(Outcome {
        files: deleted.into_inner(),
        errors: errors.into_inner(),
        first_error: first_error.into_inner().unwrap_or_default(),
        cancelled,
        removed: fs::symlink_metadata(&root).is_err(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wcc-del-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fill(root: &Path, folders: usize, files: usize) {
        for d in 0..folders {
            let dir = root.join(format!("d{d}/inner"));
            fs::create_dir_all(&dir).unwrap();
            for f in 0..files {
                fs::write(dir.join(format!("{f}.txt")), b"x").unwrap();
            }
        }
    }

    #[test]
    fn deletes_tree_with_readonly_file() {
        let dir = temp("tree");
        fill(&dir, 5, 20);
        let locked = dir.join("d0/inner/0.txt");
        let mut permissions = fs::metadata(&locked).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).unwrap();

        let out = delete(&dir, &Progress::default()).unwrap();
        assert_eq!((out.files, out.errors, out.removed), (100, 0, true), "{out:?}");
    }

    #[test]
    fn links_are_not_followed() {
        let keep = temp("keep");
        fs::write(keep.join("important.txt"), b"x").unwrap();
        let dir = temp("linked");
        let link = dir.join("link");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&keep, &link).unwrap();
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&link, &keep])
                .status()
                .unwrap()
                .success()
        );

        let out = delete(&dir, &Progress::default()).unwrap();
        assert!(out.removed, "{out:?}");
        assert!(keep.join("important.txt").exists());
        fs::remove_dir_all(&keep).unwrap();
    }

    #[test]
    fn cancel_keeps_files() {
        let dir = temp("cancel");
        fill(&dir, 2, 2);
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        let out = delete(&dir, &progress).unwrap();
        assert!(out.cancelled && !out.removed && out.files == 0);
        assert!(dir.join("d0/inner/0.txt").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_protected() {
        assert!(check(Path::new("relative")).is_err());
        let mut paths = vec![];
        if cfg!(windows) {
            let env = |n| PathBuf::from(std::env::var_os(n).unwrap());
            paths.extend([
                PathBuf::from(r"C:\"),
                PathBuf::from(r"C:\Users"),
                PathBuf::from(r"c:\WINDOWS\System32"),
                env("ProgramFiles"),
                env("USERPROFILE"),
                env("LOCALAPPDATA"),
            ]);
        } else {
            paths.extend(["/", "/usr", "/usr/bin"].map(PathBuf::from));
            paths.push(std::env::var_os("HOME").unwrap().into());
        }
        // Папка, в которой лежит сама программа.
        paths.push(std::env::current_exe().unwrap().parent().unwrap().into());
        for path in paths {
            assert!(check(&path).is_err(), "{}", path.display());
        }
    }

    /// Сравнение скорости на настоящей Windows. Только для GitHub Actions.
    #[cfg(windows)]
    #[test]
    #[ignore = "замер скорости; только для CI"]
    fn speed_compared_with_windows() {
        use std::time::Instant;
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        for round in 1..=3 {
            let make = |name: &str| {
                let dir = temp(name);
                fill(&dir, 200, 100);
                dir
            };
            let (a, b, c) = (make("wcc"), make("std"), make("cmd"));

            let t = Instant::now();
            assert!(delete(&a, &Progress::default()).unwrap().removed);
            let ours = t.elapsed();
            let t = Instant::now();
            fs::remove_dir_all(&b).unwrap();
            let std_time = t.elapsed();
            let t = Instant::now();
            let status = std::process::Command::new("cmd").args(["/c", "rmdir", "/s", "/q"]).arg(&c).status();
            assert!(status.unwrap().success());
            let cmd_time = t.elapsed();
            println!("SPEED round {round}, 20000 files: wcc {ours:?}, std {std_time:?}, rmdir {cmd_time:?}");
        }
    }
}
