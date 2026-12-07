use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use chrono::Local;
use gpui_kit::RenderImage;
use serde::{Deserialize, Serialize};
use sysinfo::{
    Components, CpuRefreshKind, Disks, MemoryRefreshKind, Networks, ProcessRefreshKind,
    ProcessesToUpdate, RefreshKind, System, UpdateKind,
};

use super::app_icon::AppIconCache;
use super::gpu::{GpuAdapterInfo, GpuMonitor};
use super::memory_optimizer::{MemoryOptimizer, WindowsMemoryDetail};
use super::win_proc::{ProcessPriority, collect_windowed_pids, get_priority_class};
use crate::styles::motion::{HISTORY_CAPACITY, MAX_RECORDED_SAMPLES};

#[derive(Debug, Clone, Default, Serialize)]
pub struct CpuCoreInfo {
    pub index: usize,
    pub name: String,
    pub usage_pct: f32,
    pub frequency_mhz: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub fs_type: String,
    pub kind: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub is_removable: bool,
}

impl DiskInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn used_pct(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64 * 100.0) as f32
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct NetInterfaceInfo {
    pub name: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SensorInfo {
    pub label: String,
    pub temperature_c: f32,
    pub max_c: f32,
    pub critical_c: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub status: String,
    pub priority: Option<ProcessPriority>,
    pub cpu_pct: f32,
    pub gpu_pct: f32,
    pub gpu_memory_bytes: u64,
    pub memory_bytes: u64,
    pub virtual_bytes: u64,
    pub disk_read_bytes: u64,
    pub disk_write_bytes: u64,
    pub disk_read_rate: f64,
    pub disk_write_rate: f64,
    pub run_time_secs: u64,
    pub exe_path: String,
    pub cmd_line: String,
    pub has_window: bool,
    #[serde(skip)]
    pub icon: Option<Arc<RenderImage>>,
}

impl ProcessEntry {
    pub fn total_disk_rate(&self) -> f64 {
        self.disk_read_rate + self.disk_write_rate
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSortKey {
    Name,
    Pid,
    Status,
    Priority,
    Cpu,
    Gpu,
    Memory,
    Disk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub fn toggled(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessFilterMode {
    All,
    HighCpu,
    HighGpu,
    HighMemory,
    ActiveDisk,
}

impl ProcessFilterMode {
    pub const ALL: [ProcessFilterMode; 5] = [
        Self::All,
        Self::HighCpu,
        Self::HighGpu,
        Self::HighMemory,
        Self::ActiveDisk,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::HighCpu => "High CPU",
            Self::HighGpu => "High GPU",
            Self::HighMemory => "High RAM",
            Self::ActiveDisk => "Disk I/O",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProcessViewMode {
    #[default]
    #[serde(alias = "App")]
    Tree,
    Flat,
}

impl ProcessViewMode {
    pub const ALL: [ProcessViewMode; 2] = [Self::Tree, Self::Flat];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Flat => "Flat",
        }
    }

    pub fn is_hierarchical(self) -> bool {
        matches!(self, Self::Tree)
    }
}

#[derive(Debug, Clone)]
pub struct DisplayProcessRow {
    pub entry: ProcessEntry,
    pub depth: usize,
    pub has_children: bool,
    pub child_count: usize,
    pub is_expanded: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SystemSnapshot {
    pub timestamp: String,
    pub host_name: String,
    pub os_version: String,
    pub kernel_version: String,
    pub uptime_secs: u64,
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub global_cpu_pct: f32,
    pub avg_cpu_freq_mhz: u64,
    pub cores: Vec<CpuCoreInfo>,
    pub gpus: Vec<GpuAdapterInfo>,
    pub global_gpu_pct: f32,
    pub total_vram_used: u64,
    pub total_vram_total: u64,
    pub mem_detail: WindowsMemoryDetail,
    pub total_disk_read_rate: f64,
    pub total_disk_write_rate: f64,
    pub total_net_rx_rate: f64,
    pub total_net_tx_rate: f64,
    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetInterfaceInfo>,
    pub sensors: Vec<SensorInfo>,
    pub processes: Vec<ProcessEntry>,
}

#[derive(Debug, Clone)]
pub struct TelemetryHistory {
    pub capacity: usize,
    pub cpu_pct: VecDeque<f32>,
    pub gpu_pct: VecDeque<f32>,
    pub gpu_vram_pct: VecDeque<f32>,
    pub mem_used_pct: VecDeque<f32>,
    pub mem_standby_pct: VecDeque<f32>,
    pub disk_read_mbps: VecDeque<f32>,
    pub disk_write_mbps: VecDeque<f32>,
    pub net_rx_kbps: VecDeque<f32>,
    pub net_tx_kbps: VecDeque<f32>,
    pub hottest_temp_c: VecDeque<f32>,
    pub timestamps: VecDeque<String>,
}

impl Default for TelemetryHistory {
    fn default() -> Self {
        Self::with_capacity(HISTORY_CAPACITY)
    }
}

impl TelemetryHistory {
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            cpu_pct: VecDeque::with_capacity(cap),
            gpu_pct: VecDeque::with_capacity(cap),
            gpu_vram_pct: VecDeque::with_capacity(cap),
            mem_used_pct: VecDeque::with_capacity(cap),
            mem_standby_pct: VecDeque::with_capacity(cap),
            disk_read_mbps: VecDeque::with_capacity(cap),
            disk_write_mbps: VecDeque::with_capacity(cap),
            net_rx_kbps: VecDeque::with_capacity(cap),
            net_tx_kbps: VecDeque::with_capacity(cap),
            hottest_temp_c: VecDeque::with_capacity(cap),
            timestamps: VecDeque::with_capacity(cap),
        }
    }

    fn push_bounded<T>(buf: &mut VecDeque<T>, val: T, cap: usize) {
        if buf.len() >= cap {
            buf.pop_front();
        }
        buf.push_back(val);
    }

    pub fn push(&mut self, snap: &SystemSnapshot) {
        let cap = self.capacity;
        Self::push_bounded(&mut self.cpu_pct, snap.global_cpu_pct, cap);
        Self::push_bounded(&mut self.gpu_pct, snap.global_gpu_pct, cap);
        let vram_pct = if snap.total_vram_total == 0 {
            0.0
        } else {
            (snap.total_vram_used as f64 / snap.total_vram_total as f64 * 100.0) as f32
        };
        Self::push_bounded(&mut self.gpu_vram_pct, vram_pct, cap);
        Self::push_bounded(&mut self.mem_used_pct, snap.mem_detail.used_pct(), cap);
        Self::push_bounded(&mut self.mem_standby_pct, snap.mem_detail.standby_pct(), cap);
        Self::push_bounded(
            &mut self.disk_read_mbps,
            (snap.total_disk_read_rate / (1024.0 * 1024.0)) as f32,
            cap,
        );
        Self::push_bounded(
            &mut self.disk_write_mbps,
            (snap.total_disk_write_rate / (1024.0 * 1024.0)) as f32,
            cap,
        );
        Self::push_bounded(&mut self.net_rx_kbps, (snap.total_net_rx_rate / 1024.0) as f32, cap);
        Self::push_bounded(&mut self.net_tx_kbps, (snap.total_net_tx_rate / 1024.0) as f32, cap);
        let hottest = snap
            .sensors
            .iter()
            .map(|s| s.temperature_c)
            .filter(|t| t.is_finite() && *t > 0.0)
            .fold(0.0f32, f32::max);
        Self::push_bounded(&mut self.hottest_temp_c, hottest, cap);
        Self::push_bounded(&mut self.timestamps, snap.timestamp.clone(), cap);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedFrame {
    pub timestamp: String,
    pub cpu_pct: f32,
    pub gpu_pct: f32,
    pub mem_used_bytes: u64,
    pub mem_avail_bytes: u64,
    pub system_cache_bytes: u64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub process_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightTraceDocument {
    pub format: String,
    pub started_at: Option<String>,
    pub sample_count: usize,
    pub samples: Vec<RecordedFrame>,
}

#[derive(Debug, Clone)]
pub struct SavedTraceMeta {
    pub path: std::path::PathBuf,
    pub file_name: String,
    pub started_at: Option<String>,
    pub sample_count: usize,
}

/// Directory for saved Ophan flight traces (`%APPDATA%\Ophan\traces`).
pub fn traces_dir() -> std::path::PathBuf {
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Ophan")
        .join("traces")
}

/// Scans `%APPDATA%\Ophan\traces` and current directory for `ophan-trace-*.json` files.
pub fn list_saved_traces() -> Vec<SavedTraceMeta> {
    let mut dirs = vec![traces_dir()];
    if let Ok(cwd) = std::env::current_dir()
        && !dirs.contains(&cwd)
    {
        dirs.push(cwd);
    }

    let mut out = Vec::new();
    let mut seen_paths = HashSet::new();

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for item in entries.flatten() {
            let path = item.path();
            if !path.is_file() || !seen_paths.insert(path.clone()) {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()).map(String::from)
            else {
                continue;
            };
            if !file_name.starts_with("ophan-trace-") || !file_name.ends_with(".json") {
                continue;
            }
            if let Ok(doc) = FlightRecorder::load_json(&path) {
                out.push(SavedTraceMeta {
                    path,
                    file_name,
                    started_at: doc.started_at,
                    sample_count: doc.samples.len(),
                });
            }
        }
    }

    out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    out
}

#[derive(Debug, Default)]
pub struct FlightRecorder {
    pub is_recording: bool,
    pub started_at: Option<String>,
    pub samples: Vec<RecordedFrame>,
}

impl FlightRecorder {
    pub fn start(&mut self) {
        self.samples.clear();
        self.started_at = Some(Local::now().to_rfc3339());
        self.is_recording = true;
    }

    pub fn stop(&mut self) {
        self.is_recording = false;
    }

    pub fn record(&mut self, snap: &SystemSnapshot) {
        if !self.is_recording || self.samples.len() >= MAX_RECORDED_SAMPLES {
            return;
        }
        self.samples.push(RecordedFrame {
            timestamp: snap.timestamp.clone(),
            cpu_pct: snap.global_cpu_pct,
            gpu_pct: snap.global_gpu_pct,
            mem_used_bytes: snap.mem_detail.used_phys,
            mem_avail_bytes: snap.mem_detail.avail_phys,
            system_cache_bytes: snap.mem_detail.system_cache,
            disk_read_bps: snap.total_disk_read_rate,
            disk_write_bps: snap.total_disk_write_rate,
            net_rx_bps: snap.total_net_rx_rate,
            net_tx_bps: snap.total_net_tx_rate,
            process_count: snap.processes.len(),
        });
    }

    pub fn export_json(&self, path: &Path) -> Result<usize, String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create trace directory: {e}"))?;
        }
        let payload = FlightTraceDocument {
            format: "ophan-flight-trace-v1".into(),
            started_at: self.started_at.clone(),
            sample_count: self.samples.len(),
            samples: self.samples.clone(),
        };
        let json = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed to serialize trace: {e}"))?;
        std::fs::write(path, json)
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        Ok(self.samples.len())
    }

    pub fn load_json(path: &Path) -> Result<FlightTraceDocument, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        serde_json::from_str::<FlightTraceDocument>(&raw)
            .map_err(|e| format!("Invalid trace JSON in {}: {e}", path.display()))
    }
}

pub struct TelemetryCollector {
    sys: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    gpu_monitor: GpuMonitor,
    icon_cache: AppIconCache,
    priority_cache: HashMap<u32, Option<ProcessPriority>>,
    last_tick: Instant,
    tick_count: u64,
    host_name: String,
    os_version: String,
    kernel_version: String,
    cpu_brand: String,
    physical_cores: usize,
}

impl TelemetryCollector {
    pub fn new() -> Self {
        let mut sys = System::new_with_specifics(
            RefreshKind::new()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything())
                .with_processes(
                    ProcessRefreshKind::new()
                        .with_cpu()
                        .with_memory()
                        .with_disk_usage(),
                ),
        );
        sys.refresh_cpu_all();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();
        let components = Components::new_with_refreshed_list();

        let host_name = System::host_name().unwrap_or_else(|| "Windows-Host".into());
        let os_version = System::long_os_version().unwrap_or_else(|| "Windows".into());
        let kernel_version = System::kernel_version().unwrap_or_default();
        let cpu_brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".into());
        let physical_cores = sys.physical_core_count().unwrap_or(0);

        Self {
            sys,
            disks,
            networks,
            components,
            gpu_monitor: GpuMonitor::new(),
            icon_cache: AppIconCache::default(),
            priority_cache: HashMap::new(),
            last_tick: Instant::now(),
            tick_count: 0,
            host_name,
            os_version,
            kernel_version,
            cpu_brand,
            physical_cores,
        }
    }

    pub fn collect(&mut self) -> SystemSnapshot {
        let elapsed_secs = self.last_tick.elapsed().as_secs_f64().max(0.05);
        self.last_tick = Instant::now();
        self.tick_count = self.tick_count.wrapping_add(1);

        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::new()
                .with_cpu()
                .with_memory()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );
        if self.tick_count % 10 == 0 {
            self.disks.refresh_list();
            self.networks.refresh_list();
        }
        self.disks.refresh();
        self.networks.refresh();
        self.components.refresh();

        let cores: Vec<CpuCoreInfo> = self
            .sys
            .cpus()
            .iter()
            .enumerate()
            .map(|(index, cpu)| CpuCoreInfo {
                index,
                name: cpu.name().to_string(),
                usage_pct: cpu.cpu_usage(),
                frequency_mhz: cpu.frequency(),
            })
            .collect();

        let logical_cores = cores.len().max(1);
        let avg_cpu_freq_mhz = if cores.is_empty() {
            0
        } else {
            cores.iter().map(|c| c.frequency_mhz).sum::<u64>() / cores.len() as u64
        };

        let mut mem_detail = MemoryOptimizer::query_memory_detail();
        if mem_detail.total_phys == 0 {
            mem_detail.total_phys = self.sys.total_memory();
            mem_detail.avail_phys = self.sys.available_memory();
            mem_detail.used_phys = mem_detail.total_phys.saturating_sub(mem_detail.avail_phys);
        }

        let gpu_sample = self.gpu_monitor.collect();
        let global_gpu_pct = gpu_sample
            .adapters
            .iter()
            .map(|g| g.utilization_pct)
            .fold(0.0f32, f32::max);
        let total_vram_used: u64 = gpu_sample
            .adapters
            .iter()
            .map(|g| g.dedicated_used_bytes)
            .sum();
        let total_vram_total: u64 = gpu_sample
            .adapters
            .iter()
            .map(|g| g.dedicated_total_bytes)
            .sum();

        let mut total_disk_read_rate = 0.0f64;
        let mut total_disk_write_rate = 0.0f64;

        let refresh_priorities = self.tick_count % 5 == 1;
        if self.tick_count % 10 == 0 {
            let live_pids: HashSet<u32> = self.sys.processes().keys().map(|p| p.as_u32()).collect();
            self.priority_cache.retain(|pid, _| live_pids.contains(pid));
        }

        let windowed_pids = collect_windowed_pids();
        let icon_cache = &mut self.icon_cache;
        let priority_cache = &mut self.priority_cache;
        let processes: Vec<ProcessEntry> = self
            .sys
            .processes()
            .iter()
            .map(|(&pid, p)| {
                let pid_u32 = pid.as_u32();
                let du = p.disk_usage();
                let read_rate = du.read_bytes as f64 / elapsed_secs;
                let write_rate = du.written_bytes as f64 / elapsed_secs;
                total_disk_read_rate += read_rate;
                total_disk_write_rate += write_rate;

                let cmd_line = p
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" ");

                let exe_path = p
                    .exe()
                    .map(|e| e.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let icon = icon_cache.get_or_extract(&exe_path);

                let priority = if refresh_priorities {
                    let prio = get_priority_class(pid_u32);
                    priority_cache.insert(pid_u32, prio);
                    prio
                } else {
                    *priority_cache
                        .entry(pid_u32)
                        .or_insert_with(|| get_priority_class(pid_u32))
                };

                let gpu_pct = gpu_sample
                    .process_gpu_pct
                    .get(&pid_u32)
                    .copied()
                    .unwrap_or(0.0);
                let gpu_memory_bytes = gpu_sample
                    .process_vram_bytes
                    .get(&pid_u32)
                    .copied()
                    .unwrap_or(0);

                ProcessEntry {
                    pid: pid_u32,
                    parent_pid: p.parent().map(|pp| pp.as_u32()),
                    name: p.name().to_string_lossy().into_owned(),
                    status: format!("{:?}", p.status()),
                    priority,
                    cpu_pct: (p.cpu_usage() / logical_cores as f32).clamp(0.0, 100.0),
                    gpu_pct,
                    gpu_memory_bytes,
                    memory_bytes: p.memory(),
                    virtual_bytes: p.virtual_memory(),
                    disk_read_bytes: du.total_read_bytes,
                    disk_write_bytes: du.total_written_bytes,
                    disk_read_rate: read_rate,
                    disk_write_rate: write_rate,
                    run_time_secs: p.run_time(),
                    exe_path,
                    cmd_line,
                    has_window: windowed_pids.contains(&pid_u32),
                    icon,
                }
            })
            .collect();

        let disks: Vec<DiskInfo> = self
            .disks
            .iter()
            .map(|d| DiskInfo {
                name: d.name().to_string_lossy().into_owned(),
                mount_point: d.mount_point().to_string_lossy().into_owned(),
                fs_type: d.file_system().to_string_lossy().into_owned(),
                kind: format!("{:?}", d.kind()),
                total_bytes: d.total_space(),
                available_bytes: d.available_space(),
                is_removable: d.is_removable(),
            })
            .collect();

        let mut total_net_rx_rate = 0.0f64;
        let mut total_net_tx_rate = 0.0f64;
        let networks: Vec<NetInterfaceInfo> = self
            .networks
            .iter()
            .map(|(name, data)| {
                let rx_rate = data.received() as f64 / elapsed_secs;
                let tx_rate = data.transmitted() as f64 / elapsed_secs;
                total_net_rx_rate += rx_rate;
                total_net_tx_rate += tx_rate;
                NetInterfaceInfo {
                    name: name.clone(),
                    rx_bytes_per_sec: rx_rate,
                    tx_bytes_per_sec: tx_rate,
                    total_rx_bytes: data.total_received(),
                    total_tx_bytes: data.total_transmitted(),
                }
            })
            .collect();

        let mut sensors: Vec<SensorInfo> = self
            .components
            .iter()
            .map(|c| SensorInfo {
                label: c.label().to_string(),
                temperature_c: c.temperature(),
                max_c: c.max(),
                critical_c: c.critical(),
            })
            .collect();

        for gpu in &gpu_sample.adapters {
            if let Some(temp) = gpu.temperature_c {
                sensors.push(SensorInfo {
                    label: format!("GPU Core ({})", gpu.name),
                    temperature_c: temp,
                    max_c: temp,
                    critical_c: Some(95.0),
                });
            }
        }

        SystemSnapshot {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            host_name: self.host_name.clone(),
            os_version: self.os_version.clone(),
            kernel_version: self.kernel_version.clone(),
            uptime_secs: System::uptime(),
            cpu_brand: self.cpu_brand.clone(),
            physical_cores: self.physical_cores,
            logical_cores,
            global_cpu_pct: self.sys.global_cpu_usage(),
            avg_cpu_freq_mhz,
            cores,
            gpus: gpu_sample.adapters,
            global_gpu_pct,
            total_vram_used,
            total_vram_total,
            mem_detail,
            total_disk_read_rate,
            total_disk_write_rate,
            total_net_rx_rate,
            total_net_tx_rate,
            disks,
            networks,
            sensors,
            processes,
        }
    }
}

fn matches_filter(p: &ProcessEntry, query_lower: &str, filter: ProcessFilterMode) -> bool {
    let filter_ok = match filter {
        ProcessFilterMode::All => true,
        ProcessFilterMode::HighCpu => p.cpu_pct >= 1.0,
        ProcessFilterMode::HighGpu => {
            p.gpu_pct >= 0.5 || p.gpu_memory_bytes >= 64 * 1024 * 1024
        }
        ProcessFilterMode::HighMemory => p.memory_bytes >= 150 * 1024 * 1024,
        ProcessFilterMode::ActiveDisk => p.total_disk_rate() >= 1024.0,
    };
    if !filter_ok {
        return false;
    }
    if query_lower.is_empty() {
        return true;
    }
    p.name.to_ascii_lowercase().contains(query_lower)
        || p.pid.to_string().contains(query_lower)
        || p.exe_path.to_ascii_lowercase().contains(query_lower)
}

fn compare_procs(a: &ProcessEntry, b: &ProcessEntry, key: ProcessSortKey, dir: SortDir) -> std::cmp::Ordering {
    let ord = match key {
        ProcessSortKey::Name => a
            .name
            .bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.name.bytes().map(|c| c.to_ascii_lowercase())),
        ProcessSortKey::Pid => a.pid.cmp(&b.pid),
        ProcessSortKey::Status => a.status.cmp(&b.status),
        ProcessSortKey::Priority => a
            .priority
            .map(|p| p.rank() as i8)
            .unwrap_or(-1)
            .cmp(&b.priority.map(|p| p.rank() as i8).unwrap_or(-1)),
        ProcessSortKey::Cpu => a
            .cpu_pct
            .partial_cmp(&b.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal),
        ProcessSortKey::Gpu => a
            .gpu_pct
            .partial_cmp(&b.gpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.gpu_memory_bytes.cmp(&b.gpu_memory_bytes)),
        ProcessSortKey::Memory => a.memory_bytes.cmp(&b.memory_bytes),
        ProcessSortKey::Disk => a
            .total_disk_rate()
            .partial_cmp(&b.total_disk_rate())
            .unwrap_or(std::cmp::Ordering::Equal),
    };
    let ord = ord.then_with(|| a.pid.cmp(&b.pid));
    match dir {
        SortDir::Asc => ord,
        SortDir::Desc => ord.reverse(),
    }
}

fn compare_with_pin(
    a: &ProcessEntry,
    b: &ProcessEntry,
    key: ProcessSortKey,
    dir: SortDir,
    pinned_order: Option<&HashMap<u32, usize>>,
) -> std::cmp::Ordering {
    if let Some(order) = pinned_order {
        let ra = order.get(&a.pid).copied().unwrap_or(usize::MAX);
        let rb = order.get(&b.pid).copied().unwrap_or(usize::MAX);
        if ra != rb {
            return ra.cmp(&rb);
        }
    }
    compare_procs(a, b, key, dir)
}

/// Builds either a flat sorted process list or a unified parent-child process tree.
/// Tree mode defaults to collapsed unless a PID is in `expanded_pids` or an active filter expands matches.
/// When `pinned_order` is provided, existing rows preserve their display order across refreshes.
pub fn build_display_rows(
    processes: &[ProcessEntry],
    search: &str,
    filter: ProcessFilterMode,
    sort_key: ProcessSortKey,
    sort_dir: SortDir,
    view_mode: ProcessViewMode,
    expanded_pids: &HashSet<u32>,
    pinned_order: Option<&HashMap<u32, usize>>,
) -> Vec<DisplayProcessRow> {
    let query_lower = search.trim().to_ascii_lowercase();
    let has_active_filter = !query_lower.is_empty() || filter != ProcessFilterMode::All;

    if view_mode == ProcessViewMode::Flat {
        let mut filtered: Vec<ProcessEntry> = processes
            .iter()
            .filter(|p| matches_filter(p, &query_lower, filter))
            .cloned()
            .collect();
        filtered.sort_by(|a, b| compare_with_pin(a, b, sort_key, sort_dir, pinned_order));
        return filtered
            .into_iter()
            .map(|entry| DisplayProcessRow {
                entry,
                depth: 0,
                has_children: false,
                child_count: 0,
                is_expanded: false,
            })
            .collect();
    }

    let mut by_pid: HashMap<u32, &ProcessEntry> = HashMap::with_capacity(processes.len());
    for p in processes {
        by_pid.insert(p.pid, p);
    }

    let valid_parent_pid = |pid: u32, check_pool: Option<&HashSet<u32>>| -> Option<u32> {
        let node = by_pid.get(&pid)?;
        let ppid = node.parent_pid?;
        if ppid == pid {
            return None;
        }
        if let Some(pool) = check_pool
            && !pool.contains(&ppid)
        {
            return None;
        }
        let parent = by_pid.get(&ppid)?;
        // Windows reuses exited session-0 launcher PIDs; a younger process cannot be a true parent.
        if node.run_time_secs > 0
            && parent.run_time_secs > 0
            && parent.run_time_secs + 2 < node.run_time_secs
        {
            return None;
        }
        // Detach windowed GUI apps launched by a different executable (e.g. explorer.exe) as roots.
        if node.has_window && !node.name.eq_ignore_ascii_case(&parent.name) {
            return None;
        }
        Some(ppid)
    };

    let visible_pids: HashSet<u32> = if !has_active_filter {
        by_pid.keys().copied().collect()
    } else {
        let mut keep = HashSet::new();
        for p in processes {
            if matches_filter(p, &query_lower, filter) {
                let mut curr = Some(p.pid);
                let mut hops = 0usize;
                while let Some(pid) = curr {
                    if !keep.insert(pid) || hops > 256 {
                        break;
                    }
                    hops += 1;
                    curr = valid_parent_pid(pid, None);
                }
            }
        }
        keep
    };

    let mut parent_of: HashMap<u32, u32> = HashMap::with_capacity(visible_pids.len());
    for &pid in &visible_pids {
        if let Some(ppid) = valid_parent_pid(pid, Some(&visible_pids)) {
            parent_of.insert(pid, ppid);
        }
    }

    // Break any remaining parent_pid cycle deterministically (e.g. when run_time_secs is 0
    // on both processes or timestamps coincide) so zero processes can ever become unreachable.
    let mut ordered_pids: Vec<u32> = visible_pids.iter().copied().collect();
    ordered_pids.sort_unstable();
    let mut visit_state: HashMap<u32, u8> = HashMap::with_capacity(ordered_pids.len());
    let mut path: Vec<u32> = Vec::new();
    for start in ordered_pids {
        if visit_state.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        path.clear();
        let mut curr = Some(start);
        while let Some(pid) = curr {
            let st = visit_state.get(&pid).copied().unwrap_or(0);
            if st == 2 {
                break;
            }
            if st == 1 {
                if let Some(cycle_pos) = path.iter().position(|&p| p == pid) {
                    let break_pid = path[cycle_pos..]
                        .iter()
                        .copied()
                        .min_by_key(|p| (std::cmp::Reverse(by_pid[p].run_time_secs), *p))
                        .unwrap_or(pid);
                    parent_of.remove(&break_pid);
                }
                break;
            }
            visit_state.insert(pid, 1);
            path.push(pid);
            curr = parent_of.get(&pid).copied();
        }
        for &p in &path {
            visit_state.insert(p, 2);
        }
    }

    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut roots: Vec<u32> = Vec::new();

    for &pid in &visible_pids {
        if let Some(parent) = parent_of.get(&pid).copied() {
            children.entry(parent).or_default().push(pid);
        } else {
            roots.push(pid);
        }
    }

    struct SubtreeSummary {
        descendant_count: usize,
        aggregated: ProcessEntry,
    }

    fn compute_summary(
        pid: u32,
        depth: usize,
        by_pid: &HashMap<u32, &ProcessEntry>,
        children: &HashMap<u32, Vec<u32>>,
        visiting: &mut HashSet<u32>,
        out: &mut HashMap<u32, SubtreeSummary>,
    ) {
        if out.contains_key(&pid) || !visiting.insert(pid) || depth > 256 {
            return;
        }
        let base = by_pid[&pid];
        let mut descendant_count = 0usize;
        let mut cpu_sum = base.cpu_pct;
        let mut gpu_sum = base.gpu_pct;
        let mut gpu_mem = base.gpu_memory_bytes;
        let mut mem = base.memory_bytes;
        let mut virt = base.virtual_bytes;
        let mut disk_r = base.disk_read_bytes;
        let mut disk_w = base.disk_write_bytes;
        let mut disk_r_rate = base.disk_read_rate;
        let mut disk_w_rate = base.disk_write_rate;

        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                compute_summary(kid, depth + 1, by_pid, children, visiting, out);
                if let Some(sub) = out.get(&kid) {
                    descendant_count += 1 + sub.descendant_count;
                    cpu_sum += sub.aggregated.cpu_pct;
                    gpu_sum += sub.aggregated.gpu_pct;
                    gpu_mem = gpu_mem.saturating_add(sub.aggregated.gpu_memory_bytes);
                    mem = mem.saturating_add(sub.aggregated.memory_bytes);
                    virt = virt.saturating_add(sub.aggregated.virtual_bytes);
                    disk_r = disk_r.saturating_add(sub.aggregated.disk_read_bytes);
                    disk_w = disk_w.saturating_add(sub.aggregated.disk_write_bytes);
                    disk_r_rate += sub.aggregated.disk_read_rate;
                    disk_w_rate += sub.aggregated.disk_write_rate;
                }
            }
        }

        visiting.remove(&pid);
        let mut aggregated = base.clone();
        aggregated.cpu_pct = cpu_sum.clamp(0.0, 100.0);
        aggregated.gpu_pct = gpu_sum.clamp(0.0, 100.0);
        aggregated.gpu_memory_bytes = gpu_mem;
        aggregated.memory_bytes = mem;
        aggregated.virtual_bytes = virt;
        aggregated.disk_read_bytes = disk_r;
        aggregated.disk_write_bytes = disk_w;
        aggregated.disk_read_rate = disk_r_rate;
        aggregated.disk_write_rate = disk_w_rate;

        out.insert(
            pid,
            SubtreeSummary {
                descendant_count,
                aggregated,
            },
        );
    }

    let mut summaries: HashMap<u32, SubtreeSummary> = HashMap::with_capacity(visible_pids.len());
    let mut visiting = HashSet::new();
    for &root in &roots {
        compute_summary(root, 0, &by_pid, &children, &mut visiting, &mut summaries);
    }

    let display_entry = |pid: u32| -> &ProcessEntry {
        let has_kids = children.get(&pid).is_some_and(|k| !k.is_empty());
        let is_exp = has_kids && (has_active_filter || expanded_pids.contains(&pid));
        if has_kids && !is_exp {
            summaries
                .get(&pid)
                .map(|s| &s.aggregated)
                .unwrap_or_else(|| by_pid[&pid])
        } else {
            by_pid[&pid]
        }
    };

    roots.sort_by(|a, b| {
        compare_with_pin(
            display_entry(*a),
            display_entry(*b),
            sort_key,
            sort_dir,
            pinned_order,
        )
    });
    for list in children.values_mut() {
        list.sort_by(|a, b| {
            compare_with_pin(
                by_pid[a],
                by_pid[b],
                sort_key,
                sort_dir,
                pinned_order,
            )
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        pid: u32,
        depth: usize,
        by_pid: &HashMap<u32, &ProcessEntry>,
        children: &HashMap<u32, Vec<u32>>,
        summaries: &HashMap<u32, SubtreeSummary>,
        expanded_pids: &HashSet<u32>,
        force_expand: bool,
        visited: &mut HashSet<u32>,
        rows: &mut Vec<DisplayProcessRow>,
    ) {
        if !visited.insert(pid) || depth > 256 {
            return;
        }
        let Some(&base_entry) = by_pid.get(&pid) else {
            return;
        };
        let kids = children.get(&pid);
        let direct_count = kids.map_or(0, Vec::len);
        let has_children = direct_count > 0;
        let is_expanded = has_children && (force_expand || expanded_pids.contains(&pid));

        let (entry, child_count) = if has_children && !is_expanded {
            if let Some(sub) = summaries.get(&pid) {
                (sub.aggregated.clone(), sub.descendant_count)
            } else {
                (base_entry.clone(), direct_count)
            }
        } else {
            (base_entry.clone(), direct_count)
        };

        rows.push(DisplayProcessRow {
            entry,
            depth,
            has_children,
            child_count,
            is_expanded,
        });

        if is_expanded
            && let Some(kids) = kids
        {
            for &kid in kids {
                walk(
                    kid,
                    depth + 1,
                    by_pid,
                    children,
                    summaries,
                    expanded_pids,
                    force_expand,
                    visited,
                    rows,
                );
            }
        }
    }

    let mut rows = Vec::with_capacity(visible_pids.len());
    let mut visited = HashSet::with_capacity(visible_pids.len());

    for root in roots {
        walk(
            root,
            0,
            &by_pid,
            &children,
            &summaries,
            expanded_pids,
            has_active_filter,
            &mut visited,
            &mut rows,
        );
    }

    rows
}
