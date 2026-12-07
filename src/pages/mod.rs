use gpui_kit::{AnyElement, IntoElement, ParentElement as _, Styled as _, div};

use crate::infra::platform::{Capabilities, Platform};
use crate::styles::theme::OphanColors;

pub mod lab;
pub mod ports;
pub mod services;
pub mod settings;
pub mod startup;
pub mod system;
pub mod tasks;
pub mod telemetry;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelemetryChannel {
    Cpu,
    Memory,
    Gpu,
    Storage,
    Network,
    Thermals,
}

impl TelemetryChannel {
    pub const ALL: [TelemetryChannel; 6] = [
        Self::Cpu,
        Self::Memory,
        Self::Gpu,
        Self::Storage,
        Self::Network,
        Self::Thermals,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Gpu => "GPU",
            Self::Storage => "Storage",
            Self::Network => "Network",
            Self::Thermals => "Thermals",
        }
    }

    pub fn is_supported(self, caps: Capabilities) -> bool {
        match self {
            Self::Gpu => caps.gpu_engines,
            Self::Thermals => caps.thermals,
            Self::Cpu | Self::Memory | Self::Storage | Self::Network => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemSection {
    Memory,
    Traces,
    Preferences,
    About,
}

impl SystemSection {
    pub const ALL: [SystemSection; 4] = [
        Self::Memory,
        Self::Traces,
        Self::Preferences,
        Self::About,
    ];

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

/// Full-stage notice for a feature with no backend on the current platform.
pub fn render_unsupported(area: &str, colors: &OphanColors) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(colors.muted_foreground)
        .child(format!(
            "{area} is not available on {}",
            Platform::current().label()
        ))
        .into_any_element()
}
