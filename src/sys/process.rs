use sysinfo::{Pid, ProcessesToUpdate, System};

/// Завершение этих процессов роняет Windows или выкидывает из сеанса.
const PROTECTED: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
];

pub fn is_protected(pid: u32, name: &str) -> bool {
    pid <= 4 || pid == std::process::id() || PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(name))
}

/// `start_time` защищает от ситуации, когда PID уже достался другому процессу.
pub fn kill(pid: u32, start_time: u64) -> Result<(), String> {
    let target = Pid::from_u32(pid);
    let mut system = System::new().map_err(|e| e.to_string())?;
    system.refresh_processes(ProcessesToUpdate::Some(&[target]), true);
    let process = system.process(target).ok_or("Процесс уже завершён")?;
    if process.start_time() != start_time {
        return Err("Этот PID уже принадлежит другому процессу".into());
    }
    if is_protected(pid, &process.name().to_string_lossy()) {
        return Err("Системный процесс: завершать нельзя".into());
    }
    if process.kill() {
        Ok(())
    } else {
        Err("Отказано в доступе. Возможно, нужен запуск от администратора".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_system_processes() {
        assert!(is_protected(4, "System"));
        assert!(is_protected(900, "LSASS.EXE"));
        assert!(is_protected(std::process::id(), "wcc.exe"));
        assert!(!is_protected(1234, "notepad.exe"));
    }

    #[test]
    fn refuses_reused_pid() {
        let mut child = std::process::Command::new(if cfg!(windows) { "ping" } else { "sleep" })
            .args(if cfg!(windows) { &["-n", "30", "127.0.0.1"][..] } else { &["30"][..] })
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(kill(child.id(), 1).is_err());
        assert!(child.try_wait().unwrap().is_none());
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
