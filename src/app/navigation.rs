//! Top-level workspace navigation.

use crate::shared::platform::Capabilities;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    Tasks,
    Telemetry,
    Ports,
    Services,
    Startup,
    System,
}

impl Workspace {
    pub const ALL: [Workspace; 6] = [
        Self::Tasks,
        Self::Telemetry,
        Self::Ports,
        Self::Services,
        Self::Startup,
        Self::System,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tasks => "Tasks",
            Self::Telemetry => "Telemetry",
            Self::Ports => "Ports",
            Self::Services => "Services",
            Self::Startup => "Startup",
            Self::System => "System",
        }
    }

    pub fn is_supported(self, caps: Capabilities) -> bool {
        match self {
            Self::Ports => caps.ports,
            Self::Services => caps.services,
            Self::Startup => caps.startup,
            Self::Tasks | Self::Telemetry | Self::System => true,
        }
    }
}
