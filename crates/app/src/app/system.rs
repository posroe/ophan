//! `OphanApp`'s wiring for the system workbench.

use ophan_system::{SystemHost, SystemSection};

use crate::app::OphanApp;

impl SystemHost for OphanApp {
    fn system_section(&self) -> SystemSection {
        self.system_section
    }

    fn set_system_section(&mut self, section: SystemSection) {
        self.system_section = section;
    }
}
