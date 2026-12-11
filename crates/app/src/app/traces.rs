//! `OphanApp`'s wiring for the traces workspace.

use ophan_telemetry::FlightRecorder;
use ophan_traces::{TracesHost, TracesState};

use crate::app::OphanApp;

impl TracesHost for OphanApp {
    fn traces(&self) -> &TracesState {
        &self.traces
    }

    fn traces_mut(&mut self) -> &mut TracesState {
        &mut self.traces
    }

    fn recorder(&self) -> &FlightRecorder {
        &self.recorder
    }

    fn recorder_mut(&mut self) -> &mut FlightRecorder {
        &mut self.recorder
    }
}
