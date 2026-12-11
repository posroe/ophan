//! `OphanApp`'s wiring for the memory workspace.

use gpui_kit::{Context, Window};

use ophan_memory::{MemoryDetail, MemoryHost, MemoryState, TopRamProcess};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use ophan_tasks::TasksHost;

impl MemoryHost for OphanApp {
    fn memory(&self) -> &MemoryState {
        &self.memory
    }

    fn memory_mut(&mut self) -> &mut MemoryState {
        &mut self.memory
    }

    fn mem_detail(&self) -> &MemoryDetail {
        &self.snapshot.mem_detail
    }

    fn set_mem_detail(&mut self, detail: MemoryDetail) {
        self.snapshot.mem_detail = detail;
    }

    fn global_cpu_pct(&self) -> f32 {
        self.snapshot.global_cpu_pct
    }

    fn top_ram(&self) -> Vec<TopRamProcess> {
        self.tasks
            .cached_top_ram
            .iter()
            .map(|proc| TopRamProcess {
                pid: proc.pid,
                name: proc.name.clone(),
                memory_bytes: proc.memory_bytes,
                icon: proc.icon.clone(),
            })
            .collect()
    }

    fn save_settings(&mut self) {
        OphanApp::save_settings(self);
    }

    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.select_process(pid, window, cx);
        self.active_workspace = Workspace::Tasks;
        cx.notify();
    }

    fn trim_process(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.trim_process_ws(pid, window, cx);
    }
}
