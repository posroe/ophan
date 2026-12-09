use ophan::features::services::{
    ServiceEntry, ServiceFilter, ServiceSortKey, ServiceState, collect_services,
    filtered_and_sorted_service_indices, map_win32_service_state, map_win32_start_type,
    parse_launchctl_list, parse_systemctl_units,
};
use ophan::shared::sort::SortDir;

#[test]
fn maps_win32_service_states_and_start_types() {
    assert_eq!(map_win32_service_state(4), ServiceState::Running);
    assert_eq!(map_win32_service_state(1), ServiceState::Stopped);
    assert_eq!(map_win32_service_state(7), ServiceState::Paused);
    assert_eq!(map_win32_service_state(2), ServiceState::Pending);

    assert_eq!(map_win32_start_type(2), "Automatic");
    assert_eq!(map_win32_start_type(3), "Manual");
    assert_eq!(map_win32_start_type(4), "Disabled");
}

#[test]
fn filters_and_sorts_services() {
    let entries = vec![
        ServiceEntry {
            name: "wuauserv".into(),
            display_name: "Windows Update".into(),
            state: ServiceState::Stopped,
            pid: None,
            start_type: "Manual",
        },
        ServiceEntry {
            name: "Dhcp".into(),
            display_name: "DHCP Client".into(),
            state: ServiceState::Running,
            pid: Some(1200),
            start_type: "Automatic",
        },
        ServiceEntry {
            name: "Audiosrv".into(),
            display_name: "Windows Audio".into(),
            state: ServiceState::Running,
            pid: Some(1400),
            start_type: "Automatic",
        },
    ];

    let running = filtered_and_sorted_service_indices(
        &entries,
        "",
        ServiceFilter::Running,
        ServiceSortKey::DisplayName,
        SortDir::Asc,
    );
    assert_eq!(running, vec![1, 2]);

    let queried = filtered_and_sorted_service_indices(
        &entries,
        "wuauserv",
        ServiceFilter::All,
        ServiceSortKey::Name,
        SortDir::Asc,
    );
    assert_eq!(queried, vec![0]);
}

#[test]
fn enumerates_live_services_without_panicking() {
    let services = collect_services();
    for s in &services {
        assert!(!s.name.is_empty());
        assert!(!s.display_name.is_empty());
    }
}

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
