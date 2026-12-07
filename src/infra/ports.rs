use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::infra::telemetry::SortDir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortProtocol {
    Tcp,
    Tcp6,
    Udp,
    Udp6,
}

impl PortProtocol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Tcp6 => "TCPv6",
            Self::Udp => "UDP",
            Self::Udp6 => "UDPv6",
        }
    }

    pub fn is_udp(self) -> bool {
        matches!(self, Self::Udp | Self::Udp6)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortFilter {
    All,
    Listening,
    Established,
    Udp,
}

impl PortFilter {
    pub const ALL: [PortFilter; 4] = [
        Self::All,
        Self::Listening,
        Self::Established,
        Self::Udp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Listening => "Listening",
            Self::Established => "Established",
            Self::Udp => "UDP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortSortKey {
    Port,
    Protocol,
    Process,
    State,
}

#[derive(Debug, Clone)]
pub struct NetworkPortEntry {
    pub protocol: PortProtocol,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: &'static str,
    pub pid: u32,
    pub process_name: String,
}

impl NetworkPortEntry {
    pub fn local_endpoint(&self) -> String {
        if self.local_addr.contains(':') {
            format!("[{}]:{}", self.local_addr, self.local_port)
        } else {
            format!("{}:{}", self.local_addr, self.local_port)
        }
    }

    pub fn remote_endpoint(&self) -> String {
        if self.protocol.is_udp() || self.remote_port == 0 {
            "—".into()
        } else if self.remote_addr.contains(':') {
            format!("[{}]:{}", self.remote_addr, self.remote_port)
        } else {
            format!("{}:{}", self.remote_addr, self.remote_port)
        }
    }
}

pub fn tcp_state_label(state: u32) -> &'static str {
    match state {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

/// Converts a Win32 `dwLocalAddr` / `dwRemoteAddr` (network byte order u32) to dotted IPv4 string.
pub fn format_ipv4_from_u32(raw: u32) -> String {
    Ipv4Addr::from(raw.to_ne_bytes()).to_string()
}

/// Extracts TCP/UDP port from Win32 `dwLocalPort` / `dwRemotePort` (lower 16 bits in big-endian).
pub fn format_port_from_net_u32(raw: u32) -> u16 {
    u16::from_be((raw & 0xFFFF) as u16)
}

pub fn format_ipv6_from_bytes(bytes: &[u8; 16]) -> String {
    Ipv6Addr::from(*bytes).to_string()
}

pub fn filtered_and_sorted_port_indices(
    entries: &[NetworkPortEntry],
    query: &str,
    filter: PortFilter,
    sort_key: PortSortKey,
    sort_dir: SortDir,
) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| match filter {
            PortFilter::All => true,
            PortFilter::Listening => entry.state == "LISTEN",
            PortFilter::Established => entry.state == "ESTABLISHED",
            PortFilter::Udp => entry.protocol.is_udp(),
        })
        .filter(|(_, entry)| {
            if q.is_empty() {
                true
            } else {
                entry.local_port.to_string().contains(&q)
                    || entry.remote_port.to_string().contains(&q)
                    || entry.local_addr.to_ascii_lowercase().contains(&q)
                    || entry.remote_addr.to_ascii_lowercase().contains(&q)
                    || entry.process_name.to_ascii_lowercase().contains(&q)
                    || entry.pid.to_string().contains(&q)
                    || entry.state.to_ascii_lowercase().contains(&q)
                    || entry.protocol.label().to_ascii_lowercase().contains(&q)
            }
        })
        .map(|(i, _)| i)
        .collect();

    indices.sort_by(|&a_idx, &b_idx| {
        let a = &entries[a_idx];
        let b = &entries[b_idx];
        let ord = match sort_key {
            PortSortKey::Port => a
                .local_port
                .cmp(&b.local_port)
                .then_with(|| a.pid.cmp(&b.pid)),
            PortSortKey::Protocol => a
                .protocol
                .label()
                .cmp(b.protocol.label())
                .then_with(|| a.local_port.cmp(&b.local_port)),
            PortSortKey::Process => a
                .process_name
                .to_ascii_lowercase()
                .cmp(&b.process_name.to_ascii_lowercase())
                .then_with(|| a.local_port.cmp(&b.local_port)),
            PortSortKey::State => a
                .state
                .cmp(b.state)
                .then_with(|| a.local_port.cmp(&b.local_port)),
        };
        let ord = ord.then_with(|| a.local_port.cmp(&b.local_port));
        match sort_dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        }
    });

    indices
}

pub fn collect_network_ports(pid_names: &HashMap<u32, String>) -> Vec<NetworkPortEntry> {
    platform::collect_network_ports(pid_names)
}

fn resolve_proc_name(pid: u32, pid_names: &HashMap<u32, String>) -> String {
    if let Some(name) = pid_names.get(&pid) {
        return name.clone();
    }
    match pid {
        0 => "System Idle".into(),
        4 => "System".into(),
        _ => format!("PID {pid}"),
    }
}

/// One parsed row from `/proc/net/{tcp,tcp6,udp,udp6}`.
#[cfg(any(test, target_os = "linux"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProcPortRow {
    protocol: PortProtocol,
    local_addr: String,
    local_port: u16,
    remote_addr: String,
    remote_port: u16,
    state: &'static str,
    inode: u64,
}

#[cfg(any(test, target_os = "linux"))]
fn linux_tcp_state_label(state: u32) -> &'static str {
    match state {
        0x01 => "ESTABLISHED",
        0x02 => "SYN_SENT",
        0x03 => "SYN_RCVD",
        0x04 => "FIN_WAIT1",
        0x05 => "FIN_WAIT2",
        0x06 => "TIME_WAIT",
        0x07 => "CLOSED",
        0x08 => "CLOSE_WAIT",
        0x09 => "LAST_ACK",
        0x0A => "LISTEN",
        0x0B => "CLOSING",
        _ => "UNKNOWN",
    }
}

/// `/proc/net/*` stores IPv6 as four little-endian 32-bit words.
#[cfg(any(test, target_os = "linux"))]
fn parse_proc_ipv6(hex: &str) -> Option<[u8; 16]> {
    if hex.len() != 32 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for word in 0..4 {
        let raw = u32::from_str_radix(&hex[word * 8..word * 8 + 8], 16).ok()?;
        bytes[word * 4..word * 4 + 4].copy_from_slice(&raw.to_le_bytes());
    }
    Some(bytes)
}

#[cfg(any(test, target_os = "linux"))]
fn parse_proc_endpoint(endpoint: &str, v6: bool) -> Option<(String, u16)> {
    let (addr_hex, port_hex) = endpoint.split_once(':')?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    let addr = if v6 {
        format_ipv6_from_bytes(&parse_proc_ipv6(addr_hex)?)
    } else {
        format_ipv4_from_u32(u32::from_str_radix(addr_hex, 16).ok()?)
    };
    Some((addr, port))
}

/// Parses one data line from a `/proc/net` socket table.
#[cfg(any(test, target_os = "linux"))]
fn parse_proc_net_line(line: &str, protocol: PortProtocol) -> Option<ProcPortRow> {
    let mut fields = line.split_whitespace();
    let _sl = fields.next()?;
    let local = fields.next()?;
    let remote = fields.next()?;
    let state = u32::from_str_radix(fields.next()?, 16).ok()?;
    let _tx_rx = fields.next()?;
    let _tr_when = fields.next()?;
    let _retransmit = fields.next()?;
    let _uid = fields.next()?;
    let _timeout = fields.next()?;
    let inode = fields.next()?.parse::<u64>().ok()?;

    let v6 = matches!(protocol, PortProtocol::Tcp6 | PortProtocol::Udp6);
    let (local_addr, local_port) = parse_proc_endpoint(local, v6)?;
    let (remote_addr, remote_port) = parse_proc_endpoint(remote, v6)?;
    let state = if protocol.is_udp() {
        "BOUND"
    } else {
        linux_tcp_state_label(state)
    };

    Some(ProcPortRow {
        protocol,
        local_addr,
        local_port,
        remote_addr,
        remote_port,
        state,
        inode,
    })
}

/// One socket reported by `lsof -FpcPnT`.
#[cfg(any(test, target_os = "macos"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct LsofPortRow {
    protocol: PortProtocol,
    local_addr: String,
    local_port: u16,
    remote_addr: String,
    remote_port: u16,
    state: &'static str,
    pid: u32,
    command: String,
}

#[cfg(any(test, target_os = "macos"))]
fn lsof_state_label(state: &str) -> &'static str {
    match state {
        "ESTABLISHED" => "ESTABLISHED",
        "LISTEN" => "LISTEN",
        "SYN_SENT" => "SYN_SENT",
        "SYN_RCVD" => "SYN_RCVD",
        "FIN_WAIT1" => "FIN_WAIT1",
        "FIN_WAIT2" => "FIN_WAIT2",
        "CLOSE_WAIT" => "CLOSE_WAIT",
        "CLOSING" => "CLOSING",
        "LAST_ACK" => "LAST_ACK",
        "TIME_WAIT" => "TIME_WAIT",
        "CLOSED" => "CLOSED",
        _ => "UNKNOWN",
    }
}

#[cfg(any(test, target_os = "macos"))]
fn parse_lsof_endpoint(endpoint: &str) -> (String, u16) {
    let endpoint = endpoint.trim();
    if endpoint == "*" || endpoint == "*:*" {
        return ("*".into(), 0);
    }
    match endpoint.rsplit_once(':') {
        Some((addr, port)) => (
            addr.trim_start_matches('[').trim_end_matches(']').to_string(),
            port.parse().unwrap_or(0),
        ),
        None => (endpoint.to_string(), 0),
    }
}

/// Parses `lsof -nP -iTCP -iUDP -FpcPnT` output into socket rows.
#[cfg(any(test, target_os = "macos"))]
fn parse_lsof_output(text: &str) -> Vec<LsofPortRow> {
    let mut out = Vec::new();
    let mut pid = 0u32;
    let mut command = String::new();
    let mut protocol: Option<PortProtocol> = None;

    for line in text.lines() {
        let mut chars = line.chars();
        let Some(tag) = chars.next() else { continue };
        let value = chars.as_str();
        match tag {
            'p' => pid = value.parse().unwrap_or(0),
            'c' => command = value.to_string(),
            'f' => protocol = None,
            'P' => {
                let proto = if value.eq_ignore_ascii_case("udp") {
                    PortProtocol::Udp
                } else {
                    PortProtocol::Tcp
                };
                protocol = Some(proto);
            }
            'n' => {
                let Some(proto) = protocol else { continue };
                let (local, remote) = value.split_once("->").unwrap_or((value, "*"));
                let (local_addr, local_port) = parse_lsof_endpoint(local);
                let (remote_addr, remote_port) = parse_lsof_endpoint(remote);
                let v6 = local_addr.contains(':');
                let protocol = match (proto.is_udp(), v6) {
                    (true, true) => PortProtocol::Udp6,
                    (true, false) => PortProtocol::Udp,
                    (false, true) => PortProtocol::Tcp6,
                    (false, false) => PortProtocol::Tcp,
                };
                let state = if protocol.is_udp() {
                    "BOUND"
                } else {
                    "UNKNOWN"
                };
                out.push(LsofPortRow {
                    protocol,
                    local_addr,
                    local_port,
                    remote_addr,
                    remote_port,
                    state,
                    pid,
                    command: command.clone(),
                });
            }
            'T' => {
                if let Some(label) = value.strip_prefix("ST=") {
                    if let Some(row) = out.last_mut() {
                        row.state = lsof_state_label(label);
                    }
                }
            }
            _ => {}
        }
    }

    out
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    pub fn collect_network_ports(pid_names: &HashMap<u32, String>) -> Vec<NetworkPortEntry> {
        let mut out = Vec::new();
        collect_tcp_v4(pid_names, &mut out);
        collect_tcp_v6(pid_names, &mut out);
        collect_udp_v4(pid_names, &mut out);
        collect_udp_v6(pid_names, &mut out);
        out
    }

    fn collect_tcp_v4(pid_names: &HashMap<u32, String>, out: &mut Vec<NetworkPortEntry>) {
        let mut size: u32 = 0;
        let rc = unsafe {
            GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER || size < 4 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut _,
                &mut size,
                0,
                AF_INET as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc != NO_ERROR || buf.len() < 4 {
            return;
        }
        let count = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const u32) } as usize;
        let row_size = size_of::<MIB_TCPROW_OWNER_PID>();
        let max_rows = (buf.len() - 4) / row_size;
        for i in 0..count.min(max_rows) {
            let ptr = unsafe { buf.as_ptr().add(4 + i * row_size) as *const MIB_TCPROW_OWNER_PID };
            let row = unsafe { std::ptr::read_unaligned(ptr) };
            out.push(NetworkPortEntry {
                protocol: PortProtocol::Tcp,
                local_addr: format_ipv4_from_u32(row.dwLocalAddr),
                local_port: format_port_from_net_u32(row.dwLocalPort),
                remote_addr: format_ipv4_from_u32(row.dwRemoteAddr),
                remote_port: format_port_from_net_u32(row.dwRemotePort),
                state: tcp_state_label(row.dwState),
                pid: row.dwOwningPid,
                process_name: resolve_proc_name(row.dwOwningPid, pid_names),
            });
        }
    }

    fn collect_tcp_v6(pid_names: &HashMap<u32, String>, out: &mut Vec<NetworkPortEntry>) {
        let mut size: u32 = 0;
        let rc = unsafe {
            GetExtendedTcpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET6 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER || size < 4 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut _,
                &mut size,
                0,
                AF_INET6 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc != NO_ERROR || buf.len() < 4 {
            return;
        }
        let count = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const u32) } as usize;
        let row_size = size_of::<MIB_TCP6ROW_OWNER_PID>();
        let max_rows = (buf.len() - 4) / row_size;
        for i in 0..count.min(max_rows) {
            let ptr = unsafe { buf.as_ptr().add(4 + i * row_size) as *const MIB_TCP6ROW_OWNER_PID };
            let row = unsafe { std::ptr::read_unaligned(ptr) };
            out.push(NetworkPortEntry {
                protocol: PortProtocol::Tcp6,
                local_addr: format_ipv6_from_bytes(&row.ucLocalAddr),
                local_port: format_port_from_net_u32(row.dwLocalPort),
                remote_addr: format_ipv6_from_bytes(&row.ucRemoteAddr),
                remote_port: format_port_from_net_u32(row.dwRemotePort),
                state: tcp_state_label(row.dwState),
                pid: row.dwOwningPid,
                process_name: resolve_proc_name(row.dwOwningPid, pid_names),
            });
        }
    }

    fn collect_udp_v4(pid_names: &HashMap<u32, String>, out: &mut Vec<NetworkPortEntry>) {
        let mut size: u32 = 0;
        let rc = unsafe {
            GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET as u32,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER || size < 4 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedUdpTable(
                buf.as_mut_ptr() as *mut _,
                &mut size,
                0,
                AF_INET as u32,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc != NO_ERROR || buf.len() < 4 {
            return;
        }
        let count = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const u32) } as usize;
        let row_size = size_of::<MIB_UDPROW_OWNER_PID>();
        let max_rows = (buf.len() - 4) / row_size;
        for i in 0..count.min(max_rows) {
            let ptr = unsafe { buf.as_ptr().add(4 + i * row_size) as *const MIB_UDPROW_OWNER_PID };
            let row = unsafe { std::ptr::read_unaligned(ptr) };
            out.push(NetworkPortEntry {
                protocol: PortProtocol::Udp,
                local_addr: format_ipv4_from_u32(row.dwLocalAddr),
                local_port: format_port_from_net_u32(row.dwLocalPort),
                remote_addr: "*".into(),
                remote_port: 0,
                state: "BOUND",
                pid: row.dwOwningPid,
                process_name: resolve_proc_name(row.dwOwningPid, pid_names),
            });
        }
    }

    fn collect_udp_v6(pid_names: &HashMap<u32, String>, out: &mut Vec<NetworkPortEntry>) {
        let mut size: u32 = 0;
        let rc = unsafe {
            GetExtendedUdpTable(
                std::ptr::null_mut(),
                &mut size,
                0,
                AF_INET6 as u32,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc != ERROR_INSUFFICIENT_BUFFER || size < 4 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe {
            GetExtendedUdpTable(
                buf.as_mut_ptr() as *mut _,
                &mut size,
                0,
                AF_INET6 as u32,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if rc != NO_ERROR || buf.len() < 4 {
            return;
        }
        let count = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const u32) } as usize;
        let row_size = size_of::<MIB_UDP6ROW_OWNER_PID>();
        let max_rows = (buf.len() - 4) / row_size;
        for i in 0..count.min(max_rows) {
            let ptr = unsafe { buf.as_ptr().add(4 + i * row_size) as *const MIB_UDP6ROW_OWNER_PID };
            let row = unsafe { std::ptr::read_unaligned(ptr) };
            out.push(NetworkPortEntry {
                protocol: PortProtocol::Udp6,
                local_addr: format_ipv6_from_bytes(&row.ucLocalAddr),
                local_port: format_port_from_net_u32(row.dwLocalPort),
                remote_addr: "*".into(),
                remote_port: 0,
                state: "BOUND",
                pid: row.dwOwningPid,
                process_name: resolve_proc_name(row.dwOwningPid, pid_names),
            });
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    fn socket_inode_pids() -> HashMap<u64, u32> {
        let mut map = HashMap::new();
        let Ok(proc_dir) = std::fs::read_dir("/proc") else {
            return map;
        };
        for entry in proc_dir.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            for fd in fds.flatten() {
                let Ok(target) = std::fs::read_link(fd.path()) else {
                    continue;
                };
                let Some(target) = target.to_str() else {
                    continue;
                };
                let Some(inode) = target
                    .strip_prefix("socket:[")
                    .and_then(|rest| rest.strip_suffix(']'))
                    .and_then(|inode| inode.parse::<u64>().ok())
                else {
                    continue;
                };
                map.insert(inode, pid);
            }
        }
        map
    }

    pub fn collect_network_ports(pid_names: &HashMap<u32, String>) -> Vec<NetworkPortEntry> {
        let inode_pids = socket_inode_pids();
        let mut out = Vec::new();
        let tables = [
            ("/proc/net/tcp", PortProtocol::Tcp),
            ("/proc/net/tcp6", PortProtocol::Tcp6),
            ("/proc/net/udp", PortProtocol::Udp),
            ("/proc/net/udp6", PortProtocol::Udp6),
        ];
        for (path, protocol) in tables {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            for line in text.lines().skip(1) {
                let Some(row) = parse_proc_net_line(line, protocol) else {
                    continue;
                };
                let pid = inode_pids.get(&row.inode).copied().unwrap_or(0);
                out.push(NetworkPortEntry {
                    protocol: row.protocol,
                    local_addr: row.local_addr,
                    local_port: row.local_port,
                    remote_addr: row.remote_addr,
                    remote_port: row.remote_port,
                    state: row.state,
                    pid,
                    process_name: resolve_proc_name(pid, pid_names),
                });
            }
        }
        out
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    pub fn collect_network_ports(pid_names: &HashMap<u32, String>) -> Vec<NetworkPortEntry> {
        let Ok(output) = std::process::Command::new("lsof")
            .args(["-nP", "-iTCP", "-iUDP", "-FpcPnT"])
            .output()
        else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&output.stdout);
        parse_lsof_output(&text)
            .into_iter()
            .map(|row| {
                let process_name = pid_names.get(&row.pid).cloned().unwrap_or_else(|| {
                    if row.command.is_empty() {
                        resolve_proc_name(row.pid, pid_names)
                    } else {
                        row.command
                    }
                });
                NetworkPortEntry {
                    protocol: row.protocol,
                    local_addr: row.local_addr,
                    local_port: row.local_port,
                    remote_addr: row.remote_addr,
                    remote_port: row.remote_port,
                    state: row.state,
                    pid: row.pid,
                    process_name,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_tcp_line() {
        let line = "   0: 0100007F:01BB 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 123456 1 0000000000000000 100 0 0 10 0";
        let row = parse_proc_net_line(line, PortProtocol::Tcp).unwrap();
        assert_eq!(row.local_addr, "127.0.0.1");
        assert_eq!(row.local_port, 443);
        assert_eq!(row.remote_addr, "0.0.0.0");
        assert_eq!(row.remote_port, 0);
        assert_eq!(row.state, "LISTEN");
        assert_eq!(row.inode, 123456);
    }

    #[test]
    fn parses_proc_net_tcp6_loopback() {
        let line = "   0: 00000000000000000000000001000000:0016 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 42 1 0000000000000000 100 0 0 10 0";
        let row = parse_proc_net_line(line, PortProtocol::Tcp6).unwrap();
        assert_eq!(row.local_addr, "::1");
        assert_eq!(row.local_port, 22);
        assert_eq!(row.state, "LISTEN");
    }

    #[test]
    fn parses_proc_net_udp_line_as_bound() {
        let line = "  10: 00000000:0035 00000000:0000 07 00000000:00000000 00:00000000 00000000     0        0 777 1 0000000000000000 0";
        let row = parse_proc_net_line(line, PortProtocol::Udp).unwrap();
        assert_eq!(row.local_port, 53);
        assert_eq!(row.state, "BOUND");
    }

    #[test]
    fn parses_lsof_mixed_output() {
        let text = "\
p311
csshd
f3
PTCP
n127.0.0.1:22
TST=LISTEN
p900
cbrowser
f7
PTCP
n192.168.1.5:50123->1.1.1.1:443
TST=ESTABLISHED
f9
PUDP
n*:5353
";
        let rows = parse_lsof_output(text);
        assert_eq!(rows.len(), 3);

        assert_eq!(rows[0].pid, 311);
        assert_eq!(rows[0].command, "sshd");
        assert_eq!(rows[0].protocol, PortProtocol::Tcp);
        assert_eq!(rows[0].local_addr, "127.0.0.1");
        assert_eq!(rows[0].local_port, 22);
        assert_eq!(rows[0].state, "LISTEN");

        assert_eq!(rows[1].pid, 900);
        assert_eq!(rows[1].remote_addr, "1.1.1.1");
        assert_eq!(rows[1].remote_port, 443);
        assert_eq!(rows[1].state, "ESTABLISHED");

        assert_eq!(rows[2].protocol, PortProtocol::Udp);
        assert_eq!(rows[2].local_addr, "*");
        assert_eq!(rows[2].local_port, 5353);
        assert_eq!(rows[2].state, "BOUND");
    }

    #[test]
    fn parses_lsof_ipv6_endpoint() {
        let text = "\
p12
cnode
f4
PTCP
n[::1]:3000->[::1]:5000
TST=ESTABLISHED
";
        let rows = parse_lsof_output(text);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].protocol, PortProtocol::Tcp6);
        assert_eq!(rows[0].local_addr, "::1");
        assert_eq!(rows[0].local_port, 3000);
        assert_eq!(rows[0].remote_addr, "::1");
        assert_eq!(rows[0].remote_port, 5000);
    }
}
