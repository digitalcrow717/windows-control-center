//! Поиск проблем. Только читает и советует — ничего сам не «чинит».

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::Ordering;
use std::time::Duration;

use super::{startup, storage};
use crate::monitor::Snapshot;
use crate::util;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Problem,
    Warning,
    Ok,
    Info,
}

pub struct Finding {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

fn finding(level: Level, title: impl Into<String>, detail: impl Into<String>) -> Finding {
    Finding { level, title: title.into(), detail: detail.into() }
}

fn grade(value: f32, warn: f32, problem: f32) -> Level {
    if value >= problem {
        Level::Problem
    } else if value >= warn {
        Level::Warning
    } else {
        Level::Ok
    }
}

/// Быстрые проверки по уже собранным метрикам (без обращения к ОС).
pub fn quick(s: &Snapshot) -> Vec<Finding> {
    let mut out = Vec::new();
    for d in s.disks.iter().filter(|d| d.total > 0) {
        let used = util::percent(d.total - d.free.min(d.total), d.total);
        out.push(finding(
            grade(used, 85.0, 93.0),
            format!("Диск {}: занято {used:.0}%", d.mount),
            format!("Свободно {}", util::bytes(d.free)),
        ));
    }

    let ram = util::percent(s.mem_used, s.mem_total);
    let top = s.procs.iter().max_by_key(|p| p.memory);
    out.push(finding(
        grade(ram, 80.0, 92.0),
        format!("Память занята на {ram:.0}%"),
        top.map(|p| format!("Больше всех: {} ({})", p.name, util::bytes(p.memory)))
            .unwrap_or_default(),
    ));

    // Среднее за 30 секунд, чтобы не ругаться на короткий всплеск.
    let recent: Vec<f32> = s.history.cpu.iter().rev().take(30).copied().collect();
    let cpu = recent.iter().sum::<f32>() / recent.len().max(1) as f32;
    let top = s.procs.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu));
    out.push(finding(
        grade(cpu, 70.0, 90.0),
        format!("Средняя загрузка CPU {cpu:.0}%"),
        top.map(|p| format!("Сейчас больше всех: {} ({:.0}%)", p.name, p.cpu))
            .unwrap_or_default(),
    ));

    let days = s.uptime / 86400;
    out.push(finding(
        if days >= 7 { Level::Warning } else { Level::Ok },
        format!("Без перезагрузки: {}", util::duration(s.uptime)),
        if days >= 7 { "Перезагрузка часто лечит «тормоза»" } else { "" },
    ));

    out.sort_by_key(|f| f.level);
    out
}

fn internet() -> Finding {
    let dns = ("www.microsoft.com", 443)
        .to_socket_addrs()
        .map(|mut a| a.next().is_some())
        .unwrap_or(false);
    let addr = SocketAddr::from(([1, 1, 1, 1], 443));
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).is_ok();
    match (tcp, dns) {
        (true, true) => finding(Level::Ok, "Интернет работает", "DNS и TCP отвечают"),
        (true, false) => finding(Level::Problem, "Не работает DNS", "Проверьте настройки DNS"),
        (false, true) => finding(
            Level::Warning,
            "Прямое соединение не прошло",
            "Возможен прокси или брандмауэр",
        ),
        (false, false) => finding(Level::Problem, "Нет интернета", "DNS и TCP не отвечают"),
    }
}

fn temp_files() -> Finding {
    let dir = std::env::temp_dir();
    let progress = storage::Progress::default();
    let report = storage::scan(&dir, &progress);
    debug_assert!(!progress.cancel.load(Ordering::Relaxed));
    let level = if report.total > 2 << 30 { Level::Warning } else { Level::Ok };
    finding(
        level,
        format!("Временные файлы: {}", util::bytes(report.total)),
        format!("{} — очистить можно через «Параметры → Память»", dir.display()),
    )
}

#[cfg(windows)]
fn reboot_pending() -> Option<Finding> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let pending = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
    ]
    .iter()
    .any(|k| RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(k).is_ok());
    Some(if pending {
        finding(Level::Warning, "Windows ждёт перезагрузку", "Есть незавершённые обновления")
    } else {
        finding(Level::Ok, "Отложенной перезагрузки нет", "")
    })
}

#[cfg(not(windows))]
fn reboot_pending() -> Option<Finding> {
    None
}

/// Полная проверка. Долгая — вызывать из фонового потока.
pub fn full(s: &Snapshot) -> Vec<Finding> {
    let mut out = quick(s);
    out.push(internet());
    out.push(temp_files());
    out.extend(reboot_pending());

    match startup::list() {
        Ok(list) => {
            let n = list.iter().filter(|e| e.enabled).count();
            out.push(finding(
                if n > 12 { Level::Warning } else { Level::Ok },
                format!("Программ в автозагрузке: {n}"),
                if n > 12 { "Отключите лишнее в разделе Startup" } else { "" },
            ));
        }
        Err(e) => out.push(finding(Level::Info, "Автозагрузка не проверена", e)),
    }

    match super::shell::recent_system_errors() {
        Ok(n) => out.push(finding(
            if n > 20 { Level::Warning } else { Level::Ok },
            format!("Ошибок в системном журнале за сутки: {n}{}", if n >= 200 { "+" } else { "" }),
            "Подробности: eventvwr.msc → Система",
        )),
        Err(e) => out.push(finding(Level::Info, "Журнал событий не проверен", e)),
    }

    out.sort_by_key(|f| f.level);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::DiskInfo;

    #[test]
    fn grades_full_disk_first() {
        let s = Snapshot {
            disks: vec![DiskInfo { mount: "C:\\".into(), total: 100, free: 2, ..Default::default() }],
            mem_total: 100,
            mem_used: 10,
            ..Default::default()
        };
        let f = quick(&s);
        assert_eq!(f[0].level, Level::Problem);
        assert!(f[0].title.contains("98%"));
    }
}
