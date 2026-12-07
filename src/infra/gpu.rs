use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};

use serde::Serialize;
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuEngineUsage {
    pub name: String,
    pub utilization_pct: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GpuAdapterInfo {
    pub index: usize,
    pub name: String,
    pub vendor: String,
    pub luid_high: i32,
    pub luid_low: u32,
    pub utilization_pct: f32,
    pub dedicated_used_bytes: u64,
    pub dedicated_total_bytes: u64,
    pub shared_used_bytes: u64,
    pub shared_total_bytes: u64,
    pub engines: Vec<GpuEngineUsage>,
    pub temperature_c: Option<f32>,
    pub graphics_clock_mhz: Option<u32>,
    pub memory_clock_mhz: Option<u32>,
    pub power_watts: Option<f32>,
    pub fan_speed_pct: Option<u32>,
}

impl GpuAdapterInfo {
    pub fn vram_used_pct(&self) -> f32 {
        if self.dedicated_total_bytes == 0 {
            0.0
        } else {
            (self.dedicated_used_bytes as f64 / self.dedicated_total_bytes as f64 * 100.0)
                .clamp(0.0, 100.0) as f32
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct GpuSample {
    pub adapters: Vec<GpuAdapterInfo>,
    pub process_gpu_pct: HashMap<u32, f32>,
    pub process_vram_bytes: HashMap<u32, u64>,
}

// ============================================================================
// Pure PDH instance string parsers (unit-testable without hardware/COM)
// ============================================================================

/// Extracts PID from PDH GPU instance names such as
/// `pid_1234_luid_0x00000000_0x00012ABC_phys_0_eng_0_engtype_3D`.
pub fn parse_gpu_instance_pid(instance: &str) -> Option<u32> {
    let rest = instance.strip_prefix("pid_")?;
    let end = rest.find('_').unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

/// Extracts `(luid_high, luid_low)` from PDH GPU instance names containing
/// `luid_0xHHHHHHHH_0xLLLLLLLL`.
pub fn parse_gpu_instance_luid(instance: &str) -> Option<(i32, u32)> {
    let idx = instance.find("luid_")?;
    let after = &instance[idx + 5..];
    let mut parts = after.split('_');
    let hi_str = parts.next()?;
    let lo_str = parts.next()?;
    let hi_u32 = parse_hex_u32(hi_str)?;
    let lo_u32 = parse_hex_u32(lo_str)?;
    Some((hi_u32 as i32, lo_u32))
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    let stripped = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    u32::from_str_radix(stripped, 16).ok()
}

/// Extracts and formats the engine name from PDH GPU Engine instance names.
pub fn parse_gpu_instance_engine(instance: &str) -> Option<String> {
    if let Some(idx) = instance.find("engtype_") {
        let raw = &instance[idx + 8..];
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(humanize_engine_name(trimmed));
        }
    }
    if let Some(idx) = instance.find("_eng_") {
        let after = &instance[idx + 5..];
        let num = after.split('_').next().unwrap_or("");
        if !num.is_empty() {
            return Some(format!("Engine {num}"));
        }
    }
    None
}

fn humanize_engine_name(raw: &str) -> String {
    match raw {
        "3D" => "3D".to_string(),
        "Copy" => "Copy".to_string(),
        "Compute" => "Compute".to_string(),
        "VideoDecode" => "Video Decode".to_string(),
        "VideoEncode" => "Video Encode".to_string(),
        "VideoProcessing" => "Video Processing".to_string(),
        "VideoCodec" => "Video Codec".to_string(),
        "HighPriority3D" => "High Priority 3D".to_string(),
        "HighPriorityCompute" => "High Priority Compute".to_string(),
        "Security" => "Security".to_string(),
        "VR" => "VR".to_string(),
        "GDI" | "GdiRender" => "GDI Render".to_string(),
        other => other.replace('_', " "),
    }
}

fn vendor_from_pci_id(vendor_id: u32, name: &str) -> String {
    match vendor_id {
        0x10DE => "NVIDIA".to_string(),
        0x1002 | 0x1022 => "AMD".to_string(),
        0x8086 => "Intel".to_string(),
        0x1414 => "Microsoft".to_string(),
        0x5143 => "Qualcomm".to_string(),
        _ => {
            let lower = name.to_ascii_lowercase();
            if lower.contains("nvidia") || lower.contains("geforce") || lower.contains("rtx") {
                "NVIDIA".to_string()
            } else if lower.contains("amd") || lower.contains("radeon") {
                "AMD".to_string()
            } else if lower.contains("intel") {
                "Intel".to_string()
            } else if lower.contains("microsoft") {
                "Microsoft".to_string()
            } else {
                "Unknown".to_string()
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ============================================================================
// DXGI minimal COM FFI (`dxgi.dll`)
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_IDXGIFACTORY1: Guid = Guid {
    data1: 0x770aae78,
    data2: 0xf26f,
    data3: 0x4dba,
    data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
struct DxgiAdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    adapter_luid: Luid,
    flags: u32,
}

const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;

type CreateDxgiFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> i32;
type IUnknownReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type EnumAdapters1Fn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type GetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32;

unsafe fn com_vtable(obj: *mut c_void) -> *const *const c_void {
    unsafe { *(obj as *const *const *const c_void) }
}

unsafe fn com_release(obj: *mut c_void) {
    if !obj.is_null() {
        let vt = unsafe { com_vtable(obj) };
        let release: IUnknownReleaseFn = unsafe { std::mem::transmute(*vt.add(2)) };
        unsafe { release(obj) };
    }
}

struct DxgiAdapterBase {
    name: String,
    vendor: String,
    luid_high: i32,
    luid_low: u32,
    dedicated_total_bytes: u64,
    shared_total_bytes: u64,
    is_software: bool,
}

fn enumerate_dxgi_adapters() -> Vec<DxgiAdapterBase> {
    let dll_name = to_wide_null("dxgi.dll");
    let module: HMODULE = unsafe { LoadLibraryW(dll_name.as_ptr()) };
    if module == 0 {
        return Vec::new();
    }

    let mut adapters = Vec::new();
    let proc = unsafe { GetProcAddress(module, b"CreateDXGIFactory1\0".as_ptr()) };
    if let Some(func_ptr) = proc {
        let create_factory: CreateDxgiFactory1Fn = unsafe { std::mem::transmute(func_ptr) };
        let mut factory: *mut c_void = null_mut();
        let hr = unsafe { create_factory(&IID_IDXGIFACTORY1, &mut factory) };
        if hr >= 0 && !factory.is_null() {
            let factory_vt = unsafe { com_vtable(factory) };
            let enum_adapters1: EnumAdapters1Fn = unsafe { std::mem::transmute(*factory_vt.add(12)) };

            let mut idx = 0u32;
            loop {
                let mut adapter: *mut c_void = null_mut();
                let hr_enum = unsafe { enum_adapters1(factory, idx, &mut adapter) };
                if hr_enum < 0 || adapter.is_null() {
                    break;
                }

                let adapter_vt = unsafe { com_vtable(adapter) };
                let get_desc1: GetDesc1Fn = unsafe { std::mem::transmute(*adapter_vt.add(10)) };
                let mut desc: DxgiAdapterDesc1 = unsafe { std::mem::zeroed() };
                if unsafe { get_desc1(adapter, &mut desc) } >= 0 {
                    let len = desc
                        .description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.description.len());
                    let name = String::from_utf16_lossy(&desc.description[..len])
                        .trim()
                        .to_string();
                    let vendor = vendor_from_pci_id(desc.vendor_id, &name);
                    adapters.push(DxgiAdapterBase {
                        name,
                        vendor,
                        luid_high: desc.adapter_luid.high_part,
                        luid_low: desc.adapter_luid.low_part,
                        dedicated_total_bytes: desc.dedicated_video_memory as u64,
                        shared_total_bytes: desc.shared_system_memory as u64,
                        is_software: (desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE) != 0,
                    });
                }

                unsafe { com_release(adapter) };
                idx += 1;
            }

            unsafe { com_release(factory) };
        }
    }

    unsafe { FreeLibrary(module) };

    if adapters.iter().any(|a| !a.is_software) {
        adapters.retain(|a| !a.is_software);
    }
    adapters.sort_by(|a, b| b.dedicated_total_bytes.cmp(&a.dedicated_total_bytes));
    adapters
}

// ============================================================================
// PDH GPU performance counter wrapper (`pdh.dll`)
// ============================================================================

const PDH_MORE_DATA: u32 = 0x8000_07D2;
const PDH_FMT_DOUBLE: u32 = 0x0000_0200;

#[repr(C)]
union PdhFmtCounterValueUnion {
    long_value: i32,
    double_value: f64,
    large_value: i64,
    ansi_string_value: *const u8,
    wide_string_value: *const u16,
}

#[repr(C)]
struct PdhFmtCounterValue {
    c_status: u32,
    value: PdhFmtCounterValueUnion,
}

#[repr(C)]
struct PdhFmtCounterValueItemW {
    sz_name: *mut u16,
    fmt_value: PdhFmtCounterValue,
}

type PdhOpenQueryWFn = unsafe extern "system" fn(*const u16, usize, *mut isize) -> u32;
type PdhAddEnglishCounterWFn =
    unsafe extern "system" fn(isize, *const u16, usize, *mut isize) -> u32;
type PdhCollectQueryDataFn = unsafe extern "system" fn(isize) -> u32;
type PdhGetFormattedCounterArrayWFn =
    unsafe extern "system" fn(isize, u32, *mut u32, *mut u32, *mut PdhFmtCounterValueItemW) -> u32;
type PdhCloseQueryFn = unsafe extern "system" fn(isize) -> u32;

struct PdhGpuCounters {
    module: HMODULE,
    query: isize,
    c_engine_util: isize,
    c_adapter_ded: isize,
    c_adapter_shared: isize,
    c_proc_ded: isize,
    collect_fn: PdhCollectQueryDataFn,
    get_array_fn: PdhGetFormattedCounterArrayWFn,
    close_fn: PdhCloseQueryFn,
    scratch: Vec<u64>,
}

impl PdhGpuCounters {
    fn open() -> Option<Self> {
        let dll_name = to_wide_null("pdh.dll");
        let module: HMODULE = unsafe { LoadLibraryW(dll_name.as_ptr()) };
        if module == 0 {
            return None;
        }

        let load_ok = || -> Option<Self> {
            let open_fn: PdhOpenQueryWFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"PdhOpenQueryW\0".as_ptr())?)
            };
            let add_fn: PdhAddEnglishCounterWFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"PdhAddEnglishCounterW\0".as_ptr())?)
            };
            let collect_fn: PdhCollectQueryDataFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"PdhCollectQueryData\0".as_ptr())?)
            };
            let get_array_fn: PdhGetFormattedCounterArrayWFn = unsafe {
                std::mem::transmute(GetProcAddress(
                    module,
                    b"PdhGetFormattedCounterArrayW\0".as_ptr(),
                )?)
            };
            let close_fn: PdhCloseQueryFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"PdhCloseQuery\0".as_ptr())?)
            };

            let mut query: isize = 0;
            if unsafe { open_fn(null(), 0, &mut query) } != 0 || query == 0 {
                return None;
            }

            let add_counter = |path: &str| -> isize {
                let w = to_wide_null(path);
                let mut h: isize = 0;
                if unsafe { add_fn(query, w.as_ptr(), 0, &mut h) } == 0 {
                    h
                } else {
                    0
                }
            };

            let c_engine_util = add_counter(r"\GPU Engine(*)\Utilization Percentage");
            let c_adapter_ded = add_counter(r"\GPU Adapter Memory(*)\Dedicated Usage");
            let c_adapter_shared = add_counter(r"\GPU Adapter Memory(*)\Shared Usage");
            let c_proc_ded = add_counter(r"\GPU Process Memory(*)\Dedicated Usage");

            // Initial baseline sample so first UI render receives live rates cleanly.
            let _ = unsafe { collect_fn(query) };

            Some(Self {
                module,
                query,
                c_engine_util,
                c_adapter_ded,
                c_adapter_shared,
                c_proc_ded,
                collect_fn,
                get_array_fn,
                close_fn,
                scratch: vec![0u64; 4096],
            })
        };

        let result = load_ok();
        if result.is_none() {
            unsafe { FreeLibrary(module) };
        }
        result
    }

    fn read_array(&mut self, counter: isize) -> Vec<(String, f64)> {
        if counter == 0 {
            return Vec::new();
        }
        let mut buf_size = (self.scratch.len() * std::mem::size_of::<u64>()) as u32;
        let mut item_count = 0u32;

        let mut status = unsafe {
            (self.get_array_fn)(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                self.scratch.as_mut_ptr() as *mut PdhFmtCounterValueItemW,
            )
        };

        if status == PDH_MORE_DATA && buf_size > 0 {
            let needed_u64 = (buf_size as usize).div_ceil(std::mem::size_of::<u64>());
            self.scratch.resize(needed_u64, 0);
            status = unsafe {
                (self.get_array_fn)(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    self.scratch.as_mut_ptr() as *mut PdhFmtCounterValueItemW,
                )
            };
        }

        if status != 0 || item_count == 0 {
            return Vec::new();
        }

        let items = unsafe {
            std::slice::from_raw_parts(
                self.scratch.as_ptr() as *const PdhFmtCounterValueItemW,
                item_count as usize,
            )
        };

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            if item.fmt_value.c_status != 0 || item.sz_name.is_null() {
                continue;
            }
            let val = unsafe { item.fmt_value.value.double_value };
            if !val.is_finite() {
                continue;
            }
            let mut len = 0usize;
            while unsafe { *item.sz_name.add(len) } != 0 {
                len += 1;
            }
            let name_slice = unsafe { std::slice::from_raw_parts(item.sz_name, len) };
            let name = String::from_utf16_lossy(name_slice);
            out.push((name, val));
        }
        out
    }

    fn collect_metrics(&mut self) -> PdhSnapshot {
        let mut snap = PdhSnapshot::default();
        let status = unsafe { (self.collect_fn)(self.query) };
        if status != 0 {
            return snap;
        }

        // 1. GPU Engine Utilization (%) per (luid, engine) and per PID
        let engine_items = self.read_array(self.c_engine_util);
        let mut proc_luid_eng: HashMap<(u32, (i32, u32), String), f64> = HashMap::new();

        for (inst, val) in engine_items {
            let val = val.clamp(0.0, 100.0);
            let Some(luid) = parse_gpu_instance_luid(&inst) else {
                continue;
            };
            let eng = parse_gpu_instance_engine(&inst).unwrap_or_else(|| "Other".into());

            *snap
                .adapter_engine_pct
                .entry((luid, eng.clone()))
                .or_insert(0.0) += val;

            if let Some(pid) = parse_gpu_instance_pid(&inst) {
                *proc_luid_eng.entry((pid, luid, eng)).or_insert(0.0) += val;
            }
        }

        for ((pid, _luid, _eng), eng_pct) in proc_luid_eng {
            let cur = snap.process_gpu_pct.entry(pid).or_insert(0.0);
            if eng_pct as f32 > *cur {
                *cur = eng_pct as f32;
            }
        }

        // 2. Adapter Dedicated VRAM Usage
        for (inst, val) in self.read_array(self.c_adapter_ded) {
            if let Some(luid) = parse_gpu_instance_luid(&inst) {
                let bytes = val.max(0.0) as u64;
                let entry = snap.adapter_dedicated_used.entry(luid).or_insert(0);
                *entry = (*entry).max(bytes);
            }
        }

        // 3. Adapter Shared Usage
        for (inst, val) in self.read_array(self.c_adapter_shared) {
            if let Some(luid) = parse_gpu_instance_luid(&inst) {
                let bytes = val.max(0.0) as u64;
                let entry = snap.adapter_shared_used.entry(luid).or_insert(0);
                *entry = (*entry).max(bytes);
            }
        }

        // 4. Per-Process Dedicated VRAM Usage
        for (inst, val) in self.read_array(self.c_proc_ded) {
            if let Some(pid) = parse_gpu_instance_pid(&inst) {
                let bytes = val.max(0.0) as u64;
                *snap.process_vram_bytes.entry(pid).or_insert(0) += bytes;
            }
        }

        snap
    }
}

impl Drop for PdhGpuCounters {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe { (self.close_fn)(self.query) };
        }
        if self.module != 0 {
            unsafe { FreeLibrary(self.module) };
        }
    }
}

#[derive(Default)]
struct PdhSnapshot {
    adapter_engine_pct: HashMap<((i32, u32), String), f64>,
    adapter_dedicated_used: HashMap<(i32, u32), u64>,
    adapter_shared_used: HashMap<(i32, u32), u64>,
    process_gpu_pct: HashMap<u32, f32>,
    process_vram_bytes: HashMap<u32, u64>,
}

// ============================================================================
// Optional NVIDIA NVML Telemetry (`nvml.dll`)
// ============================================================================

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type NvmlInitFn = unsafe extern "C" fn() -> i32;
type NvmlShutdownFn = unsafe extern "C" fn() -> i32;
type NvmlDeviceGetCountFn = unsafe extern "C" fn(*mut u32) -> i32;
type NvmlDeviceGetHandleByIndexFn = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlDeviceGetNameFn = unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> i32;
type NvmlDeviceGetTemperatureFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type NvmlDeviceGetClockInfoFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type NvmlDeviceGetPowerUsageFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type NvmlDeviceGetFanSpeedFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type NvmlDeviceGetMemoryInfoFn = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32;

struct NvmlDeviceStats {
    name: String,
    temperature_c: Option<f32>,
    graphics_clock_mhz: Option<u32>,
    memory_clock_mhz: Option<u32>,
    power_watts: Option<f32>,
    fan_speed_pct: Option<u32>,
    vram_used_bytes: Option<u64>,
}

struct NvmlLib {
    module: HMODULE,
    shutdown_fn: NvmlShutdownFn,
    get_count_fn: NvmlDeviceGetCountFn,
    get_handle_fn: NvmlDeviceGetHandleByIndexFn,
    get_name_fn: NvmlDeviceGetNameFn,
    get_temp_fn: Option<NvmlDeviceGetTemperatureFn>,
    get_clock_fn: Option<NvmlDeviceGetClockInfoFn>,
    get_power_fn: Option<NvmlDeviceGetPowerUsageFn>,
    get_fan_fn: Option<NvmlDeviceGetFanSpeedFn>,
    get_mem_fn: Option<NvmlDeviceGetMemoryInfoFn>,
}

impl NvmlLib {
    fn try_load() -> Option<Self> {
        let candidates = [
            "nvml.dll",
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
        ];
        let mut module: HMODULE = 0;
        for cand in candidates {
            let w = to_wide_null(cand);
            module = unsafe { LoadLibraryW(w.as_ptr()) };
            if module != 0 {
                break;
            }
        }
        if module == 0 {
            return None;
        }

        let load_ok = || -> Option<Self> {
            let init_fn: NvmlInitFn = unsafe {
                std::mem::transmute(
                    GetProcAddress(module, b"nvmlInit_v2\0".as_ptr())
                        .or_else(|| GetProcAddress(module, b"nvmlInit\0".as_ptr()))?,
                )
            };
            let shutdown_fn: NvmlShutdownFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"nvmlShutdown\0".as_ptr())?)
            };
            if unsafe { init_fn() } != 0 {
                return None;
            }

            let get_count_fn: NvmlDeviceGetCountFn = unsafe {
                std::mem::transmute(
                    GetProcAddress(module, b"nvmlDeviceGetCount_v2\0".as_ptr())
                        .or_else(|| GetProcAddress(module, b"nvmlDeviceGetCount\0".as_ptr()))?,
                )
            };
            let get_handle_fn: NvmlDeviceGetHandleByIndexFn = unsafe {
                std::mem::transmute(
                    GetProcAddress(module, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr())
                        .or_else(|| {
                            GetProcAddress(module, b"nvmlDeviceGetHandleByIndex\0".as_ptr())
                        })?,
                )
            };
            let get_name_fn: NvmlDeviceGetNameFn = unsafe {
                std::mem::transmute(GetProcAddress(module, b"nvmlDeviceGetName\0".as_ptr())?)
            };

            let get_temp_fn = unsafe {
                GetProcAddress(module, b"nvmlDeviceGetTemperature\0".as_ptr())
                    .map(|p| std::mem::transmute(p))
            };
            let get_clock_fn = unsafe {
                GetProcAddress(module, b"nvmlDeviceGetClockInfo\0".as_ptr())
                    .map(|p| std::mem::transmute(p))
            };
            let get_power_fn = unsafe {
                GetProcAddress(module, b"nvmlDeviceGetPowerUsage\0".as_ptr())
                    .map(|p| std::mem::transmute(p))
            };
            let get_fan_fn = unsafe {
                GetProcAddress(module, b"nvmlDeviceGetFanSpeed\0".as_ptr())
                    .map(|p| std::mem::transmute(p))
            };
            let get_mem_fn = unsafe {
                GetProcAddress(module, b"nvmlDeviceGetMemoryInfo\0".as_ptr())
                    .map(|p| std::mem::transmute(p))
            };

            Some(Self {
                module,
                shutdown_fn,
                get_count_fn,
                get_handle_fn,
                get_name_fn,
                get_temp_fn,
                get_clock_fn,
                get_power_fn,
                get_fan_fn,
                get_mem_fn,
            })
        };

        let res = load_ok();
        if res.is_none() {
            unsafe { FreeLibrary(module) };
        }
        res
    }

    fn query_all(&self) -> Vec<NvmlDeviceStats> {
        let mut count = 0u32;
        if unsafe { (self.get_count_fn)(&mut count) } != 0 || count == 0 {
            return Vec::new();
        }

        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let mut handle: *mut c_void = null_mut();
            if unsafe { (self.get_handle_fn)(i, &mut handle) } != 0 || handle.is_null() {
                continue;
            }

            let mut name_buf = [0i8; 96];
            let name = if unsafe {
                (self.get_name_fn)(handle, name_buf.as_mut_ptr(), name_buf.len() as u32)
            } == 0
            {
                unsafe { CStr::from_ptr(name_buf.as_ptr()) }
                    .to_string_lossy()
                    .trim()
                    .to_string()
            } else {
                format!("NVIDIA GPU {i}")
            };

            let temperature_c = self.get_temp_fn.and_then(|f| {
                let mut t = 0u32;
                (unsafe { f(handle, 0, &mut t) } == 0).then_some(t as f32)
            });
            let graphics_clock_mhz = self.get_clock_fn.and_then(|f| {
                let mut c = 0u32;
                (unsafe { f(handle, 0, &mut c) } == 0).then_some(c)
            });
            let memory_clock_mhz = self.get_clock_fn.and_then(|f| {
                let mut c = 0u32;
                (unsafe { f(handle, 2, &mut c) } == 0).then_some(c)
            });
            let power_watts = self.get_power_fn.and_then(|f| {
                let mut mw = 0u32;
                (unsafe { f(handle, &mut mw) } == 0).then_some(mw as f32 / 1000.0)
            });
            let fan_speed_pct = self.get_fan_fn.and_then(|f| {
                let mut pct = 0u32;
                (unsafe { f(handle, &mut pct) } == 0).then_some(pct)
            });
            let vram_used_bytes = self.get_mem_fn.and_then(|f| {
                let mut mem: NvmlMemory = unsafe { std::mem::zeroed() };
                (unsafe { f(handle, &mut mem) } == 0).then_some(mem.used)
            });

            out.push(NvmlDeviceStats {
                name,
                temperature_c,
                graphics_clock_mhz,
                memory_clock_mhz,
                power_watts,
                fan_speed_pct,
                vram_used_bytes,
            });
        }
        out
    }
}

impl Drop for NvmlLib {
    fn drop(&mut self) {
        unsafe { (self.shutdown_fn)() };
        if self.module != 0 {
            unsafe { FreeLibrary(self.module) };
        }
    }
}

// ============================================================================
// Public Monitor
// ============================================================================

pub struct GpuMonitor {
    dxgi_adapters: Vec<DxgiAdapterBase>,
    pdh: Option<PdhGpuCounters>,
    nvml: Option<NvmlLib>,
}

// Win32 handles (HMODULE, PDH HQUERY/HCOUNTER, NVML module) are thread-safe to transfer across
// `TelemetryCollector`'s background thread once synchronized by `Mutex<TelemetryCollector>`.
unsafe impl Send for GpuMonitor {}

impl GpuMonitor {
    pub fn new() -> Self {
        Self {
            dxgi_adapters: enumerate_dxgi_adapters(),
            pdh: PdhGpuCounters::open(),
            nvml: NvmlLib::try_load(),
        }
    }

    pub fn collect(&mut self) -> GpuSample {
        if self.dxgi_adapters.is_empty() {
            self.dxgi_adapters = enumerate_dxgi_adapters();
        }

        let pdh_snap = self
            .pdh
            .as_mut()
            .map(PdhGpuCounters::collect_metrics)
            .unwrap_or_default();
        let nvml_devs = self.nvml.as_ref().map(NvmlLib::query_all).unwrap_or_default();

        let mut nvidia_ord = 0usize;
        let mut adapters = Vec::with_capacity(self.dxgi_adapters.len());

        for (index, base) in self.dxgi_adapters.iter().enumerate() {
            let luid = (base.luid_high, base.luid_low);
            let mut engines: Vec<GpuEngineUsage> = pdh_snap
                .adapter_engine_pct
                .iter()
                .filter_map(|((e_luid, eng_name), &val)| {
                    if *e_luid == luid {
                        Some(GpuEngineUsage {
                            name: eng_name.clone(),
                            utilization_pct: (val as f32).clamp(0.0, 100.0),
                        })
                    } else {
                        None
                    }
                })
                .collect();

            engines.sort_by(|a, b| {
                b.utilization_pct
                    .partial_cmp(&a.utilization_pct)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.name.cmp(&b.name))
            });

            let utilization_pct = engines
                .iter()
                .map(|e| e.utilization_pct)
                .fold(0.0f32, f32::max);

            let mut dedicated_used_bytes = pdh_snap
                .adapter_dedicated_used
                .get(&luid)
                .copied()
                .unwrap_or(0);
            let shared_used_bytes = pdh_snap
                .adapter_shared_used
                .get(&luid)
                .copied()
                .unwrap_or(0);

            let mut info = GpuAdapterInfo {
                index,
                name: base.name.clone(),
                vendor: base.vendor.clone(),
                luid_high: base.luid_high,
                luid_low: base.luid_low,
                utilization_pct,
                dedicated_used_bytes,
                dedicated_total_bytes: base.dedicated_total_bytes,
                shared_used_bytes,
                shared_total_bytes: base.shared_total_bytes,
                engines,
                temperature_c: None,
                graphics_clock_mhz: None,
                memory_clock_mhz: None,
                power_watts: None,
                fan_speed_pct: None,
            };

            if base.vendor == "NVIDIA" && !nvml_devs.is_empty() {
                let lower_name = base.name.to_ascii_lowercase();
                let matched = nvml_devs
                    .iter()
                    .find(|d| {
                        let d_low = d.name.to_ascii_lowercase();
                        !d_low.is_empty() && (lower_name.contains(&d_low) || d_low.contains(&lower_name))
                    })
                    .or_else(|| nvml_devs.get(nvidia_ord));
                nvidia_ord += 1;

                if let Some(nv) = matched {
                    info.temperature_c = nv.temperature_c;
                    info.graphics_clock_mhz = nv.graphics_clock_mhz;
                    info.memory_clock_mhz = nv.memory_clock_mhz;
                    info.power_watts = nv.power_watts;
                    info.fan_speed_pct = nv.fan_speed_pct;
                    if info.dedicated_used_bytes == 0 {
                        if let Some(used) = nv.vram_used_bytes {
                            dedicated_used_bytes = used;
                            info.dedicated_used_bytes = dedicated_used_bytes;
                        }
                    }
                }
            }

            adapters.push(info);
        }

        GpuSample {
            adapters,
            process_gpu_pct: pdh_snap.process_gpu_pct,
            process_vram_bytes: pdh_snap.process_vram_bytes,
        }
    }
}
