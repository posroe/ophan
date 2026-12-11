//! What the telemetry views need from the app that hosts them.

use ophan_memory::AutoOptimizeConfig;

use crate::{SystemSnapshot, TelemetryChannel, TelemetryHistory};

pub trait TelemetryHost: 'static + Sized {
    fn snapshot(&self) -> &SystemSnapshot;
    fn history(&self) -> &TelemetryHistory;
    fn telemetry_channel(&self) -> TelemetryChannel;
    fn set_telemetry_channel(&mut self, channel: TelemetryChannel);
    fn selected_gpu_idx(&self) -> usize;
    fn set_selected_gpu_idx(&mut self, idx: usize);
    /// The optimizer settings, which set the memory pressure threshold line.
    fn auto_optimize(&self) -> &AutoOptimizeConfig;
}
