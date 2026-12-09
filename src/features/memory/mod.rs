//! Memory workspace: optimizer data, actions, and the memory console.

pub mod data;
mod state;
pub mod view;

pub use data::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryLabTab {
    Stages,
    Automation,
    Exclusions,
    History,
}

impl MemoryLabTab {
    pub const ALL: [MemoryLabTab; 4] = [
        Self::Stages,
        Self::Automation,
        Self::Exclusions,
        Self::History,
    ];
}
