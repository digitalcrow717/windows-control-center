//! Анализ занятого места. Только чтение; удаление — в `delete`.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use walkdir::WalkDir;

const TOP_FILES: usize = 100;

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
}

pub struct Child {
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

pub struct Report {
    pub root: PathBuf,
    pub total: u64,
    pub files: u64,
    pub errors: u64,
    pub cancelled: bool,
    pub children: Vec<Child>,
    pub largest: Vec<(u64, PathBuf)>,
    pub extensions: Vec<(String, u64)>,
}

pub fn scan(root: &Path, progress: &Progress) -> Report {
    let mut children: HashMap<PathBuf, (u64, bool)> = HashMap::new();
    let mut extensions: HashMap<String, u64> = HashMap::new();
    let mut heap: BinaryHeap<Reverse<(u64, PathBuf)>> = BinaryHeap::new();
    let (mut total, mut files, mut errors) = (0u64, 0u64, 0u64);
    let mut cancelled = false;

    // Ссылки и junction не обходим, иначе посчитаем одно и то же дважды.
    for entry in WalkDir::new(root).min_depth(1).follow_links(false) {
        if progress.cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let Ok(entry) = entry else {
            errors += 1;
            continue;
        };
        let Some(top) = entry
            .path()
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.components().next())
            .map(|c| root.join(c))
        else {
            continue;
        };
        if entry.depth() == 1 {
            children.entry(top.clone()).or_insert((0, entry.file_type().is_dir()));
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            errors += 1;
            continue;
        };
        let size = meta.len();
        total += size;
        files += 1;
        progress.files.store(files, Ordering::Relaxed);
        progress.bytes.store(total, Ordering::Relaxed);
        if let Some(c) = children.get_mut(&top) {
            c.0 += size;
        }
        let ext = entry
            .path()
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_else(|| "без расширения".into());
        *extensions.entry(ext).or_default() += size;
        if heap.len() < TOP_FILES || heap.peek().is_some_and(|Reverse(min)| size > min.0) {
            heap.push(Reverse((size, entry.into_path())));
            if heap.len() > TOP_FILES {
                heap.pop();
            }
        }
    }

    let mut children: Vec<Child> = children
        .into_iter()
        .map(|(path, (size, is_dir))| Child { path, size, is_dir })
        .collect();
    children.sort_by_key(|c| Reverse(c.size));
    let mut extensions: Vec<_> = extensions.into_iter().collect();
    extensions.sort_by_key(|e| Reverse(e.1));
    extensions.truncate(20);

    Report {
        root: root.to_path_buf(),
        total,
        files,
        errors,
        cancelled,
        children,
        // Reverse + into_sorted_vec даёт порядок от большего к меньшему.
        largest: heap.into_sorted_vec().into_iter().map(|Reverse(f)| f).collect(),
        extensions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_folders_and_sorts() {
        let dir = std::env::temp_dir().join(format!("wcc-scan-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/b/big.bin"), vec![0u8; 3000]).unwrap();
        std::fs::write(dir.join("a/small.txt"), vec![0u8; 10]).unwrap();
        std::fs::write(dir.join("mid.TXT"), vec![0u8; 100]).unwrap();

        let r = scan(&dir, &Progress::default());
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!((r.total, r.files, r.errors), (3110, 3, 0));
        assert_eq!(r.children[0].size, 3010);
        assert!(r.children[0].is_dir);
        assert_eq!(r.largest.iter().map(|f| f.0).collect::<Vec<_>>(), [3000, 100, 10]);
        assert_eq!(r.extensions[1], (".txt".to_string(), 110));
    }

    #[test]
    fn cancel_stops() {
        let p = Progress::default();
        p.cancel.store(true, Ordering::Relaxed);
        assert!(scan(Path::new("."), &p).cancelled);
    }
}
