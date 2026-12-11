use std::collections::HashMap;

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuEngineUsage {
    pub name: String,
    pub utilization_pct: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuAdapterInfo {
    pub index: usize,
    pub name: String,
    pub vendor: String,
    pub luid_high: i32,
    pub luid_low: u32,
    pub utilization_pct: f32,
    pub dedicated_used_bytes: u64,
    pub dedicated_total_bytes: u64,
    pub shared_used_bytes: u64,
    pub shared_total_bytes: u64,
    pub engines: Vec<GpuEngineUsage>,
    pub temperature_c: Option<f32>,
    pub graphics_clock_mhz: Option<u32>,
    pub memory_clock_mhz: Option<u32>,
    pub power_watts: Option<f32>,
    pub fan_speed_pct: Option<u32>,
}

impl GpuAdapterInfo {
    pub fn vram_used_pct(&self) -> f32 {
        if self.dedicated_total_bytes == 0 {
            0.0
        } else {
            (self.dedicated_used_bytes as f64 / self.dedicated_total_bytes as f64 * 100.0)
                .clamp(0.0, 100.0) as f32
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GpuSample {
    pub adapters: Vec<GpuAdapterInfo>,
    pub process_gpu_pct: HashMap<u32, f32>,
    pub process_vram_bytes: HashMap<u32, u64>,
}

// ============================================================================
// Pure PDH instance string parsers (unit-testable without hardware/COM)
// ============================================================================

/// Extracts PID from PDH GPU instance names such as
/// `pid_1234_luid_0x00000000_0x00012ABC_phys_0_eng_0_engtype_3D`.
pub fn parse_gpu_instance_pid(instance: &str) -> Option<u32> {
    let rest = instance.strip_prefix("pid_")?;
    let end = rest.find('_').unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

/// Extracts `(luid_high, luid_low)` from PDH GPU instance names containing
/// `luid_0xHHHHHHHH_0xLLLLLLLL`.
pub fn parse_gpu_instance_luid(instance: &str) -> Option<(i32, u32)> {
    let idx = instance.find("luid_")?;
    let after = &instance[idx + 5..];
    let mut parts = after.split('_');
    let hi_str = parts.next()?;
    let lo_str = parts.next()?;
    let hi_u32 = parse_hex_u32(hi_str)?;
    let lo_u32 = parse_hex_u32(lo_str)?;
    Some((hi_u32 as i32, lo_u32))
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    let stripped = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u32::from_str_radix(stripped, 16).ok()
}

/// Extracts and formats the engine name from PDH GPU Engine instance names.
pub fn parse_gpu_instance_engine(instance: &str) -> Option<String> {
    if let Some(idx) = instance.find("engtype_") {
        let raw = &instance[idx + 8..];
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(humanize_engine_name(trimmed));
        }
    }
    if let Some(idx) = instance.find("_eng_") {
        let after = &instance[idx + 5..];
        let num = after.split('_').next().unwrap_or("");
        if !num.is_empty() {
            return Some(format!("Engine {num}"));
        }
    }
    None
}

fn humanize_engine_name(raw: &str) -> String {
    match raw {
        "3D" => "3D".to_string(),
        "Copy" => "Copy".to_string(),
        "Compute" => "Compute".to_string(),
        "VideoDecode" => "Video Decode".to_string(),
        "VideoEncode" => "Video Encode".to_string(),
        "VideoProcessing" => "Video Processing".to_string(),
        "VideoCodec" => "Video Codec".to_string(),
        "HighPriority3D" => "High Priority 3D".to_string(),
        "HighPriorityCompute" => "High Priority Compute".to_string(),
        "Security" => "Security".to_string(),
        "VR" => "VR".to_string(),
        "GDI" | "GdiRender" => "GDI Render".to_string(),
        other => other.replace('_', " "),
    }
}

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::GpuMonitor;

#[cfg(not(windows))]
pub struct GpuMonitor;

#[cfg(not(windows))]
impl GpuMonitor {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&mut self) -> GpuSample {
        GpuSample::default()
    }
}
