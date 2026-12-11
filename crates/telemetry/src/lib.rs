//! Host telemetry: snapshot types, sampling, rolling history, and flight traces.

pub mod collector;
pub mod components;
pub mod history;
pub mod host;
pub mod process_list;
pub mod recorder;
pub mod snapshot;
pub mod view;

pub use collector::TelemetryCollector;
pub use history::TelemetryHistory;
pub use host::TelemetryHost;
pub use process_list::{
    DisplayProcessRow, ProcessFilterMode, ProcessSortKey, ProcessViewMode, build_display_rows,
};
pub use recorder::{
    FlightRecorder, FlightTraceDocument, RecordedFrame, SavedTraceMeta, list_saved_traces,
};
pub use snapshot::{
    CpuCoreInfo, DiskInfo, NetInterfaceInfo, ProcessEntry, SensorInfo, SystemSnapshot,
};

use ophan_platform::Capabilities;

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
