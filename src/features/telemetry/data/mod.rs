//! Host telemetry: snapshot types, sampling, rolling history, and flight traces.

mod collector;
mod history;
mod process_list;
mod recorder;
mod snapshot;

pub use collector::TelemetryCollector;
pub use history::TelemetryHistory;
pub use process_list::{
    DisplayProcessRow, ProcessFilterMode, ProcessSortKey, ProcessViewMode, build_display_rows,
};
pub use recorder::{
    FlightRecorder, FlightTraceDocument, RecordedFrame, SavedTraceMeta, list_saved_traces,
};
pub use snapshot::{
    CpuCoreInfo, DiskInfo, NetInterfaceInfo, ProcessEntry, SensorInfo, SystemSnapshot,
};
