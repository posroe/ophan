use ophan::features::settings::AppSettings;
use ophan::features::telemetry::ProcessViewMode;
use ophan::shared::styles::motion::RefreshRate;

#[test]
fn settings_json_roundtrip_preserves_values() {
    let mut cfg = AppSettings::default();
    assert_eq!(cfg.default_view_mode, ProcessViewMode::Tree);
    cfg.is_dark = false;
    cfg.refresh_rate = RefreshRate::Fast250ms;
    cfg.default_view_mode = ProcessViewMode::Flat;
    cfg.show_footer_telemetry = false;
    cfg.auto_opt.enabled = true;
    cfg.auto_opt.free_ram_threshold_pct = 32.0;
    cfg.auto_opt.cooldown_secs = 300;
    cfg.opt_options.flush_modified_list = true;

    let json = cfg.to_json_pretty().expect("serialize settings");
    let decoded = AppSettings::from_json_str(&json).expect("deserialize settings");

    assert!(!decoded.is_dark);
    assert_eq!(decoded.refresh_rate, RefreshRate::Fast250ms);
    assert_eq!(decoded.default_view_mode, ProcessViewMode::Flat);
    assert!(!decoded.show_footer_telemetry);
    assert!(decoded.auto_opt.enabled);
    assert_eq!(decoded.auto_opt.free_ram_threshold_pct, 32.0);
    assert_eq!(decoded.auto_opt.cooldown_secs, 300);
    assert!(decoded.opt_options.flush_modified_list);
}

#[test]
fn settings_json_fills_missing_fields_with_defaults() {
    let partial = r#"{ "is_dark": false, "default_view_mode": "App" }"#;
    let decoded = AppSettings::from_json_str(partial).expect("parse partial settings");
    let defaults = AppSettings::default();

    assert!(!decoded.is_dark);
    assert_eq!(decoded.refresh_rate, defaults.refresh_rate);
    assert_eq!(decoded.default_view_mode, ProcessViewMode::Tree);
    assert_eq!(
        decoded.show_footer_telemetry,
        defaults.show_footer_telemetry
    );
    assert_eq!(
        decoded.opt_options.excluded_processes,
        defaults.opt_options.excluded_processes
    );
}
