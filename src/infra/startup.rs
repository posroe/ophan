use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::RenderImage;

use super::app_icon::AppIconCache;
use super::telemetry::SortDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupSource {
    UserRegistry,
    MachineRegistry,
    UserFolder,
    CommonFolder,
}

impl StartupSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserRegistry => "User Registry",
            Self::MachineRegistry => "System Registry",
            Self::UserFolder => "User Folder",
            Self::CommonFolder => "Common Folder",
        }
    }

    pub fn requires_admin(self) -> bool {
        matches!(self, Self::MachineRegistry | Self::CommonFolder)
    }

    pub fn is_registry(self) -> bool {
        matches!(self, Self::UserRegistry | Self::MachineRegistry)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupFilter {
    All,
    Enabled,
    Disabled,
}

impl StartupFilter {
    pub const ALL: [StartupFilter; 3] = [Self::All, Self::Enabled, Self::Disabled];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Enabled => "Enabled",
            Self::Disabled => "Disabled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupSortKey {
    Name,
    Source,
    Status,
}

#[derive(Clone)]
pub struct StartupAppEntry {
    pub id: String,
    pub name: String,
    pub reg_name: String,
    pub command: String,
    pub exe_path: String,
    pub source: StartupSource,
    pub enabled: bool,
    pub icon: Option<Arc<RenderImage>>,
}

/// Filters and sorts startup entries into a stable index list matching the UI table.
pub fn filtered_and_sorted_startup_indices(
    entries: &[StartupAppEntry],
    query: &str,
    filter: StartupFilter,
    sort_key: StartupSortKey,
    sort_dir: SortDir,
) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| match filter {
            StartupFilter::All => true,
            StartupFilter::Enabled => entry.enabled,
            StartupFilter::Disabled => !entry.enabled,
        })
        .filter(|(_, entry)| {
            if q.is_empty() {
                true
            } else {
                entry.name.to_ascii_lowercase().contains(&q)
                    || entry.command.to_ascii_lowercase().contains(&q)
                    || entry.source.label().to_ascii_lowercase().contains(&q)
            }
        })
        .map(|(i, _)| i)
        .collect();

    indices.sort_by(|&a_idx, &b_idx| {
        let a = &entries[a_idx];
        let b = &entries[b_idx];
        let ord = match sort_key {
            StartupSortKey::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
            StartupSortKey::Source => a
                .source
                .label()
                .cmp(b.source.label())
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())),
            StartupSortKey::Status => b
                .enabled
                .cmp(&a.enabled)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())),
        };
        match sort_dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        }
    });

    indices
}

/// Expands `%VAR%` environment placeholders inside a command or path string.
pub fn expand_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Ok(val) = std::env::var(var_name) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(var_name);
                    out.push('%');
                }
            }
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            out.push_str(after_start);
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Extracts the executable or target path from a Windows Run command string.
pub fn extract_executable_path(command: &str) -> String {
    let expanded = expand_env_vars(command.trim());
    let trimmed = expanded.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Some(after_quote) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = after_quote.find('"') {
            return after_quote[..end_quote].trim().to_string();
        }
        return after_quote.trim().to_string();
    }

    let lower = trimmed.to_ascii_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".lnk", ".msc"] {
        if let Some(idx) = lower.find(ext) {
            let end = idx + ext.len();
            if end == trimmed.len()
                || trimmed[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_whitespace())
            {
                return trimmed[..end].trim().to_string();
            }
        }
    }

    trimmed
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Decodes Windows `StartupApproved` binary flag bytes: even first byte (`0x02`/`0x06`) = enabled,
/// odd first byte (`0x03`/`0x07`) = disabled. Empty/missing treats the entry as enabled.
pub fn parse_startup_approved_enabled(bytes: &[u8]) -> bool {
    bytes.first().map(|b| (*b & 0x01) == 0).unwrap_or(true)
}

/// Encodes a 12-byte `StartupApproved` REG_BINARY payload (`0x02` = enabled, `0x03` = disabled).
pub fn encode_startup_approved_bytes(enabled: bool) -> [u8; 12] {
    let mut buf = [0u8; 12];
    buf[0] = if enabled { 0x02 } else { 0x03 };
    buf
}

pub fn collect_startup_apps(icon_cache: &mut AppIconCache) -> Vec<StartupAppEntry> {
    platform::collect_startup_apps(icon_cache)
}

pub fn set_startup_app_enabled(entry: &StartupAppEntry, enabled: bool) -> Result<(), String> {
    platform::set_startup_app_enabled(entry, enabled)
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("No filesystem path available for this entry".into());
    }
    let p = Path::new(trimmed);
    #[cfg(windows)]
    {
        if p.exists() {
            let arg = if p.is_file() {
                format!("/select,{}", p.display())
            } else {
                p.display().to_string()
            };
            std::process::Command::new("explorer.exe")
                .arg(arg)
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
            return Ok(());
        } else if let Some(parent) = p.parent()
            && parent.exists()
        {
            std::process::Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
            return Ok(());
        }
        Err(format!("Path does not exist: {}", p.display()))
    }
    #[cfg(not(windows))]
    {
        let _ = p;
        Err("Opening file location is only supported on Windows".into())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY,
        REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegEnumValueW, RegOpenKeyExW, RegSetValueExW,
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED_RUN_KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const APPROVED_FOLDER_KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn read_startup_approved_map(root: HKEY, subkey: &str) -> HashMap<String, bool> {
        let mut map = HashMap::new();
        let subkey_w = to_wide(subkey);
        let mut hkey: HKEY = 0;
        let status = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != ERROR_SUCCESS {
            return map;
        }

        let mut index = 0u32;
        let mut name_buf = vec![0u16; 512];
        let mut data_buf = vec![0u8; 64];
        loop {
            let mut name_len = name_buf.len() as u32;
            let mut data_len = data_buf.len() as u32;
            let mut val_type = 0u32;
            let rc = unsafe {
                RegEnumValueW(
                    hkey,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut val_type,
                    data_buf.as_mut_ptr(),
                    &mut data_len,
                )
            };
            if rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            if rc == ERROR_SUCCESS && val_type == REG_BINARY {
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let enabled = parse_startup_approved_enabled(&data_buf[..data_len as usize]);
                map.insert(name.to_ascii_lowercase(), enabled);
            }
            index += 1;
        }

        unsafe {
            RegCloseKey(hkey);
        }
        map
    }

    fn read_registry_run_entries(
        root: HKEY,
        source: StartupSource,
        approved: &HashMap<String, bool>,
        icon_cache: &mut AppIconCache,
        out: &mut Vec<StartupAppEntry>,
    ) {
        let subkey_w = to_wide(RUN_KEY);
        let mut hkey: HKEY = 0;
        let status = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != ERROR_SUCCESS {
            return;
        }

        let mut index = 0u32;
        let mut name_buf = vec![0u16; 512];
        let mut data_buf = vec![0u8; 4096];
        loop {
            let mut name_len = name_buf.len() as u32;
            let mut data_len = data_buf.len() as u32;
            let mut val_type = 0u32;
            let rc = unsafe {
                RegEnumValueW(
                    hkey,
                    index,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut val_type,
                    data_buf.as_mut_ptr(),
                    &mut data_len,
                )
            };
            if rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            if rc == ERROR_SUCCESS && (val_type == REG_SZ || val_type == REG_EXPAND_SZ) {
                let reg_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let u16_count = (data_len as usize) / 2;
                let mut u16_slice = Vec::with_capacity(u16_count);
                for chunk in data_buf[..u16_count * 2].chunks_exact(2) {
                    let ch = u16::from_le_bytes([chunk[0], chunk[1]]);
                    if ch == 0 {
                        break;
                    }
                    u16_slice.push(ch);
                }
                let command = String::from_utf16_lossy(&u16_slice);
                let exe_path = extract_executable_path(&command);
                let enabled = approved
                    .get(&reg_name.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(true);
                let icon = icon_cache.get_or_extract(&exe_path);

                out.push(StartupAppEntry {
                    id: format!("{:?}::{}", source, reg_name.to_ascii_lowercase()),
                    name: reg_name.clone(),
                    reg_name,
                    command,
                    exe_path,
                    source,
                    enabled,
                    icon,
                });
            }
            index += 1;
        }

        unsafe {
            RegCloseKey(hkey);
        }
    }

    fn read_startup_folder_entries(
        dir: &Path,
        source: StartupSource,
        approved: &HashMap<String, bool>,
        icon_cache: &mut AppIconCache,
        out: &mut Vec<StartupAppEntry>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for item in entries.flatten() {
            let path = item.path();
            if !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if file_name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let display_name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(file_name)
                .to_string();
            let full_str = path.display().to_string();
            let enabled = approved
                .get(&file_name.to_ascii_lowercase())
                .copied()
                .unwrap_or(true);
            let icon = icon_cache.get_or_extract(&full_str);

            out.push(StartupAppEntry {
                id: format!("{:?}::{}", source, file_name.to_ascii_lowercase()),
                name: display_name,
                reg_name: file_name.to_string(),
                command: full_str.clone(),
                exe_path: full_str,
                source,
                enabled,
                icon,
            });
        }
    }

    pub fn collect_startup_apps(icon_cache: &mut AppIconCache) -> Vec<StartupAppEntry> {
        let mut out = Vec::new();

        let hkcu_run_approved = read_startup_approved_map(HKEY_CURRENT_USER, APPROVED_RUN_KEY);
        let hklm_run_approved = read_startup_approved_map(HKEY_LOCAL_MACHINE, APPROVED_RUN_KEY);
        let hkcu_folder_approved =
            read_startup_approved_map(HKEY_CURRENT_USER, APPROVED_FOLDER_KEY);
        let hklm_folder_approved =
            read_startup_approved_map(HKEY_LOCAL_MACHINE, APPROVED_FOLDER_KEY);

        read_registry_run_entries(
            HKEY_CURRENT_USER,
            StartupSource::UserRegistry,
            &hkcu_run_approved,
            icon_cache,
            &mut out,
        );
        read_registry_run_entries(
            HKEY_LOCAL_MACHINE,
            StartupSource::MachineRegistry,
            &hklm_run_approved,
            icon_cache,
            &mut out,
        );

        if let Ok(appdata) = std::env::var("APPDATA") {
            let user_dir = Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            read_startup_folder_entries(
                &user_dir,
                StartupSource::UserFolder,
                &hkcu_folder_approved,
                icon_cache,
                &mut out,
            );
        }

        if let Ok(programdata) = std::env::var("PROGRAMDATA") {
            let common_dir =
                Path::new(&programdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            read_startup_folder_entries(
                &common_dir,
                StartupSource::CommonFolder,
                &hklm_folder_approved,
                icon_cache,
                &mut out,
            );
        }

        out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        out
    }

    pub fn set_startup_app_enabled(entry: &StartupAppEntry, enabled: bool) -> Result<(), String> {
        let (root, subkey) = match entry.source {
            StartupSource::UserRegistry => (HKEY_CURRENT_USER, APPROVED_RUN_KEY),
            StartupSource::MachineRegistry => (HKEY_LOCAL_MACHINE, APPROVED_RUN_KEY),
            StartupSource::UserFolder => (HKEY_CURRENT_USER, APPROVED_FOLDER_KEY),
            StartupSource::CommonFolder => (HKEY_LOCAL_MACHINE, APPROVED_FOLDER_KEY),
        };

        let subkey_w = to_wide(subkey);
        let mut hkey: HKEY = 0;
        let rc = unsafe {
            RegCreateKeyExW(
                root,
                subkey_w.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            if rc == ERROR_ACCESS_DENIED {
                return Err(
                    "Administrator privileges required to modify system-wide startup entries"
                        .into(),
                );
            }
            return Err(format!("Failed to open StartupApproved key (error {rc})"));
        }

        let name_w = to_wide(&entry.reg_name);
        let payload = encode_startup_approved_bytes(enabled);
        let write_rc = unsafe {
            RegSetValueExW(
                hkey,
                name_w.as_ptr(),
                0,
                REG_BINARY,
                payload.as_ptr(),
                payload.len() as u32,
            )
        };
        unsafe {
            RegCloseKey(hkey);
        }

        if write_rc != ERROR_SUCCESS {
            if write_rc == ERROR_ACCESS_DENIED {
                return Err(
                    "Administrator privileges required to modify system-wide startup entries"
                        .into(),
                );
            }
            return Err(format!("Failed to update startup state (error {write_rc})"));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn collect_startup_apps(_icon_cache: &mut AppIconCache) -> Vec<StartupAppEntry> {
        Vec::new()
    }

    pub fn set_startup_app_enabled(_entry: &StartupAppEntry, _enabled: bool) -> Result<(), String> {
        Err("Startup management is only supported on Windows".into())
    }
}
