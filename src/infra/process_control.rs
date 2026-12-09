use std::collections::{HashMap, HashSet, VecDeque};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProcessPriority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

impl ProcessPriority {
    pub const ALL: [ProcessPriority; 5] = [
        Self::Idle,
        Self::BelowNormal,
        Self::Normal,
        Self::AboveNormal,
        Self::High,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::BelowNormal => "Below",
            Self::Normal => "Normal",
            Self::AboveNormal => "Above",
            Self::High => "High",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::BelowNormal => 1,
            Self::Normal => 2,
            Self::AboveNormal => 3,
            Self::High => 4,
        }
    }
}

/// Active process CPU affinity bitmasks (logical cores).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessAffinityInfo {
    pub process_mask: usize,
    pub system_mask: usize,
}

/// Returns true for critical pseudo-PIDs and our own process.
pub fn is_protected_pid(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    #[cfg(windows)]
    {
        pid == 0 || pid == 4
    }
    #[cfg(unix)]
    {
        pid <= 1
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{BOOL, CloseHandle, GetLastError, HANDLE, HWND, LPARAM};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx;
    use windows_sys::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetPriorityClass,
        GetProcessAffinityMask, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, SetPriorityClass,
        SetProcessAffinityMask, TerminateProcess,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW,
        GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
    };

    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;

    pub(crate) struct OwnedHandle(pub(crate) HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    fn open_proc(access: u32, pid: u32) -> Result<OwnedHandle, String> {
        let handle = unsafe { OpenProcess(access, 0, pid) };
        if handle == 0 {
            let err = unsafe { GetLastError() };
            Err(format!("OpenProcess(PID {pid}) failed (Win32 error {err})"))
        } else {
            Ok(OwnedHandle(handle))
        }
    }

    fn query_working_set(handle: HANDLE) -> Option<u64> {
        let mut pmc: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = unsafe { K32GetProcessMemoryInfo(handle, &mut pmc, pmc.cb) };
        if ok != 0 {
            Some(pmc.WorkingSetSize as u64)
        } else {
            None
        }
    }

    pub fn get_priority_class(pid: u32) -> Option<ProcessPriority> {
        let h = open_proc(PROCESS_QUERY_LIMITED_INFORMATION, pid).ok()?;
        let raw = unsafe { GetPriorityClass(h.0) };
        match raw {
            IDLE_PRIORITY_CLASS => Some(ProcessPriority::Idle),
            BELOW_NORMAL_PRIORITY_CLASS => Some(ProcessPriority::BelowNormal),
            NORMAL_PRIORITY_CLASS => Some(ProcessPriority::Normal),
            ABOVE_NORMAL_PRIORITY_CLASS => Some(ProcessPriority::AboveNormal),
            HIGH_PRIORITY_CLASS => Some(ProcessPriority::High),
            _ => None,
        }
    }

    pub fn set_priority_class(pid: u32, priority: ProcessPriority) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot modify priority of protected system or host process".into());
        }
        let h = open_proc(PROCESS_SET_INFORMATION, pid)?;
        let class = match priority {
            ProcessPriority::Idle => IDLE_PRIORITY_CLASS,
            ProcessPriority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            ProcessPriority::Normal => NORMAL_PRIORITY_CLASS,
            ProcessPriority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            ProcessPriority::High => HIGH_PRIORITY_CLASS,
        };
        let ok = unsafe { SetPriorityClass(h.0, class) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            Err(format!("SetPriorityClass failed (Win32 error {err})"))
        } else {
            Ok(())
        }
    }

    pub fn trim_single_process(pid: u32) -> Result<u64, String> {
        if pid == 0 || pid == 4 {
            return Err("Cannot trim kernel pseudo-process".into());
        }
        let h = open_proc(
            PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA,
            pid,
        )?;
        let before = query_working_set(h.0).unwrap_or(0);
        let ok_empty = unsafe { K32EmptyWorkingSet(h.0) };
        let ok_ws = unsafe { SetProcessWorkingSetSizeEx(h.0, usize::MAX, usize::MAX, 0) };
        if ok_empty == 0 && ok_ws == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("Trim working set failed (Win32 error {err})"));
        }
        let after = query_working_set(h.0).unwrap_or(before);
        Ok(before.saturating_sub(after))
    }

    pub fn terminate_process(pid: u32) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Protected process cannot be terminated".into());
        }
        let h = open_proc(PROCESS_TERMINATE, pid)?;
        let ok = unsafe { TerminateProcess(h.0, 1) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            Err(format!("TerminateProcess(PID {pid}) failed (Win32 error {err})"))
        } else {
            Ok(())
        }
    }

    type NtSuspendResumeFn = unsafe extern "system" fn(HANDLE) -> i32;

    fn call_nt_suspend_resume(pid: u32, proc_name: &[u8]) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot suspend/resume protected process".into());
        }
        let ntdll = unsafe { GetModuleHandleA(b"ntdll.dll\0".as_ptr()) };
        if ntdll == 0 {
            return Err("Failed to locate ntdll.dll".into());
        }
        let func_ptr = unsafe { GetProcAddress(ntdll, proc_name.as_ptr()) }
            .ok_or_else(|| "Requested ntdll entry point not found".to_string())?;
        let func: NtSuspendResumeFn =
            unsafe { std::mem::transmute::<*const c_void, NtSuspendResumeFn>(func_ptr as *const c_void) };

        let h = open_proc(PROCESS_SUSPEND_RESUME, pid)?;
        let status = unsafe { func(h.0) };
        if status < 0 {
            Err(format!("NTSTATUS 0x{:08X} while changing process state", status as u32))
        } else {
            Ok(())
        }
    }

    pub fn suspend_process(pid: u32) -> Result<(), String> {
        call_nt_suspend_resume(pid, b"NtSuspendProcess\0")
    }

    pub fn resume_process(pid: u32) -> Result<(), String> {
        call_nt_suspend_resume(pid, b"NtResumeProcess\0")
    }

    /// Collects PIDs that own at least one visible, titled top-level application window.
    pub fn collect_windowed_pids() -> HashSet<u32> {
        unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                if IsWindowVisible(hwnd) == 0 {
                    return 1;
                }
                if GetWindow(hwnd, GW_OWNER) != 0 {
                    return 1;
                }
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if ex_style & WS_EX_TOOLWINDOW != 0 {
                    return 1;
                }
                if GetWindowTextLengthW(hwnd) <= 0 {
                    return 1;
                }
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    let set = &mut *(lparam as *mut HashSet<u32>);
                    set.insert(pid);
                }
            }
            1
        }

        let mut pids = HashSet::new();
        let ptr = (&mut pids as *mut HashSet<u32>) as LPARAM;
        unsafe {
            EnumWindows(Some(enum_windows_proc), ptr);
        }
        pids
    }

    pub fn get_process_affinity(pid: u32) -> Option<ProcessAffinityInfo> {
        let h = open_proc(PROCESS_QUERY_LIMITED_INFORMATION, pid).ok()?;
        let mut proc_mask: usize = 0;
        let mut sys_mask: usize = 0;
        let ok = unsafe { GetProcessAffinityMask(h.0, &mut proc_mask, &mut sys_mask) };
        if ok != 0 {
            Some(ProcessAffinityInfo {
                process_mask: proc_mask,
                system_mask: sys_mask,
            })
        } else {
            None
        }
    }

    pub fn set_process_affinity(pid: u32, mask: usize) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot modify CPU affinity of protected system or host process".into());
        }
        if mask == 0 {
            return Err("At least one CPU core must stay enabled".into());
        }
        let h = open_proc(PROCESS_SET_INFORMATION, pid)?;
        let ok = unsafe { SetProcessAffinityMask(h.0, mask) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            Err(format!("SetProcessAffinityMask failed (Win32 error {err})"))
        } else {
            Ok(())
        }
    }

    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    pub fn set_efficiency_mode(pid: u32, enabled: bool) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot toggle Efficiency Mode for protected process".into());
        }
        let h = open_proc(PROCESS_SET_INFORMATION, pid)?;
        let k32 = unsafe { GetModuleHandleA(b"kernel32.dll\0".as_ptr()) };
        if k32 != 0 {
            let proc_addr = unsafe { GetProcAddress(k32, b"SetProcessInformation\0".as_ptr()) };
            if let Some(func) = proc_addr {
                type SetProcessInfoFn =
                    unsafe extern "system" fn(HANDLE, i32, *const c_void, u32) -> BOOL;
                let set_info: SetProcessInfoFn = unsafe { std::mem::transmute(func) };
                let state = ProcessPowerThrottlingState {
                    version: 1,
                    control_mask: 1,
                    state_mask: if enabled { 1 } else { 0 },
                };
                const PROCESS_POWER_THROTTLING: i32 = 4;
                let _ = unsafe {
                    set_info(
                        h.0,
                        PROCESS_POWER_THROTTLING,
                        (&state as *const ProcessPowerThrottlingState) as *const c_void,
                        size_of::<ProcessPowerThrottlingState>() as u32,
                    )
                };
            }
        }
        let target_prio = if enabled {
            ProcessPriority::Idle
        } else {
            ProcessPriority::Normal
        };
        set_priority_class(pid, target_prio)
    }
}

#[cfg(unix)]
mod platform {
    use super::*;

    const NICE_IDLE: i32 = 19;
    const NICE_BELOW: i32 = 10;
    const NICE_NORMAL: i32 = 0;
    const NICE_ABOVE: i32 = -5;
    const NICE_HIGH: i32 = -15;

    #[cfg(target_os = "linux")]
    const CPU_SET_BYTES: usize = 128;

    #[cfg(target_os = "linux")]
    unsafe fn errno_ptr() -> *mut libc::c_int {
        unsafe { libc::__errno_location() }
    }

    #[cfg(target_os = "macos")]
    unsafe fn errno_ptr() -> *mut libc::c_int {
        unsafe { libc::__error() }
    }

    pub fn get_priority_class(pid: u32) -> Option<ProcessPriority> {
        unsafe { *errno_ptr() = 0 };
        let nice = unsafe { libc::getpriority(libc::PRIO_PROCESS, pid) };
        if nice == -1 && unsafe { *errno_ptr() } != 0 {
            return None;
        }
        Some(if nice <= NICE_HIGH {
            ProcessPriority::High
        } else if nice < NICE_NORMAL {
            ProcessPriority::AboveNormal
        } else if nice == NICE_NORMAL {
            ProcessPriority::Normal
        } else if nice <= NICE_BELOW {
            ProcessPriority::BelowNormal
        } else {
            ProcessPriority::Idle
        })
    }

    pub fn set_priority_class(pid: u32, priority: ProcessPriority) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot modify priority of protected system or host process".into());
        }
        let nice = match priority {
            ProcessPriority::Idle => NICE_IDLE,
            ProcessPriority::BelowNormal => NICE_BELOW,
            ProcessPriority::Normal => NICE_NORMAL,
            ProcessPriority::AboveNormal => NICE_ABOVE,
            ProcessPriority::High => NICE_HIGH,
        };
        if unsafe { libc::setpriority(libc::PRIO_PROCESS, pid, nice) } != 0 {
            Err(format!(
                "setpriority(PID {pid}) failed: {}",
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(())
        }
    }

    pub fn trim_single_process(_pid: u32) -> Result<u64, String> {
        Err("Working set trimming is not supported on this platform".into())
    }

    fn signal(pid: u32, sig: libc::c_int) -> Result<(), String> {
        if unsafe { libc::kill(pid as libc::pid_t, sig) } != 0 {
            Err(format!(
                "kill(PID {pid}, signal {sig}) failed: {}",
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(())
        }
    }

    pub fn terminate_process(pid: u32) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Protected process cannot be terminated".into());
        }
        signal(pid, libc::SIGKILL)
    }

    pub fn suspend_process(pid: u32) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot suspend/resume protected process".into());
        }
        signal(pid, libc::SIGSTOP)
    }

    pub fn resume_process(pid: u32) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot suspend/resume protected process".into());
        }
        signal(pid, libc::SIGCONT)
    }

    pub fn collect_windowed_pids() -> HashSet<u32> {
        HashSet::new()
    }

    #[cfg(target_os = "linux")]
    fn system_mask() -> usize {
        let online = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
        let count = if online > 0 { online as usize } else { 1 };
        let bits = usize::BITS as usize;
        if count >= bits {
            usize::MAX
        } else {
            (1usize << count) - 1
        }
    }

    #[cfg(target_os = "linux")]
    fn set_bit(buf: &mut [u8], idx: usize) {
        buf[idx / 8] |= 1 << (idx % 8);
    }

    #[cfg(target_os = "linux")]
    fn test_bit(buf: &[u8], idx: usize) -> bool {
        buf[idx / 8] & (1 << (idx % 8)) != 0
    }

    #[cfg(target_os = "linux")]
    pub fn get_process_affinity(pid: u32) -> Option<ProcessAffinityInfo> {
        let mut set = [0u8; CPU_SET_BYTES];
        let rc = unsafe {
            libc::sched_getaffinity(
                pid as libc::pid_t,
                CPU_SET_BYTES,
                set.as_mut_ptr() as *mut _,
            )
        };
        if rc != 0 {
            return None;
        }
        let mut process_mask = 0usize;
        for idx in 0..usize::BITS as usize {
            if test_bit(&set, idx) {
                process_mask |= 1usize << idx;
            }
        }
        Some(ProcessAffinityInfo {
            process_mask,
            system_mask: system_mask(),
        })
    }

    #[cfg(target_os = "linux")]
    pub fn set_process_affinity(pid: u32, mask: usize) -> Result<(), String> {
        if is_protected_pid(pid) {
            return Err("Cannot modify CPU affinity of protected system or host process".into());
        }
        if mask == 0 {
            return Err("At least one CPU core must stay enabled".into());
        }
        let mut set = [0u8; CPU_SET_BYTES];
        for idx in 0..usize::BITS as usize {
            if mask & (1usize << idx) != 0 {
                set_bit(&mut set, idx);
            }
        }
        let rc = unsafe {
            libc::sched_setaffinity(
                pid as libc::pid_t,
                CPU_SET_BYTES,
                set.as_ptr() as *const _,
            )
        };
        if rc != 0 {
            Err(format!(
                "sched_setaffinity(PID {pid}) failed: {}",
                std::io::Error::last_os_error()
            ))
        } else {
            Ok(())
        }
    }

    #[cfg(target_os = "macos")]
    pub fn get_process_affinity(_pid: u32) -> Option<ProcessAffinityInfo> {
        None
    }

    #[cfg(target_os = "macos")]
    pub fn set_process_affinity(_pid: u32, _mask: usize) -> Result<(), String> {
        Err("CPU affinity is not supported on macOS".into())
    }

    pub fn set_efficiency_mode(_pid: u32, _enabled: bool) -> Result<(), String> {
        Err("Efficiency Mode is not supported on this platform".into())
    }
}

pub use platform::{
    collect_windowed_pids, get_priority_class, get_process_affinity, resume_process,
    set_efficiency_mode, set_priority_class, set_process_affinity, suspend_process,
    terminate_process, trim_single_process,
};

/// Collects descendants in bottom-up order and terminates the entire process tree.
pub fn terminate_process_tree(
    root_pid: u32,
    all_procs: &[(u32, Option<u32>)],
) -> Result<usize, String> {
    if is_protected_pid(root_pid) {
        return Err("Protected process tree cannot be terminated".into());
    }

    let ordered = process_tree_order(root_pid, all_procs);

    // Terminate children first, root last.
    let mut terminated = 0usize;
    let mut last_err = None;
    for &pid in &ordered {
        if is_protected_pid(pid) {
            continue;
        }
        match terminate_process(pid) {
            Ok(()) => terminated += 1,
            Err(e) => last_err = Some(e),
        }
    }

    if terminated == 0 {
        Err(last_err.unwrap_or_else(|| "No processes could be terminated".into()))
    } else {
        Ok(terminated)
    }
}

/// Descendants-first order for `root_pid` within `all_procs`.
pub fn process_tree_order(root_pid: u32, all_procs: &[(u32, Option<u32>)]) -> Vec<u32> {
    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(pid, parent) in all_procs {
        if let Some(ppid) = parent {
            if ppid != pid {
                children_map.entry(ppid).or_default().push(pid);
            }
        }
    }

    let mut ordered = Vec::new();
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(root_pid);
    visited.insert(root_pid);

    while let Some(curr) = queue.pop_front() {
        ordered.push(curr);
        if let Some(kids) = children_map.get(&curr) {
            for &kid in kids {
                if visited.insert(kid) {
                    queue.push_back(kid);
                }
            }
        }
    }

    ordered.reverse();
    ordered
}

#[cfg(test)]
mod tests {
    use super::process_tree_order;

    #[test]
    fn tree_order_is_descendants_first() {
        let procs = [
            (10, None),
            (11, Some(10)),
            (12, Some(11)),
            (13, Some(10)),
            (20, None),
        ];
        let order = process_tree_order(10, &procs);
        assert_eq!(order.len(), 4);
        assert_eq!(order.last(), Some(&10));
        let pos = |pid: u32| order.iter().position(|p| *p == pid).unwrap();
        assert!(pos(12) < pos(11));
        assert!(pos(11) < pos(10));
        assert!(pos(13) < pos(10));
        assert!(!order.contains(&20));
    }

    #[test]
    fn tree_order_survives_cycles_and_self_parents() {
        let procs = [(1, Some(1)), (2, Some(3)), (3, Some(2)), (4, Some(1))];
        assert_eq!(process_tree_order(1, &procs), vec![4, 1]);
    }
}
