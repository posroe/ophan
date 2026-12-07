use ophan::infra::app_icon::AppIconCache;
use ophan::infra::startup::{
    StartupAppEntry, StartupFilter, StartupSortKey, StartupSource, collect_startup_apps,
    encode_startup_approved_bytes, extract_executable_path, filtered_and_sorted_startup_indices,
    parse_startup_approved_enabled,
};
use ophan::infra::telemetry::SortDir;

#[test]
fn filters_and_sorts_startup_entries() {
    let entries = vec![
        StartupAppEntry {
            id: "1".into(),
            name: "Zed".into(),
            reg_name: "Zed".into(),
            command: r#"C:\Apps\zed.exe"#.into(),
            exe_path: r#"C:\Apps\zed.exe"#.into(),
            source: StartupSource::UserRegistry,
            enabled: true,
            icon: None,
        },
        StartupAppEntry {
            id: "2".into(),
            name: "AlphaHelper".into(),
            reg_name: "AlphaHelper".into(),
            command: r#"C:\Program Files\Alpha\helper.exe --tray"#.into(),
            exe_path: r#"C:\Program Files\Alpha\helper.exe"#.into(),
            source: StartupSource::MachineRegistry,
            enabled: false,
            icon: None,
        },
        StartupAppEntry {
            id: "3".into(),
            name: "BetaTray".into(),
            reg_name: "BetaTray".into(),
            command: r#"C:\Users\me\beta.lnk"#.into(),
            exe_path: r#"C:\Users\me\beta.lnk"#.into(),
            source: StartupSource::UserFolder,
            enabled: true,
            icon: None,
        },
    ];

    let all_asc = filtered_and_sorted_startup_indices(
        &entries,
        "",
        StartupFilter::All,
        StartupSortKey::Name,
        SortDir::Asc,
    );
    assert_eq!(all_asc, vec![1, 2, 0]);

    let enabled_only = filtered_and_sorted_startup_indices(
        &entries,
        "",
        StartupFilter::Enabled,
        StartupSortKey::Name,
        SortDir::Desc,
    );
    assert_eq!(enabled_only, vec![0, 2]);

    let queried = filtered_and_sorted_startup_indices(
        &entries,
        "tray",
        StartupFilter::All,
        StartupSortKey::Status,
        SortDir::Asc,
    );
    assert_eq!(queried, vec![2, 1]);
}

#[test]
fn extracts_quoted_and_unquoted_executable_paths() {
    assert_eq!(
        extract_executable_path(r#""C:\Program Files\Example App\app.exe" --minimized /tray"#),
        r#"C:\Program Files\Example App\app.exe"#
    );
    assert_eq!(
        extract_executable_path(r#"C:\Tools\helper.exe --background"#),
        r#"C:\Tools\helper.exe"#
    );
    assert_eq!(
        extract_executable_path(r#"  "C:\Tools\my script.cmd" arg1  "#),
        r#"C:\Tools\my script.cmd"#
    );

    if let Ok(windir) = std::env::var("WINDIR") {
        let expanded = extract_executable_path(r#"%WINDIR%\System32\notepad.exe"#);
        assert!(expanded.starts_with(&windir));
        assert!(expanded.ends_with("notepad.exe"));
    }
}

#[test]
fn parses_and_encodes_startup_approved_flags() {
    assert!(parse_startup_approved_enabled(&[]));
    assert!(parse_startup_approved_enabled(&[0x02, 0, 0, 0]));
    assert!(parse_startup_approved_enabled(&[0x06, 0, 0, 0]));
    assert!(!parse_startup_approved_enabled(&[0x03, 0, 0, 0]));
    assert!(!parse_startup_approved_enabled(&[0x07, 0, 0, 0]));

    let enabled_bytes = encode_startup_approved_bytes(true);
    let disabled_bytes = encode_startup_approved_bytes(false);
    assert_eq!(enabled_bytes.len(), 12);
    assert_eq!(disabled_bytes.len(), 12);
    assert!(parse_startup_approved_enabled(&enabled_bytes));
    assert!(!parse_startup_approved_enabled(&disabled_bytes));
}

#[test]
fn enumerates_windows_startup_apps_without_panicking() {
    let mut cache = AppIconCache::default();
    let entries = collect_startup_apps(&mut cache);
    for entry in &entries {
        assert!(!entry.name.is_empty());
        assert!(!entry.id.is_empty());
    }
}
