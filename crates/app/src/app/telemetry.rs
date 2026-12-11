//! `OphanApp`'s wiring for the telemetry workspace.

use ophan_memory::AutoOptimizeConfig;
use ophan_telemetry::{SystemSnapshot, TelemetryChannel, TelemetryHistory, TelemetryHost};

use crate::app::OphanApp;

impl TelemetryHost for OphanApp {
    fn snapshot(&self) -> &SystemSnapshot {
        &self.snapshot
    }

    fn history(&self) -> &TelemetryHistory {
        &self.history
    }

    fn telemetry_channel(&self) -> TelemetryChannel {
        self.telemetry_channel
    }

    fn set_telemetry_channel(&mut self, channel: TelemetryChannel) {
        self.telemetry_channel = channel;
    }

    fn selected_gpu_idx(&self) -> usize {
        self.selected_gpu_idx
    }

    fn set_selected_gpu_idx(&mut self, idx: usize) {
        self.selected_gpu_idx = idx;
    }

    fn auto_optimize(&self) -> &AutoOptimizeConfig {
        &self.memory.auto_opt
    }
}
