use std::collections::HashMap;

use ophan::infra::ports::{
    NetworkPortEntry, PortFilter, PortProtocol, PortSortKey, collect_network_ports,
    filtered_and_sorted_port_indices, format_ipv4_from_u32, format_port_from_net_u32,
    tcp_state_label,
};
use ophan::infra::telemetry::SortDir;

#[test]
fn decodes_tcp_states_ipv4_and_network_ports() {
    assert_eq!(tcp_state_label(2), "LISTEN");
    assert_eq!(tcp_state_label(5), "ESTABLISHED");
    assert_eq!(tcp_state_label(11), "TIME_WAIT");

    // 127.0.0.1 in network byte order
    let loopback_raw = u32::from_ne_bytes([127, 0, 0, 1]);
    assert_eq!(format_ipv4_from_u32(loopback_raw), "127.0.0.1");

    // Port 8080 (0x1F90) in network byte order -> 0x901F on little-endian
    let port_net = u16::to_be(8080) as u32;
    assert_eq!(format_port_from_net_u32(port_net), 8080);
}

#[test]
fn filters_and_sorts_network_ports() {
    let entries = vec![
        NetworkPortEntry {
            protocol: PortProtocol::Tcp,
            local_addr: "0.0.0.0".into(),
            local_port: 8080,
            remote_addr: "0.0.0.0".into(),
            remote_port: 0,
            state: "LISTEN",
            pid: 100,
            process_name: "node.exe".into(),
        },
        NetworkPortEntry {
            protocol: PortProtocol::Tcp,
            local_addr: "192.168.1.5".into(),
            local_port: 51234,
            remote_addr: "1.1.1.1".into(),
            remote_port: 443,
            state: "ESTABLISHED",
            pid: 200,
            process_name: "chrome.exe".into(),
        },
        NetworkPortEntry {
            protocol: PortProtocol::Udp,
            local_addr: "0.0.0.0".into(),
            local_port: 5353,
            remote_addr: "*".into(),
            remote_port: 0,
            state: "BOUND",
            pid: 300,
            process_name: "svchost.exe".into(),
        },
    ];

    let listen = filtered_and_sorted_port_indices(
        &entries,
        "",
        PortFilter::Listening,
        PortSortKey::Port,
        SortDir::Asc,
    );
    assert_eq!(listen, vec![0]);

    let by_query = filtered_and_sorted_port_indices(
        &entries,
        "chrome",
        PortFilter::All,
        PortSortKey::Port,
        SortDir::Asc,
    );
    assert_eq!(by_query, vec![1]);

    let udp_only = filtered_and_sorted_port_indices(
        &entries,
        "",
        PortFilter::Udp,
        PortSortKey::Port,
        SortDir::Asc,
    );
    assert_eq!(udp_only, vec![2]);
}

#[test]
fn enumerates_live_windows_ports_without_panicking() {
    let map = HashMap::new();
    let ports = collect_network_ports(&map);
    for p in &ports {
        assert!(!p.state.is_empty());
        assert!(!p.process_name.is_empty());
    }
}
