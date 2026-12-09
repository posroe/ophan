//! Flight traces: live recorder buffer, JSON export/import, and saved trace files.

use chrono::Local;
use gpui_kit::{
    Context, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use crate::features::telemetry::{FlightRecorder, FlightTraceDocument, list_saved_traces};
use crate::shared::paths::traces_dir;

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn export_flight_trace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filename = format!("ophan-trace-{}.json", Local::now().format("%Y%m%d-%H%M%S"));
        let path = traces_dir().join(&filename);
        match self.recorder.export_json(&path) {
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
    pub(crate) fn refresh_saved_traces(&mut self, cx: &mut Context<Self>) {
        self.saved_traces = list_saved_traces();
        cx.notify();
    }

    pub(crate) fn load_trace_file(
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
                self.loaded_trace = Some((label, doc));
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub(crate) fn load_live_buffer_trace(&mut self, cx: &mut Context<Self>) {
        if self.recorder.samples.is_empty() {
            self.loaded_trace = None;
        } else {
            self.loaded_trace = Some((
                "Live recorder buffer".into(),
                FlightTraceDocument {
                    format: "ophan-flight-trace-v1".into(),
                    started_at: self.recorder.started_at.clone(),
                    sample_count: self.recorder.samples.len(),
                    samples: self.recorder.samples.clone(),
                },
            ));
        }
        cx.notify();
    }

    pub(crate) fn delete_trace_file(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match std::fs::remove_file(&path) {
            Ok(()) => {
                if let Some((label, _)) = &self.loaded_trace
                    && path.file_name().and_then(|s| s.to_str()) == Some(label.as_str())
                {
                    self.loaded_trace = None;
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
    pub(crate) fn clear_recorder_buffer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recorder.samples.clear();
        self.recorder.started_at = None;
        if self
            .loaded_trace
            .as_ref()
            .is_some_and(|(label, _)| label == "Live recorder buffer")
        {
            self.loaded_trace = None;
        }
        window.push_notification(
            (NotificationType::Info, "Cleared recorded telemetry buffer"),
            cx,
        );
        cx.notify();
    }
}
