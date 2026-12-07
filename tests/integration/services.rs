use ophan::infra::services::{
    ServiceFilter, ServiceSortKey, ServiceState, WindowsServiceEntry, collect_windows_services,
    filtered_and_sorted_service_indices, map_win32_service_state, map_win32_start_type,
};
use ophan::infra::telemetry::SortDir;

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
fn filters_and_sorts_windows_services() {
    let entries = vec![
        WindowsServiceEntry {
            name: "wuauserv".into(),
            display_name: "Windows Update".into(),
            state: ServiceState::Stopped,
            pid: None,
            start_type: "Manual",
        },
        WindowsServiceEntry {
            name: "Dhcp".into(),
            display_name: "DHCP Client".into(),
            state: ServiceState::Running,
            pid: Some(1200),
            start_type: "Automatic",
        },
        WindowsServiceEntry {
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
fn enumerates_live_windows_services_without_panicking() {
    let services = collect_windows_services();
    for s in &services {
        assert!(!s.name.is_empty());
        assert!(!s.display_name.is_empty());
    }
}
