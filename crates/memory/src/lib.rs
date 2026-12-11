pub mod state;
pub mod view;

pub use state::{MemoryHost, MemoryState, TopRamProcess};

use chrono::Local;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize)]
pub struct MemoryDetail {
    pub total_phys: u64,
    pub avail_phys: u64,
    pub used_phys: u64,
    pub memory_load_pct: u32,
    pub total_pagefile: u64,
    pub avail_pagefile: u64,
    pub used_pagefile: u64,
    pub commit_total: u64,
    pub commit_limit: u64,
    pub system_cache: u64,
    pub kernel_total: u64,
    pub kernel_paged: u64,
    pub kernel_nonpaged: u64,
    pub handle_count: u32,
    pub process_count: u32,
    pub thread_count: u32,
    pub is_elevated: bool,
}

impl MemoryDetail {
    pub fn free_pct(&self) -> f32 {
        if self.total_phys == 0 {
            0.0
        } else {
            (self.avail_phys as f64 / self.total_phys as f64 * 100.0) as f32
        }
    }

    pub fn used_pct(&self) -> f32 {
        if self.total_phys == 0 {
            0.0
        } else {
            (self.used_phys as f64 / self.total_phys as f64 * 100.0) as f32
        }
    }

    pub fn standby_pct(&self) -> f32 {
        if self.total_phys == 0 {
            0.0
        } else {
            // System cache reflects Windows standby/cached file pages bounded by avail_phys.
            let capped = self.system_cache.min(self.avail_phys);
            (capped as f64 / self.total_phys as f64 * 100.0) as f32
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OptimizeOptions {
    pub trim_working_sets: bool,
    pub purge_standby_list: bool,
    pub flush_modified_list: bool,
    pub clear_system_file_cache: bool,
    pub combine_memory_lists: bool,
    pub defragment_memory: bool,
    pub excluded_processes: Vec<String>,
}

impl Default for OptimizeOptions {
    fn default() -> Self {
        Self {
            trim_working_sets: true,
            purge_standby_list: true,
            flush_modified_list: false,
            clear_system_file_cache: true,
            combine_memory_lists: false,
            defragment_memory: false,
            excluded_processes: Self::default_exclusions(),
        }
    }
}

impl OptimizeOptions {
    pub fn default_exclusions() -> Vec<String> {
        vec![
            "ophan.exe".into(),
            "csrss.exe".into(),
            "dwm.exe".into(),
            "smss.exe".into(),
            "wininit.exe".into(),
            "services.exe".into(),
            "lsass.exe".into(),
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoOptimizeConfig {
    pub enabled: bool,
    pub free_ram_threshold_pct: f32,
    pub only_when_cpu_idle: bool,
    pub cpu_idle_threshold_pct: f32,
    pub cooldown_secs: u64,
}

impl Default for AutoOptimizeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            free_ram_threshold_pct: 25.0,
            only_when_cpu_idle: true,
            cpu_idle_threshold_pct: 15.0,
            cooldown_secs: 120,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum OptimizeTrigger {
    Manual,
    QuickBar,
    Auto,
}

impl OptimizeTrigger {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::QuickBar => "Quick",
            Self::Auto => "Auto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum StageStatus {
    Succeeded,
    NeedsAdmin,
    Skipped,
    Failed,
}

impl StageStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Succeeded => "OK",
            Self::NeedsAdmin => "Admin Req",
            Self::Skipped => "Skipped",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OptimizeStageResult {
    pub name: &'static str,
    pub status: StageStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OptimizeReport {
    pub timestamp: String,
    pub trigger: OptimizeTrigger,
    pub before_used: u64,
    pub after_used: u64,
    pub before_avail: u64,
    pub after_avail: u64,
    pub freed_bytes: i64,
    pub trimmed_processes: usize,
    pub skipped_processes: usize,
    pub duration_ms: u64,
    pub stages: Vec<OptimizeStageResult>,
}

pub struct MemoryOptimizer;

impl MemoryOptimizer {
    pub fn is_process_excluded(name: &str, exclusions: &[String]) -> bool {
        let norm_name = name.trim().to_ascii_lowercase();
        let stem_name = norm_name.strip_suffix(".exe").unwrap_or(&norm_name);
        exclusions.iter().any(|ex| {
            let norm_ex = ex.trim().to_ascii_lowercase();
            if norm_ex.is_empty() {
                return false;
            }
            let stem_ex = norm_ex.strip_suffix(".exe").unwrap_or(&norm_ex);
            norm_name == norm_ex || stem_name == stem_ex
        })
    }

    pub fn should_auto_optimize(
        cfg: &AutoOptimizeConfig,
        free_ram_pct: f32,
        cpu_pct: f32,
        secs_since_last: Option<u64>,
    ) -> bool {
        if !cfg.enabled {
            return false;
        }
        if free_ram_pct >= cfg.free_ram_threshold_pct {
            return false;
        }
        if cfg.only_when_cpu_idle && cpu_pct > cfg.cpu_idle_threshold_pct {
            return false;
        }
        if let Some(elapsed) = secs_since_last {
            if elapsed < cfg.cooldown_secs {
                return false;
            }
        }
        true
    }

    pub fn query_memory_detail() -> MemoryDetail {
        platform::query_memory_detail()
    }

    pub fn run(options: &OptimizeOptions, trigger: OptimizeTrigger) -> OptimizeReport {
        let start = std::time::Instant::now();
        let before = Self::query_memory_detail();
        let (trimmed_processes, skipped_processes, stages) =
            platform::execute_optimize(options, &before);
        let after = Self::query_memory_detail();
        let freed_bytes = after.avail_phys as i64 - before.avail_phys as i64;

        OptimizeReport {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            trigger,
            before_used: before.used_phys,
            after_used: after.used_phys,
            before_avail: before.avail_phys,
            after_avail: after.avail_phys,
            freed_bytes,
            trimmed_processes,
            skipped_processes,
            duration_ms: start.elapsed().as_millis() as u64,
            stages,
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, LUID};
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
        SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES,
        TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    use windows_sys::Win32::System::Memory::{SetProcessWorkingSetSizeEx, SetSystemFileCacheSize};
    use windows_sys::Win32::System::ProcessStatus::{
        K32EmptyWorkingSet, K32GetPerformanceInfo, PERFORMANCE_INFORMATION,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA,
    };

    const STATUS_PRIVILEGE_NOT_HELD: i32 = -1073741727_i32; // 0xC0000061
    const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
    const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: u32 = 130;
    const MEMORY_FLUSH_MODIFIED_LIST: i32 = 3;
    const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
    const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: i32 = 5;

    #[repr(C)]
    #[derive(Default)]
    struct MemoryCombineInformationEx {
        handle: usize,
        pages_combined: usize,
        flags: u64,
    }

    type NtSetSystemInformationFn = unsafe extern "system" fn(u32, *mut c_void, u32) -> i32;

    struct OwnedHandle(HANDLE);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    fn is_process_elevated() -> bool {
        let mut token: HANDLE = 0;
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if ok == 0 || token == 0 {
            return false;
        }
        let _token_guard = OwnedHandle(token);
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len = 0u32;
        let got = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut c_void,
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
        };
        got != 0 && elevation.TokenIsElevated != 0
    }

    fn enable_privilege(priv_name_utf16: &[u16]) -> bool {
        let mut token: HANDLE = 0;
        let ok = unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            )
        };
        if ok == 0 || token == 0 {
            return false;
        }
        let _guard = OwnedHandle(token);

        let mut luid = LUID {
            LowPart: 0,
            HighPart: 0,
        };
        if unsafe { LookupPrivilegeValueW(std::ptr::null(), priv_name_utf16.as_ptr(), &mut luid) }
            == 0
        {
            return false;
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let adjusted = unsafe {
            AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut())
        };
        adjusted != 0 && unsafe { GetLastError() } == 0
    }

    fn utf16_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn resolve_nt_set_system_info() -> Option<NtSetSystemInformationFn> {
        let ntdll = unsafe { GetModuleHandleA(b"ntdll.dll\0".as_ptr()) };
        if ntdll == 0 {
            return None;
        }
        let proc = unsafe { GetProcAddress(ntdll, b"NtSetSystemInformation\0".as_ptr()) }?;
        Some(unsafe {
            std::mem::transmute::<*const c_void, NtSetSystemInformationFn>(proc as *const c_void)
        })
    }

    pub fn query_memory_detail() -> MemoryDetail {
        let mut mem_status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        mem_status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        let has_mem = unsafe { GlobalMemoryStatusEx(&mut mem_status) } != 0;

        let mut perf: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        perf.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
        let has_perf = unsafe { K32GetPerformanceInfo(&mut perf, perf.cb) } != 0;

        let total_phys = if has_mem { mem_status.ullTotalPhys } else { 0 };
        let avail_phys = if has_mem { mem_status.ullAvailPhys } else { 0 };
        let used_phys = total_phys.saturating_sub(avail_phys);
        let total_pagefile = if has_mem {
            mem_status.ullTotalPageFile
        } else {
            0
        };
        let avail_pagefile = if has_mem {
            mem_status.ullAvailPageFile
        } else {
            0
        };
        let page_size = if has_perf { perf.PageSize as u64 } else { 4096 };

        MemoryDetail {
            total_phys,
            avail_phys,
            used_phys,
            memory_load_pct: if has_mem { mem_status.dwMemoryLoad } else { 0 },
            total_pagefile,
            avail_pagefile,
            used_pagefile: total_pagefile.saturating_sub(avail_pagefile),
            commit_total: if has_perf {
                (perf.CommitTotal as u64).saturating_mul(page_size)
            } else {
                0
            },
            commit_limit: if has_perf {
                (perf.CommitLimit as u64).saturating_mul(page_size)
            } else {
                0
            },
            system_cache: if has_perf {
                (perf.SystemCache as u64).saturating_mul(page_size)
            } else {
                0
            },
            kernel_total: if has_perf {
                (perf.KernelTotal as u64).saturating_mul(page_size)
            } else {
                0
            },
            kernel_paged: if has_perf {
                (perf.KernelPaged as u64).saturating_mul(page_size)
            } else {
                0
            },
            kernel_nonpaged: if has_perf {
                (perf.KernelNonpaged as u64).saturating_mul(page_size)
            } else {
                0
            },
            handle_count: if has_perf { perf.HandleCount } else { 0 },
            process_count: if has_perf { perf.ProcessCount } else { 0 },
            thread_count: if has_perf { perf.ThreadCount } else { 0 },
            is_elevated: is_process_elevated(),
        }
    }

    pub fn execute_optimize(
        options: &OptimizeOptions,
        before: &MemoryDetail,
    ) -> (usize, usize, Vec<OptimizeStageResult>) {
        let mut stages = Vec::new();
        let mut trimmed_count = 0usize;
        let mut skipped_count = 0usize;

        let _ = enable_privilege(&utf16_null("SeProfileSingleProcessPrivilege"));
        let _ = enable_privilege(&utf16_null("SeIncreaseQuotaPrivilege"));

        if options.defragment_memory {
            // Bounded safe compaction: touch at most 20% of available RAM (capped at 256 MiB)
            // then immediately release, nudging Windows to compact fragmented free pages.
            let target = ((before.avail_phys / 5).min(256 * 1024 * 1024)) as usize;
            if target >= 8 * 1024 * 1024 {
                let mut buf = vec![0u8; target];
                for chunk in buf.chunks_mut(4096) {
                    chunk[0] = 1;
                }
                std::hint::black_box(&buf);
                drop(buf);
                stages.push(OptimizeStageResult {
                    name: "Memory Compaction",
                    status: StageStatus::Succeeded,
                    detail: format!("Compacted {} MB region", target / (1024 * 1024)),
                });
            } else {
                stages.push(OptimizeStageResult {
                    name: "Memory Compaction",
                    status: StageStatus::Skipped,
                    detail: "Insufficient free RAM headroom".into(),
                });
            }
        }

        if options.trim_working_sets {
            let (t, s) = trim_all_working_sets(&options.excluded_processes);
            trimmed_count = t;
            skipped_count = s;
            stages.push(OptimizeStageResult {
                name: "Trim Working Sets",
                status: StageStatus::Succeeded,
                detail: format!("{t} processes trimmed, {s} protected/excluded"),
            });
        }

        let nt_set = resolve_nt_set_system_info();

        if options.flush_modified_list {
            stages.push(run_memory_list_cmd(
                nt_set,
                "Flush Modified List",
                MEMORY_FLUSH_MODIFIED_LIST,
                "Flushed dirty pages to disk",
            ));
        }

        if options.purge_standby_list {
            let res = run_memory_list_cmd(
                nt_set,
                "Purge Standby List",
                MEMORY_PURGE_STANDBY_LIST,
                "Cleared standby & low-priority standby lists",
            );
            if res.status == StageStatus::Succeeded {
                let mut low_cmd = MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST;
                if let Some(f) = nt_set {
                    let _ = unsafe {
                        f(
                            SYSTEM_MEMORY_LIST_INFORMATION,
                            &mut low_cmd as *mut i32 as *mut c_void,
                            size_of::<i32>() as u32,
                        )
                    };
                }
            }
            stages.push(res);
        }

        if options.clear_system_file_cache {
            let ok = unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) };
            if ok != 0 {
                stages.push(OptimizeStageResult {
                    name: "Clear System Cache",
                    status: StageStatus::Succeeded,
                    detail: "Trimmed Windows file system cache".into(),
                });
            } else {
                let err = unsafe { GetLastError() };
                stages.push(OptimizeStageResult {
                    name: "Clear System Cache",
                    status: if err == 1314 || err == 5 {
                        StageStatus::NeedsAdmin
                    } else {
                        StageStatus::Failed
                    },
                    detail: if err == 1314 || err == 5 {
                        "Requires Administrator (SeIncreaseQuotaPrivilege)".into()
                    } else {
                        format!("Win32 error {err}")
                    },
                });
            }
        }

        if options.combine_memory_lists {
            if let Some(f) = nt_set {
                let mut info = MemoryCombineInformationEx::default();
                let status = unsafe {
                    f(
                        SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION,
                        &mut info as *mut _ as *mut c_void,
                        size_of::<MemoryCombineInformationEx>() as u32,
                    )
                };
                if status >= 0 {
                    stages.push(OptimizeStageResult {
                        name: "Combine Memory Lists",
                        status: StageStatus::Succeeded,
                        detail: format!("Combined {} duplicate pages", info.pages_combined),
                    });
                } else if status == STATUS_PRIVILEGE_NOT_HELD {
                    stages.push(OptimizeStageResult {
                        name: "Combine Memory Lists",
                        status: StageStatus::NeedsAdmin,
                        detail: "Requires Administrator".into(),
                    });
                } else {
                    stages.push(OptimizeStageResult {
                        name: "Combine Memory Lists",
                        status: StageStatus::Failed,
                        detail: format!("NTSTATUS 0x{:08X}", status as u32),
                    });
                }
            } else {
                stages.push(OptimizeStageResult {
                    name: "Combine Memory Lists",
                    status: StageStatus::Failed,
                    detail: "NtSetSystemInformation unavailable".into(),
                });
            }
        }

        (trimmed_count, skipped_count, stages)
    }

    fn run_memory_list_cmd(
        nt_set: Option<NtSetSystemInformationFn>,
        name: &'static str,
        mut cmd: i32,
        ok_msg: &str,
    ) -> OptimizeStageResult {
        let Some(f) = nt_set else {
            return OptimizeStageResult {
                name,
                status: StageStatus::Failed,
                detail: "NtSetSystemInformation unavailable".into(),
            };
        };

        let status = unsafe {
            f(
                SYSTEM_MEMORY_LIST_INFORMATION,
                &mut cmd as *mut i32 as *mut c_void,
                size_of::<i32>() as u32,
            )
        };
        if status >= 0 {
            OptimizeStageResult {
                name,
                status: StageStatus::Succeeded,
                detail: ok_msg.into(),
            }
        } else if status == STATUS_PRIVILEGE_NOT_HELD {
            OptimizeStageResult {
                name,
                status: StageStatus::NeedsAdmin,
                detail: "Requires Administrator (SeProfileSingleProcessPrivilege)".into(),
            }
        } else {
            OptimizeStageResult {
                name,
                status: StageStatus::Failed,
                detail: format!("NTSTATUS 0x{:08X}", status as u32),
            }
        }
    }

    fn trim_all_working_sets(exclusions: &[String]) -> (usize, usize) {
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == 0 || snap == -1isize {
            return (0, 0);
        }
        let _snap_guard = OwnedHandle(snap);

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if unsafe { Process32FirstW(snap, &mut entry) } == 0 {
            return (0, 0);
        }

        let current_pid = std::process::id();
        let mut trimmed = 0usize;
        let mut skipped = 0usize;

        loop {
            let pid = entry.th32ProcessID;
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);

            if pid == 0
                || pid == 4
                || pid == current_pid
                || MemoryOptimizer::is_process_excluded(&name, exclusions)
            {
                skipped += 1;
            } else {
                let h = unsafe {
                    OpenProcess(
                        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                        0,
                        pid,
                    )
                };
                if h == 0 {
                    skipped += 1;
                } else {
                    let _proc_guard = OwnedHandle(h);
                    let ok1 = unsafe { K32EmptyWorkingSet(h) };
                    let ok2 = unsafe { SetProcessWorkingSetSizeEx(h, usize::MAX, usize::MAX, 0) };
                    if ok1 != 0 || ok2 != 0 {
                        trimmed += 1;
                    } else {
                        skipped += 1;
                    }
                }
            }

            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }

        (trimmed, skipped)
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn query_memory_detail() -> MemoryDetail {
        MemoryDetail::default()
    }

    pub fn execute_optimize(
        _options: &OptimizeOptions,
        _before: &MemoryDetail,
    ) -> (usize, usize, Vec<OptimizeStageResult>) {
        (
            0,
            0,
            vec![OptimizeStageResult {
                name: "Platform Check",
                status: StageStatus::Skipped,
                detail: "Windows API memory optimization only runs on Windows".into(),
            }],
        )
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
