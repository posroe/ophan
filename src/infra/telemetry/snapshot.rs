//! Snapshot types produced by one telemetry sample.

use std::sync::Arc;

use gpui_kit::RenderImage;
use serde::Serialize;

use super::super::gpu::GpuAdapterInfo;
use super::super::memory_optimizer::MemoryDetail;
use super::super::process_control::ProcessPriority;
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
    pub mem_detail: MemoryDetail,
    pub total_disk_read_rate: f64,
    pub total_disk_write_rate: f64,
    pub total_net_rx_rate: f64,
    pub total_net_tx_rate: f64,
    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetInterfaceInfo>,
    pub sensors: Vec<SensorInfo>,
    pub processes: Vec<ProcessEntry>,
}
