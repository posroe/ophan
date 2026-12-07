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

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn collect_network_ports(_pid_names: &HashMap<u32, String>) -> Vec<NetworkPortEntry> {
        Vec::new()
    }
}
