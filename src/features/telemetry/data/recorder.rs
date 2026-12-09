//! Flight recorder: bounded in-memory capture, JSON export/import, and trace discovery.

use std::collections::HashSet;
use std::path::Path;

use chrono::Local;
use serde::{Deserialize, Serialize};

use super::snapshot::SystemSnapshot;
/// Maximum samples stored in an active Flight Recorder session.
pub const MAX_RECORDED_SAMPLES: usize = 3600;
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

/// Scans the traces directory and current directory for `ophan-trace-*.json` files.
pub fn list_saved_traces() -> Vec<SavedTraceMeta> {
    let mut dirs = vec![crate::shared::paths::traces_dir()];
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
