//! `OphanApp`'s wiring for the startup workspace.

use gpui_kit::{Context, Window};

use ophan_startup::{StartupHost, StartupState};

use crate::app::OphanApp;

impl StartupHost for OphanApp {
    fn startup(&self) -> &StartupState {
        &self.startup
    }

    fn startup_mut(&mut self) -> &mut StartupState {
        &mut self.startup
    }

    fn is_elevated(&self) -> bool {
        self.snapshot.mem_detail.is_elevated
    }

    fn open_startup_sheet(&self, entry_id: String, window: &mut Window, cx: &mut Context<Self>) {
        crate::app::modals::open_startup_sheet(self, entry_id, window, cx);
    }
}
