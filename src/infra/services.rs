use crate::infra::telemetry::SortDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Running,
    Stopped,
    Paused,
    Pending,
}

impl ServiceState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::Paused => "Paused",
            Self::Pending => "Pending",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceFilter {
    All,
    Running,
    Stopped,
}

impl ServiceFilter {
    pub const ALL: [ServiceFilter; 3] = [Self::All, Self::Running, Self::Stopped];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Running => "Running",
            Self::Stopped => "Stopped",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceSortKey {
    DisplayName,
    Name,
    State,
    Pid,
}

#[derive(Debug, Clone)]
pub struct WindowsServiceEntry {
    pub name: String,
    pub display_name: String,
    pub state: ServiceState,
    pub pid: Option<u32>,
    pub start_type: &'static str,
}

pub fn map_win32_service_state(raw: u32) -> ServiceState {
    match raw {
        4 => ServiceState::Running,
        1 => ServiceState::Stopped,
        7 => ServiceState::Paused,
        _ => ServiceState::Pending,
    }
}

pub fn map_win32_start_type(raw: u32) -> &'static str {
    match raw {
        0 => "Boot",
        1 => "System",
        2 => "Automatic",
        3 => "Manual",
        4 => "Disabled",
        _ => "Unknown",
    }
}

pub fn filtered_and_sorted_service_indices(
    entries: &[WindowsServiceEntry],
    query: &str,
    filter: ServiceFilter,
    sort_key: ServiceSortKey,
    sort_dir: SortDir,
) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| match filter {
            ServiceFilter::All => true,
            ServiceFilter::Running => entry.state == ServiceState::Running,
            ServiceFilter::Stopped => entry.state == ServiceState::Stopped,
        })
        .filter(|(_, entry)| {
            if q.is_empty() {
                true
            } else {
                entry.display_name.to_ascii_lowercase().contains(&q)
                    || entry.name.to_ascii_lowercase().contains(&q)
                    || entry
                        .pid
                        .is_some_and(|pid| pid.to_string().contains(&q))
                    || entry.start_type.to_ascii_lowercase().contains(&q)
            }
        })
        .map(|(i, _)| i)
        .collect();

    indices.sort_by(|&a_idx, &b_idx| {
        let a = &entries[a_idx];
        let b = &entries[b_idx];
        let ord = match sort_key {
            ServiceSortKey::DisplayName => a
                .display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase()),
            ServiceSortKey::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
            ServiceSortKey::State => a
                .state
                .label()
                .cmp(b.state.label())
                .then_with(|| {
                    a.display_name
                        .to_ascii_lowercase()
                        .cmp(&b.display_name.to_ascii_lowercase())
                }),
            ServiceSortKey::Pid => a
                .pid
                .unwrap_or(u32::MAX)
                .cmp(&b.pid.unwrap_or(u32::MAX))
                .then_with(|| {
                    a.display_name
                        .to_ascii_lowercase()
                        .cmp(&b.display_name.to_ascii_lowercase())
                }),
        };
        match sort_dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        }
    });

    indices
}

pub fn collect_windows_services() -> Vec<WindowsServiceEntry> {
    platform::collect_windows_services()
}

pub fn start_windows_service(name: &str) -> Result<(), String> {
    platform::start_windows_service(name)
}

pub fn stop_windows_service(name: &str) -> Result<(), String> {
    platform::stop_windows_service(name)
}

pub fn restart_windows_service(name: &str) -> Result<(), String> {
    platform::restart_windows_service(name)
}

/// Whether the current host has a service manager Ophan can drive.
pub fn services_available() -> bool {
    platform::services_available()
}

#[cfg(any(test, target_os = "linux"))]
fn map_systemctl_state(active: &str) -> ServiceState {
    match active {
        "active" => ServiceState::Running,
        "inactive" | "failed" => ServiceState::Stopped,
        "maintenance" => ServiceState::Paused,
        _ => ServiceState::Pending,
    }
}

/// Parses `systemctl list-units --type=service --all --plain --no-legend`.
#[cfg(any(test, target_os = "linux"))]
fn parse_systemctl_units(text: &str) -> Vec<WindowsServiceEntry> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let unit = parts.next()?;
            let _load = parts.next()?;
            let active = parts.next()?;
            let _sub = parts.next()?;
            let description = parts.collect::<Vec<_>>().join(" ");
            Some(WindowsServiceEntry {
                name: unit.to_string(),
                display_name: if description.is_empty() {
                    unit.to_string()
                } else {
                    description
                },
                state: map_systemctl_state(active),
                pid: None,
                start_type: "systemd",
            })
        })
        .collect()
}

/// Parses `launchctl list` output (PID, Status, Label).
#[cfg(any(test, target_os = "macos"))]
fn parse_launchctl_list(text: &str) -> Vec<WindowsServiceEntry> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let pid_raw = parts.next()?;
            if pid_raw.eq_ignore_ascii_case("pid") {
                return None;
            }
            let _status = parts.next()?;
            let label = parts.next()?.to_string();
            let pid = pid_raw.parse::<u32>().ok();
            Some(WindowsServiceEntry {
                name: label.clone(),
                display_name: label,
                state: if pid.is_some() {
                    ServiceState::Running
                } else {
                    ServiceState::Stopped
                },
                pid,
                start_type: "launchd",
            })
        })
        .collect()
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsStr;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_MORE_DATA, GetLastError};
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, ControlService, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW,
        OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfigW,
        QueryServiceStatusEx, SC_ENUM_PROCESS_INFO, SC_MANAGER_CONNECT,
        SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO, SERVICE_CONTROL_STOP,
        SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_STATE_ALL,
        SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED, SERVICE_WIN32,
        StartServiceW,
    };

    pub fn services_available() -> bool {
        true
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        unsafe {
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            String::from_utf16_lossy(slice)
        }
    }

    struct ScHandle(isize);
    impl Drop for ScHandle {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    CloseServiceHandle(self.0);
                }
            }
        }
    }

    fn query_start_type(scm: isize, svc_name_ptr: *const u16) -> &'static str {
        let h = unsafe { OpenServiceW(scm, svc_name_ptr, SERVICE_QUERY_CONFIG) };
        if h == 0 {
            return "Unknown";
        }
        let _guard = ScHandle(h);
        let mut needed: u32 = 0;
        unsafe {
            QueryServiceConfigW(h, std::ptr::null_mut(), 0, &mut needed);
        }
        if needed == 0 || needed > 32768 {
            return "Unknown";
        }
        let mut buf = vec![0u8; needed as usize];
        let ok = unsafe {
            QueryServiceConfigW(
                h,
                buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
                needed,
                &mut needed,
            )
        };
        if ok == 0 {
            return "Unknown";
        }
        let cfg = unsafe { &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW) };
        map_win32_start_type(cfg.dwStartType)
    }

    pub fn collect_windows_services() -> Vec<WindowsServiceEntry> {
        let scm_raw = unsafe {
            OpenSCManagerW(
                std::ptr::null(),
                std::ptr::null(),
                SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
            )
        };
        if scm_raw == 0 {
            return Vec::new();
        }
        let scm = ScHandle(scm_raw);

        let mut bytes_needed: u32 = 0;
        let mut services_returned: u32 = 0;
        let mut resume_handle: u32 = 0;

        let first = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                std::ptr::null_mut(),
                0,
                &mut bytes_needed,
                &mut services_returned,
                &mut resume_handle,
                std::ptr::null(),
            )
        };
        if first == 0 && unsafe { GetLastError() } != ERROR_MORE_DATA {
            return Vec::new();
        }
        if bytes_needed == 0 {
            return Vec::new();
        }

        let mut buf = vec![0u8; (bytes_needed as usize + 1024).min(262_144)];
        resume_handle = 0;
        let mut out = Vec::new();
        loop {
            let mut returned_this: u32 = 0;
            let mut needed_next: u32 = 0;
            let ok = unsafe {
                EnumServicesStatusExW(
                    scm.0,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut needed_next,
                    &mut returned_this,
                    &mut resume_handle,
                    std::ptr::null(),
                )
            };
            let err = if ok == 0 {
                unsafe { GetLastError() }
            } else {
                0
            };
            if ok == 0 && err != ERROR_MORE_DATA {
                break;
            }

            let slice = unsafe {
                std::slice::from_raw_parts(
                    buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
                    returned_this as usize,
                )
            };
            for row in slice {
                let name = unsafe { wide_ptr_to_string(row.lpServiceName) };
                let display_name = unsafe { wide_ptr_to_string(row.lpDisplayName) };
                let state = map_win32_service_state(row.ServiceStatusProcess.dwCurrentState);
                let pid = (row.ServiceStatusProcess.dwProcessId != 0)
                    .then_some(row.ServiceStatusProcess.dwProcessId);
                let start_type = query_start_type(scm.0, row.lpServiceName);
                out.push(WindowsServiceEntry {
                    name,
                    display_name,
                    state,
                    pid,
                    start_type,
                });
            }

            if ok != 0 {
                break;
            }
        }
        out.sort_by(|a, b| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        });
        out
    }

    fn format_scm_error(action: &str, name: &str, err: u32) -> String {
        if err == ERROR_ACCESS_DENIED {
            format!("Administrator privileges required to {action} service '{name}'")
        } else {
            format!("Failed to {action} service '{name}' (Win32 error {err})")
        }
    }

    pub fn start_windows_service(name: &str) -> Result<(), String> {
        let scm_raw = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        if scm_raw == 0 {
            return Err(format_scm_error("open SCM for", name, unsafe { GetLastError() }));
        }
        let scm = ScHandle(scm_raw);
        let wide = to_wide(name);
        let svc_raw = unsafe {
            OpenServiceW(scm.0, wide.as_ptr(), SERVICE_START | SERVICE_QUERY_STATUS)
        };
        if svc_raw == 0 {
            return Err(format_scm_error("start", name, unsafe { GetLastError() }));
        }
        let svc = ScHandle(svc_raw);
        let ok = unsafe { StartServiceW(svc.0, 0, std::ptr::null()) };
        if ok == 0 {
            return Err(format_scm_error("start", name, unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub fn stop_windows_service(name: &str) -> Result<(), String> {
        let scm_raw = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        if scm_raw == 0 {
            return Err(format_scm_error("open SCM for", name, unsafe { GetLastError() }));
        }
        let scm = ScHandle(scm_raw);
        let wide = to_wide(name);
        let svc_raw = unsafe {
            OpenServiceW(scm.0, wide.as_ptr(), SERVICE_STOP | SERVICE_QUERY_STATUS)
        };
        if svc_raw == 0 {
            return Err(format_scm_error("stop", name, unsafe { GetLastError() }));
        }
        let svc = ScHandle(svc_raw);
        let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        let ok = unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) };
        if ok == 0 {
            return Err(format_scm_error("stop", name, unsafe { GetLastError() }));
        }
        Ok(())
    }

    pub fn restart_windows_service(name: &str) -> Result<(), String> {
        let scm_raw = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        if scm_raw == 0 {
            return Err(format_scm_error("open SCM for", name, unsafe { GetLastError() }));
        }
        let scm = ScHandle(scm_raw);
        let wide = to_wide(name);
        let svc_raw = unsafe {
            OpenServiceW(
                scm.0,
                wide.as_ptr(),
                SERVICE_STOP | SERVICE_START | SERVICE_QUERY_STATUS,
            )
        };
        if svc_raw == 0 {
            return Err(format_scm_error("restart", name, unsafe { GetLastError() }));
        }
        let svc = ScHandle(svc_raw);

        let mut proc_status: SERVICE_STATUS_PROCESS = unsafe { std::mem::zeroed() };
        let mut needed: u32 = 0;
        let queried = unsafe {
            QueryServiceStatusEx(
                svc.0,
                SC_STATUS_PROCESS_INFO,
                (&mut proc_status as *mut SERVICE_STATUS_PROCESS) as *mut u8,
                size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut needed,
            )
        };
        if queried != 0 && proc_status.dwCurrentState != SERVICE_STOPPED {
            let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
            let ok = unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) };
            if ok == 0 {
                return Err(format_scm_error("stop", name, unsafe { GetLastError() }));
            }
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(150));
                let q = unsafe {
                    QueryServiceStatusEx(
                        svc.0,
                        SC_STATUS_PROCESS_INFO,
                        (&mut proc_status as *mut SERVICE_STATUS_PROCESS) as *mut u8,
                        size_of::<SERVICE_STATUS_PROCESS>() as u32,
                        &mut needed,
                    )
                };
                if q != 0 && proc_status.dwCurrentState == SERVICE_STOPPED {
                    break;
                }
            }
        }

        let ok = unsafe { StartServiceW(svc.0, 0, std::ptr::null()) };
        if ok == 0 {
            return Err(format_scm_error("restart", name, unsafe { GetLastError() }));
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::process::Command;

    fn has_systemctl() -> bool {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            std::env::var_os("PATH").is_some_and(|paths| {
                std::env::split_paths(&paths).any(|dir| dir.join("systemctl").is_file())
            })
        })
    }

    pub fn services_available() -> bool {
        has_systemctl()
    }

    pub fn collect_windows_services() -> Vec<WindowsServiceEntry> {
        if !has_systemctl() {
            return Vec::new();
        }
        let Ok(output) = Command::new("systemctl")
            .args([
                "list-units",
                "--type=service",
                "--all",
                "--plain",
                "--no-legend",
            ])
            .output()
        else {
            return Vec::new();
        };
        let mut entries = parse_systemctl_units(&String::from_utf8_lossy(&output.stdout));
        entries.sort_by(|a, b| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        });
        entries
    }

    fn run_systemctl(action: &str, name: &str) -> Result<(), String> {
        let output = Command::new("systemctl")
            .args([action, name])
            .output()
            .map_err(|err| format!("Failed to run systemctl: {err}"))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(format!("systemctl {action} {name} failed: {detail}"))
    }

    pub fn start_windows_service(name: &str) -> Result<(), String> {
        run_systemctl("start", name)
    }

    pub fn stop_windows_service(name: &str) -> Result<(), String> {
        run_systemctl("stop", name)
    }

    pub fn restart_windows_service(name: &str) -> Result<(), String> {
        run_systemctl("restart", name)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::process::Command;

    pub fn services_available() -> bool {
        true
    }

    pub fn collect_windows_services() -> Vec<WindowsServiceEntry> {
        let Ok(output) = Command::new("launchctl").arg("list").output() else {
            return Vec::new();
        };
        let mut entries = parse_launchctl_list(&String::from_utf8_lossy(&output.stdout));
        entries.sort_by(|a, b| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        });
        entries
    }

    fn domain_target(label: &str) -> String {
        format!("gui/{}/{}", unsafe { libc::getuid() }, label)
    }

    fn run_launchctl(args: &[&str]) -> Result<(), String> {
        let output = Command::new("launchctl")
            .args(args)
            .output()
            .map_err(|err| format!("Failed to run launchctl: {err}"))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(format!("launchctl {} failed: {detail}", args.join(" ")))
    }

    pub fn start_windows_service(name: &str) -> Result<(), String> {
        let target = domain_target(name);
        run_launchctl(&["kickstart", "-k", target.as_str()])
    }

    pub fn stop_windows_service(name: &str) -> Result<(), String> {
        let target = domain_target(name);
        run_launchctl(&["kill", "SIGTERM", target.as_str()])
    }

    pub fn restart_windows_service(name: &str) -> Result<(), String> {
        let target = domain_target(name);
        run_launchctl(&["kickstart", "-k", target.as_str()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_systemctl_list_units() {
        let text = "\
ssh.service loaded active running OpenBSD Secure Shell server
cron.service loaded inactive dead Regular background program processing daemon
broken.service loaded failed failed Something broke
";
        let rows = parse_systemctl_units(text);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "ssh.service");
        assert_eq!(rows[0].display_name, "OpenBSD Secure Shell server");
        assert_eq!(rows[0].state, ServiceState::Running);
        assert_eq!(rows[0].start_type, "systemd");
        assert_eq!(rows[1].state, ServiceState::Stopped);
        assert_eq!(rows[2].state, ServiceState::Stopped);
        assert_eq!(rows[2].display_name, "Something broke");
    }

    #[test]
    fn parses_launchctl_list_header_and_agents() {
        let text = "PID\tStatus\tLabel\n123\t0\tcom.example.running\n-\t0\tcom.example.idle\n";
        let rows = parse_launchctl_list(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "com.example.running");
        assert_eq!(rows[0].state, ServiceState::Running);
        assert_eq!(rows[0].pid, Some(123));
        assert_eq!(rows[1].state, ServiceState::Stopped);
        assert_eq!(rows[1].pid, None);
        assert_eq!(rows[1].start_type, "launchd");
    }
}
