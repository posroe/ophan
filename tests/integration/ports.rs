use std::collections::HashMap;

use ophan::features::ports::{
    NetworkPortEntry, PortFilter, PortProtocol, PortSortKey, collect_network_ports,
    filtered_and_sorted_port_indices, format_ipv4_from_u32, format_port_from_net_u32,
    format_tcp_state, parse_lsof_output, parse_proc_net_line,
};
use ophan::shared::sort::SortDir;

#[test]
fn decodes_tcp_states_ipv4_and_network_ports() {
    assert_eq!(format_tcp_state(2), "LISTEN");
    assert_eq!(format_tcp_state(5), "ESTABLISHED");
    assert_eq!(format_tcp_state(11), "TIME_WAIT");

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
fn enumerates_live_ports_without_panicking() {
    let map = HashMap::new();
    let ports = collect_network_ports(&map);
    for p in &ports {
        assert!(!p.state.is_empty());
        assert!(!p.process_name.is_empty());
    }
}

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
