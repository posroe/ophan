use ophan::features::startup::{
    StartupAppEntry, StartupFilter, StartupSortKey, StartupSource, collect_startup_apps,
    encode_startup_approved_bytes, extract_executable_path, filtered_and_sorted_startup_indices,
    parse_desktop_entry, parse_launch_agent_plist, parse_startup_approved_enabled,
};
use ophan::shared::app_icon::AppIconCache;
use ophan::shared::sort::SortDir;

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
    let gnome =
        parse_desktop_entry("[Desktop Entry]\nName=X\nExec=x\nX-GNOME-Autostart-enabled=false\n")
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
