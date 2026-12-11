use ophan_app::shared::format::*;

#[test]
fn formats_byte_scales() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(4096), "4 KB");
    assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
    assert_eq!(format_bytes(8 * 1024 * 1024 * 1024), "8.00 GB");
}

#[test]
fn formats_signed_deltas() {
    assert_eq!(format_signed_bytes(1024 * 1024), "+1.0 MB");
    assert_eq!(format_signed_bytes(-(2 * 1024 * 1024)), "-2.0 MB");
}

#[test]
fn formats_rates_and_uptime() {
    assert_eq!(format_rate(0.0), "0 B/s");
    assert_eq!(format_rate(2048.0), "2 KB/s");
    assert_eq!(format_rate(5.5 * 1024.0 * 1024.0), "5.5 MB/s");
    assert_eq!(format_uptime(3661), "01h 01m 01s");
    assert_eq!(format_uptime(90061), "1d 01h 01m 01s");
}

#[test]
fn formats_freq_and_percent() {
    assert_eq!(format_freq_mhz(850), "850 MHz");
    assert_eq!(format_freq_mhz(3850), "3.85 GHz");
    assert_eq!(format_percent(14.24), "14.2%");
}
