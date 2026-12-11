use ophan_app::shared::gpu::{
    GpuMonitor, parse_gpu_instance_engine, parse_gpu_instance_luid, parse_gpu_instance_pid,
};

#[test]
fn parses_pdh_gpu_instance_tokens() {
    let inst = "pid_14820_luid_0x00000000_0x00012A4C_phys_0_eng_0_engtype_VideoDecode";
    assert_eq!(parse_gpu_instance_pid(inst), Some(14820));
    assert_eq!(parse_gpu_instance_luid(inst), Some((0, 0x0001_2A4C)));
    assert_eq!(
        parse_gpu_instance_engine(inst).as_deref(),
        Some("Video Decode")
    );

    let adapter_inst = "luid_0xFFFFFFFF_0x000010DE_phys_0";
    assert_eq!(parse_gpu_instance_pid(adapter_inst), None);
    assert_eq!(parse_gpu_instance_luid(adapter_inst), Some((-1, 0x10DE)));
}

#[test]
fn queries_live_windows_gpu_adapters() {
    let mut mon = GpuMonitor::new();
    let sample = mon.collect();
    // Does not panic on any Windows configuration; if adapters exist, names must be non-empty.
    for gpu in &sample.adapters {
        assert!(!gpu.name.is_empty());
    }
}
