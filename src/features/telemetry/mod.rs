//! Telemetry workspace: host samples, channel views, and recorded history.

pub mod components;
pub mod data;
pub mod view;

pub use data::*;

use crate::shared::platform::Capabilities;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelemetryChannel {
    Cpu,
    Memory,
    Gpu,
    Storage,
    Network,
    Thermals,
}

impl TelemetryChannel {
    pub const ALL: [TelemetryChannel; 6] = [
        Self::Cpu,
        Self::Memory,
        Self::Gpu,
        Self::Storage,
        Self::Network,
        Self::Thermals,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Gpu => "GPU",
            Self::Storage => "Storage",
            Self::Network => "Network",
            Self::Thermals => "Thermals",
        }
    }

    pub fn is_supported(self, caps: Capabilities) -> bool {
        match self {
            Self::Gpu => caps.gpu_engines,
            Self::Thermals => caps.thermals,
            Self::Cpu | Self::Memory | Self::Storage | Self::Network => true,
        }
    }
}
