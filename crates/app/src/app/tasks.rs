//! `OphanApp`'s wiring for the task workspace.

use gpui_kit::{Context, Window};

use ophan_tasks::{TasksHost, TasksState};
use ophan_telemetry::{SystemSnapshot, TelemetryChannel};

use crate::app::{OphanApp, Workspace};

impl TasksHost for OphanApp {
    fn tasks(&self) -> &TasksState {
        &self.tasks
    }

    fn tasks_mut(&mut self) -> &mut TasksState {
        &mut self.tasks
    }

    fn snapshot_mut(&mut self) -> &mut SystemSnapshot {
        &mut self.snapshot
    }

    fn open_kill_modal(
        &self,
        pid: u32,
        name: String,
        mem_bytes: u64,
        is_tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::app::modals::open_kill_modal(self, pid, name, mem_bytes, is_tree, window, cx);
    }

    fn open_process_sheet(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        crate::app::modals::open_process_sheet(self, pid, window, cx);
    }

    fn open_telemetry(&mut self, channel: TelemetryChannel) {
        self.active_workspace = Workspace::Telemetry;
        self.telemetry_channel = channel;
    }
}
