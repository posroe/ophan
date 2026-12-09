//! System workspace: memory console, flight traces, preferences, and host info.

pub mod view;

use crate::shared::platform::Capabilities;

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
