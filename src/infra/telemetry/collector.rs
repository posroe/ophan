//! Samples the host with `sysinfo`, GPU, and process-control backends into snapshots.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use chrono::Local;
use sysinfo::{
    Components, CpuRefreshKind, Disks, MemoryRefreshKind, Networks, ProcessRefreshKind,
    ProcessesToUpdate, RefreshKind, System, UpdateKind,
};

use super::super::app_icon::AppIconCache;
use super::super::gpu::GpuMonitor;
use super::super::memory_optimizer::MemoryOptimizer;
use super::super::process_control::{ProcessPriority, collect_windowed_pids, get_priority_class};
use super::snapshot::{
    CpuCoreInfo, DiskInfo, NetInterfaceInfo, ProcessEntry, SensorInfo, SystemSnapshot,
};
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

        let host_name = System::host_name().unwrap_or_else(|| "Unknown host".into());
        let os_version = System::long_os_version().unwrap_or_else(|| "Unknown".into());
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
