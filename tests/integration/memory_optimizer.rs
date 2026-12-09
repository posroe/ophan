use ophan::features::memory::{AutoOptimizeConfig, MemoryOptimizer, OptimizeOptions};

#[test]
fn process_exclusion_matches_case_and_extension() {
    let ex = OptimizeOptions::default_exclusions();
    assert!(MemoryOptimizer::is_process_excluded("Ophan.EXE", &ex));
    assert!(MemoryOptimizer::is_process_excluded("dwm", &ex));
    assert!(!MemoryOptimizer::is_process_excluded("chrome.exe", &ex));
}

#[test]
fn auto_optimize_respects_threshold_cpu_idle_and_cooldown() {
    let mut cfg = AutoOptimizeConfig {
        enabled: true,
        free_ram_threshold_pct: 25.0,
        only_when_cpu_idle: true,
        cpu_idle_threshold_pct: 15.0,
        cooldown_secs: 120,
    };

    assert!(MemoryOptimizer::should_auto_optimize(
        &cfg, 18.0, 10.0, None
    ));
    assert!(!MemoryOptimizer::should_auto_optimize(
        &cfg, 30.0, 10.0, None
    ));
    assert!(!MemoryOptimizer::should_auto_optimize(
        &cfg, 18.0, 42.0, None
    ));
    assert!(!MemoryOptimizer::should_auto_optimize(
        &cfg,
        18.0,
        8.0,
        Some(60)
    ));
    assert!(MemoryOptimizer::should_auto_optimize(
        &cfg,
        18.0,
        8.0,
        Some(150)
    ));

    cfg.enabled = false;
    assert!(!MemoryOptimizer::should_auto_optimize(
        &cfg, 10.0, 5.0, None
    ));
}

#[cfg(windows)]
#[test]
fn queries_live_windows_memory_detail() {
    let detail = MemoryOptimizer::query_memory_detail();
    assert!(detail.total_phys > 0);
    assert!(detail.avail_phys <= detail.total_phys);
    assert!(detail.used_phys <= detail.total_phys);
}
