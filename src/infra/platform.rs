#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        #[cfg(windows)]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            Self::Linux
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }
}

/// Primary shortcut modifier as printed in menus: Command on macOS, Control elsewhere.
pub fn shortcut_modifier_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    }
}

/// Features whose backends are compiled in for the current platform.
#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    pub process_control: bool,
    pub affinity: bool,
    pub efficiency_mode: bool,
    pub memory_optimizer: bool,
    pub gpu_engines: bool,
    pub thermals: bool,
    pub ports: bool,
    pub services: bool,
    pub startup: bool,
}

/// Unix flags stay false until the matching backend lands in its own chunk.
pub fn capabilities() -> Capabilities {
    if cfg!(windows) {
        Capabilities {
            process_control: true,
            affinity: true,
            efficiency_mode: true,
            memory_optimizer: true,
            gpu_engines: true,
            thermals: true,
            ports: true,
            services: true,
            startup: true,
        }
    } else {
        Capabilities {
            process_control: true,
            affinity: cfg!(target_os = "linux"),
            efficiency_mode: false,
            memory_optimizer: false,
            gpu_engines: false,
            thermals: false,
            ports: true,
            services: crate::infra::services::services_available(),
            startup: true,
        }
    }
}
