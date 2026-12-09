//! Fixed-capacity rolling history backing every sparkline and graph.

use std::collections::VecDeque;

use super::snapshot::SystemSnapshot;
/// Number of samples kept in the live telemetry rolling window.
pub const HISTORY_CAPACITY: usize = 90;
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
        Self::push_bounded(
            &mut self.mem_standby_pct,
            snap.mem_detail.standby_pct(),
            cap,
        );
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
        Self::push_bounded(
            &mut self.net_rx_kbps,
            (snap.total_net_rx_rate / 1024.0) as f32,
            cap,
        );
        Self::push_bounded(
            &mut self.net_tx_kbps,
            (snap.total_net_tx_rate / 1024.0) as f32,
            cap,
        );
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
