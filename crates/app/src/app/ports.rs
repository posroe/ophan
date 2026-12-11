//! `OphanApp`'s wiring for the ports workspace.

use std::collections::HashMap;

use gpui_kit::{Context, Window};

use ophan_ports::{PortsHost, PortsState};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use ophan_tasks::TasksHost;

impl PortsHost for OphanApp {
    fn ports(&self) -> &PortsState {
        &self.ports
    }

    fn ports_mut(&mut self) -> &mut PortsState {
        &mut self.ports
    }

    fn process_name_map(&self) -> HashMap<u32, String> {
        OphanApp::process_name_map(self)
    }

    fn process_memory_bytes(&self, pid: u32) -> u64 {
        self.snapshot
            .processes
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.memory_bytes)
            .unwrap_or(0)
    }

    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.select_process(pid, window, cx);
        self.active_workspace = Workspace::Tasks;
        cx.notify();
    }

    fn open_kill(
        &self,
        pid: u32,
        name: String,
        memory: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_kill_modal(pid, name, memory, false, window, cx);
    }
}
