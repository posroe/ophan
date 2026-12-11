//! Flight traces state and actions: live recorder buffer, JSON export/import, saved files.

use chrono::Local;
use gpui_kit::{
    Context, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use ophan_core::paths::traces_dir;
use ophan_telemetry::{FlightRecorder, FlightTraceDocument, SavedTraceMeta, list_saved_traces};

/// Everything the traces workspace owns, grouped so it can leave the app entity.
#[derive(Default)]
pub struct TracesState {
    pub saved_traces: Vec<SavedTraceMeta>,
    pub loaded_trace: Option<(String, FlightTraceDocument)>,
}

/// What the traces workspace needs from the app that hosts it.
pub trait TracesHost: 'static + Sized {
    fn traces(&self) -> &TracesState;
    fn traces_mut(&mut self) -> &mut TracesState;

    /// The shared sampling buffer, which the app keeps feeding.
    fn recorder(&self) -> &FlightRecorder;
    fn recorder_mut(&mut self) -> &mut FlightRecorder;

    fn export_flight_trace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filename = format!("ophan-trace-{}.json", Local::now().format("%Y%m%d-%H%M%S"));
        let path = traces_dir().join(&filename);
        match self.recorder().export_json(&path) {
            Ok(n) => {
                self.refresh_saved_traces(cx);
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!("Exported {n} frames to {}", path.display()),
                    ),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    fn refresh_saved_traces(&mut self, cx: &mut Context<Self>) {
        self.traces_mut().saved_traces = list_saved_traces();
        cx.notify();
    }

    fn load_trace_file(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match FlightRecorder::load_json(&path) {
            Ok(doc) => {
                let label = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Trace")
                    .to_string();
                self.traces_mut().loaded_trace = Some((label, doc));
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    fn load_live_buffer_trace(&mut self, cx: &mut Context<Self>) {
        let recorder = self.recorder();
        let loaded = if recorder.samples.is_empty() {
            None
        } else {
            Some((
                "Live recorder buffer".into(),
                FlightTraceDocument {
                    format: "ophan-flight-trace-v1".into(),
                    started_at: recorder.started_at.clone(),
                    sample_count: recorder.samples.len(),
                    samples: recorder.samples.clone(),
                },
            ))
        };
        self.traces_mut().loaded_trace = loaded;
        cx.notify();
    }

    fn delete_trace_file(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match std::fs::remove_file(&path) {
            Ok(()) => {
                let state = self.traces_mut();
                if let Some((label, _)) = &state.loaded_trace
                    && path.file_name().and_then(|s| s.to_str()) == Some(label.as_str())
                {
                    state.loaded_trace = None;
                }
                self.refresh_saved_traces(cx);
                window.push_notification((NotificationType::Info, "Deleted trace file"), cx);
            }
            Err(err) => window.push_notification(
                (
                    NotificationType::Error,
                    format!("Failed to delete trace: {err}"),
                ),
                cx,
            ),
        }
    }

    fn clear_recorder_buffer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let recorder = self.recorder_mut();
        recorder.samples.clear();
        recorder.started_at = None;
        let state = self.traces_mut();
        if state
            .loaded_trace
            .as_ref()
            .is_some_and(|(label, _)| label == "Live recorder buffer")
        {
            state.loaded_trace = None;
        }
        window.push_notification(
            (NotificationType::Info, "Cleared recorded telemetry buffer"),
            cx,
        );
        cx.notify();
    }
}
