use ophan_app::shared::app_icon::{AppIconCache, load_ophan_app_icon};

#[test]
fn extracts_explorer_exe_icon() {
    let mut cache = AppIconCache::default();
    let icon = cache
        .get_or_extract(r"C:\Windows\explorer.exe")
        .expect("explorer.exe should expose a Win32 icon");
    let size = icon.size(0);
    assert_eq!(size.width.0, 32);
    assert_eq!(size.height.0, 32);
    let bytes = icon.as_bytes(0).expect("icon bytes should exist");
    assert!(bytes.chunks_exact(4).any(|px| px[3] > 0));
}

#[test]
fn loads_embedded_win32_app_icon() {
    let icon = load_ophan_app_icon().expect("embedded Win32 resource ID 1 should load");
    let size = icon.size(0);
    assert_eq!(size.width.0, 32);
    assert_eq!(size.height.0, 32);
    let bytes = icon.as_bytes(0).expect("app icon bytes should exist");
    assert!(bytes.chunks_exact(4).any(|px| px[3] > 0));
}
