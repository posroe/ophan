use std::collections::{HashMap, HashSet};

use ophan::features::telemetry::{
    FlightRecorder, ProcessEntry, ProcessFilterMode, ProcessSortKey, ProcessViewMode,
    SystemSnapshot, TelemetryHistory, build_display_rows,
};
use ophan::shared::sort::SortDir;

fn sample_proc(
    pid: u32,
    parent_pid: Option<u32>,
    name: &str,
    cpu_pct: f32,
    mem_mb: u64,
) -> ProcessEntry {
    ProcessEntry {
        pid,
        parent_pid,
        name: name.into(),
        status: "Run".into(),
        cpu_pct,
        memory_bytes: mem_mb * 1024 * 1024,
        ..Default::default()
    }
}

#[test]
fn builds_tree_and_preserves_ancestors_when_searching() {
    let procs = vec![
        sample_proc(10, None, "explorer.exe", 2.0, 200),
        sample_proc(20, Some(10), "pwsh.exe", 1.0, 90),
        sample_proc(30, Some(20), "cargo.exe", 35.0, 600),
        sample_proc(40, None, "notepad.exe", 0.1, 20),
    ];

    let rows = build_display_rows(
        &procs,
        "cargo",
        ProcessFilterMode::All,
        ProcessSortKey::Cpu,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &HashSet::new(),
        None,
    );
    let names: Vec<(&str, usize)> = rows
        .iter()
        .map(|r| (r.entry.name.as_str(), r.depth))
        .collect();
    assert_eq!(
        names,
        vec![("explorer.exe", 0), ("pwsh.exe", 1), ("cargo.exe", 2)]
    );
}

#[test]
fn collapses_tree_branches() {
    let procs = vec![
        sample_proc(10, None, "explorer.exe", 2.0, 200),
        sample_proc(20, Some(10), "pwsh.exe", 1.0, 90),
        sample_proc(30, Some(20), "cargo.exe", 35.0, 600),
    ];

    let rows = build_display_rows(
        &procs,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Pid,
        SortDir::Asc,
        ProcessViewMode::Tree,
        &HashSet::new(),
        None,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entry.pid, 10);
    assert!(rows[0].has_children);
    assert_eq!(rows[0].child_count, 2);
    assert!(!rows[0].is_expanded);

    let mut expanded = HashSet::new();
    expanded.insert(10);
    let rows_expanded = build_display_rows(
        &procs,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Pid,
        SortDir::Asc,
        ProcessViewMode::Tree,
        &expanded,
        None,
    );
    assert_eq!(rows_expanded.len(), 2);
    assert!(rows_expanded[0].is_expanded);
    assert_eq!(rows_expanded[1].entry.pid, 20);
}

#[test]
fn merges_apps_and_background_in_unified_tree() {
    let explorer = sample_proc(10, None, "explorer.exe", 1.0, 150);
    let mut chrome_main = sample_proc(100, Some(10), "chrome.exe", 2.5, 300);
    chrome_main.has_window = true;
    let chrome_helper = sample_proc(101, Some(100), "chrome.exe", 5.0, 450);
    let bg_service = sample_proc(200, None, "svchost.exe", 1.0, 120);

    let procs = vec![explorer, chrome_main, chrome_helper, bg_service];

    let collapsed = build_display_rows(
        &procs,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Memory,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &HashSet::new(),
        None,
    );
    assert_eq!(collapsed.len(), 3);
    assert_eq!(collapsed[0].entry.name, "chrome.exe");
    assert_eq!(collapsed[0].entry.pid, 100);
    assert!(collapsed[0].has_children);
    assert_eq!(collapsed[0].child_count, 1);
    assert!(!collapsed[0].is_expanded);
    assert_eq!(collapsed[0].entry.memory_bytes, 750 * 1024 * 1024);
    assert!((collapsed[0].entry.cpu_pct - 7.5).abs() < 0.01);
    assert_eq!(collapsed[1].entry.pid, 10);
    assert_eq!(collapsed[2].entry.pid, 200);

    let mut expanded_pids = HashSet::new();
    expanded_pids.insert(100);
    let expanded = build_display_rows(
        &procs,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Memory,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &expanded_pids,
        None,
    );
    assert_eq!(expanded.len(), 4);
    assert!(expanded[0].is_expanded);
    assert_eq!(expanded[1].entry.pid, 101);
    assert_eq!(expanded[1].depth, 1);
}

#[test]
fn preserves_pinned_order_when_metrics_change() {
    let p1 = sample_proc(10, None, "alpha.exe", 50.0, 200);
    let p2 = sample_proc(20, None, "beta.exe", 10.0, 100);
    let initial = build_display_rows(
        &[p1, p2],
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Cpu,
        SortDir::Desc,
        ProcessViewMode::Flat,
        &HashSet::new(),
        None,
    );
    assert_eq!(
        initial.iter().map(|r| r.entry.pid).collect::<Vec<_>>(),
        vec![10, 20]
    );

    let mut pinned = HashMap::new();
    for (idx, row) in initial.iter().enumerate() {
        pinned.insert(row.entry.pid, idx);
    }

    let p1_updated = sample_proc(10, None, "alpha.exe", 1.0, 200);
    let p2_updated = sample_proc(20, None, "beta.exe", 90.0, 100);
    let frozen = build_display_rows(
        &[p1_updated, p2_updated],
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Cpu,
        SortDir::Desc,
        ProcessViewMode::Flat,
        &HashSet::new(),
        Some(&pinned),
    );
    assert_eq!(
        frozen.iter().map(|r| r.entry.pid).collect::<Vec<_>>(),
        vec![10, 20]
    );
    assert!((frozen[0].entry.cpu_pct - 1.0).abs() < 0.01);
    assert!((frozen[1].entry.cpu_pct - 90.0).abs() < 0.01);

    let mut app_a1 = sample_proc(100, None, "alpha.exe", 5.0, 100);
    app_a1.has_window = true;
    let app_a2 = sample_proc(101, Some(100), "alpha.exe", 40.0, 300);
    let mut app_b1 = sample_proc(200, None, "beta.exe", 1.0, 80);
    app_b1.has_window = true;

    let tree_init = build_display_rows(
        &[app_a1.clone(), app_a2, app_b1],
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Cpu,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &HashSet::new(),
        None,
    );
    let init_pids: Vec<u32> = tree_init.iter().map(|r| r.entry.pid).collect();
    assert_eq!(init_pids, vec![100, 200]);

    let mut tree_pinned = HashMap::new();
    for (idx, row) in tree_init.iter().enumerate() {
        tree_pinned.insert(row.entry.pid, idx);
    }

    let app_a2_huge = sample_proc(101, Some(100), "alpha.exe", 1.0, 900);
    let mut app_b1_spike = sample_proc(200, None, "beta.exe", 95.0, 80);
    app_b1_spike.has_window = true;
    let tree_frozen = build_display_rows(
        &[app_a1, app_a2_huge, app_b1_spike],
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Cpu,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &HashSet::new(),
        Some(&tree_pinned),
    );
    let frozen_pids: Vec<u32> = tree_frozen.iter().map(|r| r.entry.pid).collect();
    assert_eq!(frozen_pids, vec![100, 200]);
}

#[test]
fn history_ring_buffer_caps_at_capacity() {
    let mut history = TelemetryHistory::with_capacity(3);
    for i in 0..5 {
        let mut snap = SystemSnapshot::default();
        snap.global_cpu_pct = i as f32;
        snap.timestamp = format!("00:00:0{i}");
        history.push(&snap);
    }
    assert_eq!(history.cpu_pct.len(), 3);
    assert_eq!(
        history.cpu_pct.iter().copied().collect::<Vec<_>>(),
        vec![2.0, 3.0, 4.0]
    );
}

#[test]
fn flight_recorder_exports_valid_json() {
    let mut rec = FlightRecorder::default();
    rec.start();
    let mut snap = SystemSnapshot::default();
    snap.timestamp = "12:00:00".into();
    snap.global_cpu_pct = 12.5;
    rec.record(&snap);
    rec.stop();

    let path = std::env::temp_dir().join("ophan_test_trace.json");
    let count = rec.export_json(&path).expect("export should succeed");
    assert_eq!(count, 1);
    let content = std::fs::read_to_string(&path).unwrap();
    assert!(content.contains("ophan-flight-trace-v1"));
    let doc = FlightRecorder::load_json(&path).expect("load should succeed");
    assert_eq!(doc.samples.len(), 1);
    assert!((doc.samples[0].cpu_pct - 12.5).abs() < 0.01);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn breaks_pid_reuse_cycles_and_shows_all_processes_when_expanded() {
    let mut wininit = sample_proc(600, Some(540), "wininit.exe", 0.1, 10);
    wininit.run_time_secs = 18_000;
    let mut services = sample_proc(700, Some(600), "services.exe", 0.2, 20);
    services.run_time_secs = 17_990;
    let mut recycled_svchost = sample_proc(540, Some(700), "svchost.exe", 0.5, 45);
    recycled_svchost.run_time_secs = 300;
    let mut wmi = sample_proc(900, Some(540), "WmiPrvSE.exe", 0.1, 15);
    wmi.run_time_secs = 120;

    let procs = vec![wininit, services, recycled_svchost, wmi];
    let all_expanded: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
    let rows = build_display_rows(
        &procs,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Memory,
        SortDir::Desc,
        ProcessViewMode::Tree,
        &all_expanded,
        None,
    );
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].entry.pid, 600);
    assert_eq!(rows[0].depth, 0);
    assert_eq!(rows[1].entry.pid, 700);
    assert_eq!(rows[1].depth, 1);
    assert_eq!(rows[2].entry.pid, 540);
    assert_eq!(rows[2].depth, 2);
    assert_eq!(rows[3].entry.pid, 900);
    assert_eq!(rows[3].depth, 3);

    let zero_cycle = vec![
        sample_proc(10, Some(30), "a.exe", 1.0, 10),
        sample_proc(20, Some(10), "b.exe", 1.0, 10),
        sample_proc(30, Some(20), "c.exe", 1.0, 10),
    ];
    let zero_expanded: HashSet<u32> = zero_cycle.iter().map(|p| p.pid).collect();
    let zero_rows = build_display_rows(
        &zero_cycle,
        "",
        ProcessFilterMode::All,
        ProcessSortKey::Pid,
        SortDir::Asc,
        ProcessViewMode::Tree,
        &zero_expanded,
        None,
    );
    assert_eq!(zero_rows.len(), 3);
    assert_eq!(zero_rows[0].entry.pid, 10);
    assert_eq!(zero_rows[0].depth, 0);
}
