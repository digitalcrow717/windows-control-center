//! Сбор метрик в отдельном потоке, чтобы интерфейс не подтормаживал.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sysinfo::{Components, Disks, Gpus, Networks, ProcessesToUpdate, System};

pub const HISTORY: usize = 120;
const TICK: Duration = Duration::from_secs(1);

#[derive(Clone, Default)]
pub struct DiskInfo {
    pub mount: String,
    pub name: String,
    pub fs: String,
    pub kind: String,
    pub total: u64,
    pub free: u64,
    pub read_per_sec: f64,
    pub write_per_sec: f64,
}

#[derive(Clone, Default)]
pub struct NetIf {
    pub name: String,
    pub ips: String,
    pub rx_per_sec: f64,
    pub tx_per_sec: f64,
    pub rx_total: u64,
    pub tx_total: u64,
}

#[derive(Clone)]
pub struct ProcRow {
    pub pid: u32,
    pub start_time: u64,
    pub name: String,
    pub exe: String,
    /// Доля всего процессора, 0..100 (как в диспетчере задач).
    pub cpu: f32,
    pub memory: u64,
    pub disk_per_sec: f64,
}

#[derive(Clone)]
pub struct GpuInfo {
    pub name: String,
    pub usage: Option<f32>,
    pub used: Option<u64>,
    pub total: Option<u64>,
}

#[derive(Clone, Default)]
pub struct History {
    pub cpu: VecDeque<f32>,
    pub ram: VecDeque<f32>,
    pub rx: VecDeque<f32>,
    pub tx: VecDeque<f32>,
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub ready: bool,
    pub error: Option<String>,
    pub os: String,
    pub host: String,
    pub cpu_brand: String,
    pub uptime: u64,
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub disks: Vec<DiskInfo>,
    pub nets: Vec<NetIf>,
    pub procs: Vec<ProcRow>,
    pub temps: Vec<(String, f32)>,
    pub gpus: Vec<GpuInfo>,
    pub history: History,
}

pub type Shared = Arc<Mutex<Arc<Snapshot>>>;

fn push(q: &mut VecDeque<f32>, v: f32) {
    if q.len() == HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

pub fn latest(shared: &Shared) -> Arc<Snapshot> {
    shared.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn start(ctx: eframe::egui::Context) -> Shared {
    let shared: Shared = Arc::default();
    let out = shared.clone();
    std::thread::spawn(move || run(out, ctx));
    shared
}

fn fail(out: &Shared, ctx: &eframe::egui::Context, error: String) {
    let snapshot = Snapshot { error: Some(error), ..Default::default() };
    *out.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(snapshot);
    ctx.request_repaint();
}

fn run(out: Shared, ctx: eframe::egui::Context) {
    // Без System показывать нечего: выходим с понятной ошибкой.
    let mut system = match System::new() {
        Ok(s) => s,
        Err(e) => return fail(&out, &ctx, e.to_string()),
    };
    // Остальное необязательно: если что-то недоступно, раздел будет пустым.
    let mut disks = Disks::new_with_refreshed_list().ok();
    let mut networks = Networks::new_with_refreshed_list().ok();
    let mut components = Components::new_with_refreshed_list().ok();
    let mut gpus = Gpus::new_with_refreshed_list().ok();
    let mut history = History::default();
    let os = System::long_os_version().unwrap_or_default();
    let host = System::host_name().unwrap_or_default();

    system.refresh_cpu_all();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let mut last = Instant::now();

    loop {
        std::thread::sleep(TICK);
        let elapsed = last.elapsed().as_secs_f64().max(0.001);
        last = Instant::now();

        system.refresh_cpu_all();
        system.refresh_memory();
        system.refresh_processes(ProcessesToUpdate::All, true);
        if let Some(d) = disks.as_mut() {
            d.refresh(true);
        }
        if let Some(n) = networks.as_mut() {
            n.refresh(true);
        }
        if let Some(c) = components.as_mut() {
            c.refresh(true);
        }
        if let Some(g) = gpus.as_mut() {
            g.refresh(true);
        }

        let cpus = system.cpus();
        let core_count = cpus.len().max(1) as f32;

        let disk_list = disks
            .iter()
            .flat_map(|d| d.iter())
            .map(|d| {
                let usage = d.usage();
                DiskInfo {
                    mount: d.mount_point().display().to_string(),
                    name: d.name().to_string_lossy().into_owned(),
                    fs: d.file_system().to_string_lossy().into_owned(),
                    kind: d.kind().to_string(),
                    total: d.total_space(),
                    free: d.available_space(),
                    read_per_sec: usage.read_bytes as f64 / elapsed,
                    write_per_sec: usage.written_bytes as f64 / elapsed,
                }
            })
            .collect();

        let mut nets: Vec<NetIf> = networks
            .iter()
            .flat_map(|n| n.iter())
            .map(|(name, d)| NetIf {
                name: name.to_string_lossy().into_owned(),
                ips: d
                    .ip_networks()
                    .iter()
                    .map(|ip| ip.addr.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                rx_per_sec: d.received() as f64 / elapsed,
                tx_per_sec: d.transmitted() as f64 / elapsed,
                rx_total: d.total_received(),
                tx_total: d.total_transmitted(),
            })
            .collect();
        nets.sort_by(|a, b| a.name.cmp(&b.name));

        let procs = system
            .processes()
            .values()
            // На Linux sysinfo отдаёт ещё и потоки — они нам не нужны.
            .filter(|p| p.thread_kind().is_none())
            .map(|p| {
                let io = p.disk_usage();
                ProcRow {
                    pid: p.pid().as_u32(),
                    start_time: p.start_time(),
                    name: p.name().to_string_lossy().into_owned(),
                    exe: p.exe().map(|e| e.display().to_string()).unwrap_or_default(),
                    cpu: p.cpu_usage() / core_count,
                    memory: p.memory(),
                    disk_per_sec: (io.read_bytes + io.written_bytes) as f64 / elapsed,
                }
            })
            .collect();

        let cpu = system.global_cpu_usage();
        let mem_used = system.used_memory();
        let mem_total = system.total_memory();
        push(&mut history.cpu, cpu);
        push(&mut history.ram, crate::util::percent(mem_used, mem_total));
        push(&mut history.rx, nets.iter().map(|n| n.rx_per_sec as f32).sum());
        push(&mut history.tx, nets.iter().map(|n| n.tx_per_sec as f32).sum());

        let snapshot = Snapshot {
            ready: true,
            error: None,
            os: os.clone(),
            host: host.clone(),
            cpu_brand: cpus.first().map(|c| c.brand().to_string()).unwrap_or_default(),
            uptime: System::uptime().unwrap_or_default(),
            cpu,
            cores: cpus.iter().map(|c| c.usage()).collect(),
            mem_used,
            mem_total,
            swap_used: system.used_swap(),
            swap_total: system.total_swap(),
            disks: disk_list,
            nets,
            procs,
            temps: components
                .iter()
                .flat_map(|c| c.iter())
                .filter_map(|c| Some((c.label().to_string(), c.temperature()?)))
                .collect(),
            gpus: gpus
                .iter()
                .flat_map(|g| g.iter())
                .map(|g| GpuInfo {
                    name: g.model().or(g.vendor()).unwrap_or("GPU").to_string(),
                    usage: g.usage(),
                    used: g.used_memory(),
                    total: g.total_memory(),
                })
                .collect(),
            history: history.clone(),
        };
        *out.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(snapshot);
        ctx.request_repaint();
    }
}
