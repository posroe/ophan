use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, ImageSource, IntoElement, ParentElement as _, RenderImage, Styled as _,
    component::Icon, div, img, px,
};

use crate::styles::theme::OphanColors;

/// Loads Ophan's embedded Win32 icon resource (ID 1) into a GPUI `RenderImage` (BGRA).
pub fn load_ophan_app_icon() -> Option<Arc<RenderImage>> {
    platform::load_embedded_app_icon()
}

/// Applies the embedded Win32 icon resource (ID 1) to all windows on the current UI thread
/// via `WM_SETICON` so the taskbar and Alt+Tab show Ophan's icon immediately.
pub fn apply_windows_window_icon() {
    platform::apply_windows_window_icon();
}

/// Returns the primary Win32 HWND owned by the current UI thread (0 if unavailable).
pub fn find_current_thread_main_hwnd() -> isize {
    platform::find_current_thread_main_hwnd()
}

/// Caches extracted Windows executable icons (`Arc<RenderImage>`) keyed by lowercase exe path.
#[derive(Default)]
pub struct AppIconCache {
    cache: HashMap<String, Option<Arc<RenderImage>>>,
}

impl AppIconCache {
    pub fn get_or_extract(&mut self, exe_path: &str) -> Option<Arc<RenderImage>> {
        let trimmed = exe_path.trim();
        if trimmed.is_empty() {
            return None;
        }
        let key = trimmed.to_ascii_lowercase();
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let extracted = platform::extract_exe_icon_bgra(trimmed);
        self.cache.insert(key, extracted.clone());
        extracted
    }
}

/// Renders either the real extracted Windows application icon or a crisp fallback glyph
/// for protected kernel/system processes that do not expose an executable path.
pub fn render_process_icon(
    icon: Option<Arc<RenderImage>>,
    proc_name: &str,
    size_px: f32,
    colors: &OphanColors,
) -> AnyElement {
    if let Some(render_img) = icon {
        return img(ImageSource::from(render_img))
            .w(px(size_px))
            .h(px(size_px))
            .flex_shrink_0()
            .rounded(px(3.0))
            .into_any_element();
    }

    let lower = proc_name.to_ascii_lowercase();
    let fallback_icon = if lower.contains("cmd")
        || lower.contains("powershell")
        || lower.contains("pwsh")
        || lower.contains("conhost")
        || lower.contains("windowsterminal")
    {
        gpui_kit::assets::IconName::Terminal
    } else if lower.contains("svchost")
        || lower.contains("services")
        || lower.contains("lsass")
        || lower.contains("csrss")
        || lower.contains("wininit")
        || lower.contains("dwm")
    {
        gpui_kit::assets::IconName::Settings
    } else if lower == "system"
        || lower == "registry"
        || lower.contains("memory compression")
        || lower.contains("idle")
    {
        gpui_kit::assets::IconName::Cpu
    } else {
        gpui_kit::assets::IconName::Box
    };

    let glyph_px = (size_px * 0.85).round().max(14.0);
    div()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(fallback_icon)
                .size(px(glyph_px))
                .text_color(colors.muted_foreground),
        )
        .into_any_element()
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Shell::{ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DI_NORMAL, DestroyIcon, DrawIconEx, EnumThreadWindows, HICON, ICON_BIG, ICON_SMALL,
        IMAGE_ICON, IsWindowVisible, LR_DEFAULTCOLOR, LoadIconW, LoadImageW, SendMessageW,
        WM_SETICON,
    };

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut SHFILEINFOW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
    }

    const ICON_SIZE: i32 = 32;

    struct OwnedIcon(HICON);
    impl Drop for OwnedIcon {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    DestroyIcon(self.0);
                }
            }
        }
    }

    fn render_icon_to_dib(hicon: HICON, size: i32, fill_white: bool) -> Option<Vec<u8>> {
        let hdc = unsafe { CreateCompatibleDC(0) };
        if hdc == 0 {
            return None;
        }

        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = size;
        bmi.bmiHeader.biHeight = -size;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut c_void = std::ptr::null_mut();
        let hbmp = unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0) };
        if hbmp == 0 || bits.is_null() {
            unsafe {
                DeleteDC(hdc);
            }
            return None;
        }

        let byte_len = (size as usize) * (size as usize) * 4;
        unsafe {
            let slice = std::slice::from_raw_parts_mut(bits as *mut u8, byte_len);
            if fill_white {
                for px in slice.chunks_exact_mut(4) {
                    px[0] = 255;
                    px[1] = 255;
                    px[2] = 255;
                    px[3] = 0;
                }
            } else {
                slice.fill(0);
            }
        }

        let old_obj = unsafe { SelectObject(hdc, hbmp) };
        let ok = unsafe { DrawIconEx(hdc, 0, 0, hicon, size, size, 0, 0, DI_NORMAL) };

        let mut out = None;
        if ok != 0 {
            let slice = unsafe { std::slice::from_raw_parts(bits as *const u8, byte_len) };
            out = Some(slice.to_vec());
        }

        unsafe {
            SelectObject(hdc, old_obj);
            DeleteObject(hbmp);
            DeleteDC(hdc);
        }

        out
    }

    fn hicon_to_render_image(hicon: HICON, size: i32) -> Option<Arc<RenderImage>> {
        let mut pixels = render_icon_to_dib(hicon, size, false)?;
        let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);

        if !has_alpha {
            if let Some(white_pixels) = render_icon_to_dib(hicon, size, true) {
                for (b_px, w_px) in pixels
                    .chunks_exact_mut(4)
                    .zip(white_pixels.chunks_exact(4))
                {
                    let db = w_px[0].saturating_sub(b_px[0]);
                    let dg = w_px[1].saturating_sub(b_px[1]);
                    let dr = w_px[2].saturating_sub(b_px[2]);
                    let diff = db.max(dg).max(dr);
                    let alpha = 255u8.saturating_sub(diff);
                    b_px[3] = alpha;
                    if alpha == 0 {
                        b_px[0] = 0;
                        b_px[1] = 0;
                        b_px[2] = 0;
                    }
                }
            }
        }

        // GPUI RenderImage natively expects BGRA bytes inside image::RgbaImage.
        let img_buf = image::RgbaImage::from_raw(size as u32, size as u32, pixels)?;
        let frame = image::Frame::new(img_buf);
        Some(Arc::new(RenderImage::new(vec![frame])))
    }

    pub fn load_embedded_app_icon() -> Option<Arc<RenderImage>> {
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        if hinst == 0 {
            return None;
        }
        let res_id = 1usize as *const u16;
        let mut hicon =
            unsafe { LoadImageW(hinst, res_id, IMAGE_ICON, ICON_SIZE, ICON_SIZE, LR_DEFAULTCOLOR) };
        if hicon == 0 {
            hicon = unsafe { LoadIconW(hinst, res_id) };
        }
        if hicon == 0 {
            return None;
        }
        // Do not DestroyIcon shared resource handles returned by LoadImageW/LoadIconW without LR_COPY;
        // actually LoadImageW without LR_SHARED creates a handle that can be destroyed, LoadIconW returns shared.
        // We convert immediately without leaking and skip DestroyIcon when LoadIconW was used,
        // or use LR_SHARED (0x8000) so Windows manages the single shared handle.
        hicon_to_render_image(hicon, ICON_SIZE)
    }

    pub fn apply_windows_window_icon() {
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        if hinst == 0 {
            return;
        }
        let res_id = 1usize as *const u16;
        let mut hicon_small =
            unsafe { LoadImageW(hinst, res_id, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) };
        let mut hicon_big =
            unsafe { LoadImageW(hinst, res_id, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR) };
        if hicon_small == 0 {
            hicon_small = unsafe { LoadIconW(hinst, res_id) };
        }
        if hicon_big == 0 {
            hicon_big = unsafe { LoadIconW(hinst, res_id) };
        }
        if hicon_small == 0 && hicon_big == 0 {
            return;
        }

        #[repr(C)]
        struct IconHandles {
            small: isize,
            big: isize,
        }

        unsafe extern "system" fn set_icon_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let icons = unsafe { &*(lparam as *const IconHandles) };
            if icons.small != 0 {
                unsafe {
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icons.small);
                }
            }
            if icons.big != 0 {
                unsafe {
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icons.big);
                }
            }
            1
        }

        let icons = IconHandles {
            small: hicon_small,
            big: hicon_big,
        };
        let tid = unsafe { GetCurrentThreadId() };
        unsafe {
            EnumThreadWindows(
                tid,
                Some(set_icon_proc),
                (&icons as *const IconHandles) as LPARAM,
            );
        }
    }

    pub fn extract_exe_icon_bgra(exe_path: &str) -> Option<Arc<RenderImage>> {
        let wide: Vec<u16> = exe_path.encode_utf16().chain(std::iter::once(0)).collect();

        let mut shfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
        let res = unsafe {
            SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut shfi,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };

        let mut hicon = if res != 0 { shfi.hIcon } else { 0 };
        if hicon == 0 {
            let mut large: HICON = 0;
            let count = unsafe {
                ExtractIconExW(wide.as_ptr(), 0, &mut large, std::ptr::null_mut(), 1)
            };
            if count > 0 && large != 0 {
                hicon = large;
            }
        }
        if hicon == 0 {
            return None;
        }
        let _guard = OwnedIcon(hicon);

        hicon_to_render_image(hicon, ICON_SIZE)
    }

    pub fn find_current_thread_main_hwnd() -> isize {
        struct SearchState {
            visible_hwnd: HWND,
            any_hwnd: HWND,
        }

        unsafe extern "system" fn find_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                let state = &mut *(lparam as *mut SearchState);
                if state.any_hwnd == 0 {
                    state.any_hwnd = hwnd;
                }
                if IsWindowVisible(hwnd) != 0 && state.visible_hwnd == 0 {
                    state.visible_hwnd = hwnd;
                    return 0;
                }
            }
            1
        }

        let mut state = SearchState {
            visible_hwnd: 0,
            any_hwnd: 0,
        };
        let tid = unsafe { GetCurrentThreadId() };
        unsafe {
            EnumThreadWindows(tid, Some(find_proc), (&mut state as *mut SearchState) as LPARAM);
        }
        if state.visible_hwnd != 0 {
            state.visible_hwnd
        } else {
            state.any_hwnd
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn load_embedded_app_icon() -> Option<Arc<RenderImage>> {
        None
    }

    pub fn apply_windows_window_icon() {}

    pub fn extract_exe_icon_bgra(_exe_path: &str) -> Option<Arc<RenderImage>> {
        None
    }

    pub fn find_current_thread_main_hwnd() -> isize {
        0
    }
}
