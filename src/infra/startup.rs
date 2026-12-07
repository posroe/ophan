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
        match self {
            Self::MachineRegistry => true,
            Self::CommonFolder => cfg!(windows),
            Self::UserRegistry | Self::UserFolder => false,
        }
    }

    pub fn is_system(self) -> bool {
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

#[cfg(any(test, target_os = "linux"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct DesktopEntry {
    name: Option<String>,
    exec: Option<String>,
    icon: Option<String>,
    hidden: bool,
    gnome_enabled: Option<bool>,
}

/// Parses the `[Desktop Entry]` group of a freedesktop autostart file.
#[cfg(any(test, target_os = "linux"))]
fn parse_desktop_entry(text: &str) -> Option<DesktopEntry> {
    let mut entry = DesktopEntry {
        name: None,
        exec: None,
        icon: None,
        hidden: false,
        gnome_enabled: None,
    };
    let mut in_desktop_entry = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" if entry.name.is_none() => entry.name = Some(value.to_string()),
            "Exec" if entry.exec.is_none() => entry.exec = Some(value.to_string()),
            "Icon" if entry.icon.is_none() => entry.icon = Some(value.to_string()),
            "Hidden" => entry.hidden = value.eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-enabled" if !value.is_empty() => {
                entry.gnome_enabled = Some(value.eq_ignore_ascii_case("true"));
            }
            _ => {}
        }
    }

    if entry.name.is_none() && entry.exec.is_none() {
        None
    } else {
        Some(entry)
    }
}

#[cfg(any(test, target_os = "macos"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct LaunchAgentEntry {
    label: Option<String>,
    command: Option<String>,
    disabled: bool,
}

#[cfg(any(test, target_os = "macos"))]
fn xml_unescape(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(any(test, target_os = "macos"))]
fn plist_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let idx = text.find(&needle)? + needle.len();
    let rest = &text[idx..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")? + start;
    Some(xml_unescape(&rest[start..end]))
}

#[cfg(any(test, target_os = "macos"))]
fn plist_first_array_string(text: &str) -> Option<String> {
    let idx = text.find("<key>ProgramArguments</key>")?;
    let rest = &text[idx..];
    let array = rest.find("<array>")?;
    let rest = &rest[array..];
    let start = rest.find("<string>")? + "<string>".len();
    let end = rest[start..].find("</string>")? + start;
    Some(xml_unescape(&rest[start..end]))
}

#[cfg(any(test, target_os = "macos"))]
fn plist_bool(text: &str, key: &str) -> bool {
    let needle = format!("<key>{key}</key>");
    let Some(idx) = text.find(&needle) else {
        return false;
    };
    let rest = &text[idx + needle.len()..];
    rest.trim_start().starts_with("<true")
}

/// Extracts the fields Ophan needs from a launchd property list.
#[cfg(any(test, target_os = "macos"))]
fn parse_launch_agent_plist(text: &str) -> LaunchAgentEntry {
    let command = plist_first_array_string(text).or_else(|| plist_string(text, "Program"));
    LaunchAgentEntry {
        label: plist_string(text, "Label"),
        command,
        disabled: plist_bool(text, "Disabled"),
    }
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
        Err("Opening the file location is not supported on this platform".into())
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

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::collections::HashSet;
    use std::path::PathBuf;

    fn user_autostart_dir() -> Option<PathBuf> {
        if let Ok(config) = std::env::var("XDG_CONFIG_HOME")
            && !config.is_empty()
        {
            return Some(Path::new(&config).join("autostart"));
        }
        std::env::var("HOME")
            .ok()
            .filter(|home| !home.is_empty())
            .map(|home| Path::new(&home).join(".config/autostart"))
    }

    fn read_desktop_dir(
        dir: &Path,
        source: StartupSource,
        icon_cache: &mut AppIconCache,
        seen: &mut HashSet<String>,
        out: &mut Vec<StartupAppEntry>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for item in entries.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !seen.insert(file_name.to_ascii_lowercase()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some(entry) = parse_desktop_entry(&text) else {
                continue;
            };
            let display_name = entry
                .name
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or(file_name)
                        .to_string()
                });
            let command = entry.exec.unwrap_or_default();
            let mut exe_path = extract_executable_path(&command);
            if exe_path.is_empty() {
                if let Some(icon) = entry.icon.filter(|icon| icon.starts_with('/')) {
                    exe_path = icon;
                }
            }
            let enabled = !entry.hidden && entry.gnome_enabled != Some(false);
            let icon = icon_cache.get_or_extract(&exe_path);
            let full_path = path.display().to_string();

            out.push(StartupAppEntry {
                id: full_path.clone(),
                name: display_name,
                reg_name: full_path,
                command,
                exe_path,
                source,
                enabled,
                icon,
            });
        }
    }

    pub fn collect_startup_apps(icon_cache: &mut AppIconCache) -> Vec<StartupAppEntry> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if let Some(user_dir) = user_autostart_dir() {
            read_desktop_dir(
                &user_dir,
                StartupSource::UserFolder,
                icon_cache,
                &mut seen,
                &mut out,
            );
        }
        read_desktop_dir(
            Path::new("/etc/xdg/autostart"),
            StartupSource::CommonFolder,
            icon_cache,
            &mut seen,
            &mut out,
        );
        out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        out
    }

    pub fn set_startup_app_enabled(entry: &StartupAppEntry, enabled: bool) -> Result<(), String> {
        let source_path = Path::new(&entry.reg_name);
        let file_name = source_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "Startup entry has no file name".to_string())?;
        let dest_dir =
            user_autostart_dir().ok_or_else(|| "Cannot locate the user autostart directory".to_string())?;
        std::fs::create_dir_all(&dest_dir)
            .map_err(|err| format!("Failed to create {}: {err}", dest_dir.display()))?;

        // Override in the user autostart directory with the core keys only.
        let body = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={}\nHidden={}\nX-GNOME-Autostart-enabled={}\n",
            entry.name,
            entry.command,
            if enabled { "false" } else { "true" },
            if enabled { "true" } else { "false" },
        );
        let dest = dest_dir.join(file_name);
        std::fs::write(&dest, body).map_err(|err| format!("Failed to write {}: {err}", dest.display()))
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::collections::HashSet;

    fn home_dir() -> Option<std::path::PathBuf> {
        std::env::var("HOME")
            .ok()
            .filter(|home| !home.is_empty())
            .map(std::path::PathBuf::from)
    }

    fn read_launch_agent_dir(
        dir: &Path,
        source: StartupSource,
        icon_cache: &mut AppIconCache,
        seen: &mut HashSet<String>,
        out: &mut Vec<StartupAppEntry>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for item in entries.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("plist") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !seen.insert(file_name.to_ascii_lowercase()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let entry = parse_launch_agent_plist(&text);
            let display_name = entry
                .label
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or(file_name)
                        .to_string()
                });
            let command = entry.command.unwrap_or_default();
            let exe_path = extract_executable_path(&command);
            let icon = icon_cache.get_or_extract(&exe_path);
            let full_path = path.display().to_string();

            out.push(StartupAppEntry {
                id: full_path.clone(),
                name: display_name,
                reg_name: full_path,
                command,
                exe_path,
                source,
                enabled: !entry.disabled,
                icon,
            });
        }
    }

    pub fn collect_startup_apps(icon_cache: &mut AppIconCache) -> Vec<StartupAppEntry> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        if let Some(home) = home_dir() {
            read_launch_agent_dir(
                &home.join("Library/LaunchAgents"),
                StartupSource::UserFolder,
                icon_cache,
                &mut seen,
                &mut out,
            );
        }
        read_launch_agent_dir(
            Path::new("/Library/LaunchAgents"),
            StartupSource::CommonFolder,
            icon_cache,
            &mut seen,
            &mut out,
        );
        out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        out
    }

    pub fn set_startup_app_enabled(_entry: &StartupAppEntry, _enabled: bool) -> Result<(), String> {
        Err("Startup entries are read-only on macOS".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_entry_and_ignores_localized_names() {
        let text = "[Desktop Entry]\nType=Application\nName=Test App\nName[th]=แอปทดสอบ\nExec=/usr/bin/test --flag %U\nIcon=test\nHidden=false\nX-GNOME-Autostart-enabled=true\n\n[Desktop Action new]\nName=New Window\nExec=/usr/bin/test --new\n";
        let entry = parse_desktop_entry(text).unwrap();
        assert_eq!(entry.name.as_deref(), Some("Test App"));
        assert_eq!(entry.exec.as_deref(), Some("/usr/bin/test --flag %U"));
        assert_eq!(entry.icon.as_deref(), Some("test"));
        assert!(!entry.hidden);
        assert_eq!(entry.gnome_enabled, Some(true));
    }

    #[test]
    fn desktop_entry_hidden_or_gnome_disabled_is_disabled() {
        let hidden = parse_desktop_entry("[Desktop Entry]\nName=X\nExec=x\nHidden=true\n").unwrap();
        assert!(hidden.hidden);
        let gnome = parse_desktop_entry(
            "[Desktop Entry]\nName=X\nExec=x\nX-GNOME-Autostart-enabled=false\n",
        )
        .unwrap();
        assert_eq!(gnome.gnome_enabled, Some(false));
    }

    #[test]
    fn rejects_desktop_text_without_entry_keys() {
        assert!(parse_desktop_entry("[Desktop Entry]\nType=Application\n").is_none());
        assert!(parse_desktop_entry("garbage").is_none());
    }

    #[test]
    fn parses_launch_agent_plist() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.example.agent</string>
    <key>ProgramArguments</key>
    <array>
        <string>/usr/local/bin/agent</string>
        <string>--background</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>Disabled</key>
    <false/>
</dict>
</plist>"#;
        let entry = parse_launch_agent_plist(text);
        assert_eq!(entry.label.as_deref(), Some("com.example.agent"));
        assert_eq!(entry.command.as_deref(), Some("/usr/local/bin/agent"));
        assert!(!entry.disabled);
    }

    #[test]
    fn launch_agent_program_and_disabled_flag() {
        let text = r#"<plist><dict>
    <key>Label</key><string>com.example.legacy</string>
    <key>Program</key><string>/Applications/Thing.app/Contents/MacOS/Thing</string>
    <key>Disabled</key><true/>
</dict></plist>"#;
        let entry = parse_launch_agent_plist(text);
        assert_eq!(
            entry.command.as_deref(),
            Some("/Applications/Thing.app/Contents/MacOS/Thing")
        );
        assert!(entry.disabled);
    }
}
