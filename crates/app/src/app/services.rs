//! `OphanApp`'s wiring for the services workspace.

use gpui_kit::{Context, Window};

use ophan_services::{ServicesHost, ServicesState};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use ophan_tasks::TasksHost;

impl ServicesHost for OphanApp {
    fn services(&self) -> &ServicesState {
        &self.services
    }

    fn services_mut(&mut self) -> &mut ServicesState {
        &mut self.services
    }

    fn is_elevated(&self) -> bool {
        self.snapshot.mem_detail.is_elevated
    }

    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.select_process(pid, window, cx);
        self.active_workspace = Workspace::Tasks;
        cx.notify();
    }
}
