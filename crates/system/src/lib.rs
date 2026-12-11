//! System workspace: memory console, flight traces, preferences, and host info.

pub mod view;

use ophan_memory::MemoryHost;
use ophan_platform::Capabilities;
use ophan_settings::SettingsHost;
use ophan_traces::TracesHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemSection {
    Memory,
    Traces,
    Preferences,
    About,
}

impl SystemSection {
    pub const ALL: [SystemSection; 4] =
        [Self::Memory, Self::Traces, Self::Preferences, Self::About];

    pub fn label(self) -> &'static str {
        match self {
            Self::Memory => "Memory",
            Self::Traces => "Traces",
            Self::Preferences => "Preferences",
            Self::About => "System & Shortcuts",
        }
    }

    pub fn is_supported(self, caps: Capabilities) -> bool {
        match self {
            Self::Memory => caps.memory_optimizer,
            Self::Traces | Self::Preferences | Self::About => true,
        }
    }
}

/// What the system workbench needs from the app that hosts it.
pub trait SystemHost: SettingsHost + TracesHost + MemoryHost + 'static + Sized {
    fn system_section(&self) -> SystemSection;
    fn set_system_section(&mut self, section: SystemSection);
}
