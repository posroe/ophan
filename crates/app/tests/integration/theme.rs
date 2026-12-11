use gpui_kit::{Hsla, Rgba};
use ophan_app::shared::styles::theme::OphanColors;

/// Computes the WCAG 2.1 contrast ratio between a foreground and background color.
fn wcag_contrast_ratio(fg: Hsla, bg: Hsla) -> f32 {
    fn srgb_to_linear(c: f32) -> f32 {
        let c = c.clamp(0.0, 1.0);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn rel_luminance(rgb: Rgba) -> f32 {
        0.2126 * srgb_to_linear(rgb.r)
            + 0.7152 * srgb_to_linear(rgb.g)
            + 0.0722 * srgb_to_linear(rgb.b)
    }

    let bg_rgb = bg.to_rgb();
    let mut fg_rgb = fg.to_rgb();
    if fg_rgb.a < 1.0 {
        let a = fg_rgb.a.clamp(0.0, 1.0);
        fg_rgb.r = fg_rgb.r * a + bg_rgb.r * (1.0 - a);
        fg_rgb.g = fg_rgb.g * a + bg_rgb.g * (1.0 - a);
        fg_rgb.b = fg_rgb.b * a + bg_rgb.b * (1.0 - a);
    }

    let l1 = rel_luminance(fg_rgb);
    let l2 = rel_luminance(bg_rgb);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn assert_mode_wcag_aa(c: &OphanColors, mode_name: &str) {
    let pairs = [
        ("foreground on background", c.foreground, c.background),
        ("foreground on surface", c.foreground, c.surface),
        ("foreground on sidebar", c.foreground, c.sidebar),
        (
            "secondary_text on background",
            c.secondary_text,
            c.background,
        ),
        ("secondary_text on surface", c.secondary_text, c.surface),
        ("secondary_text on sidebar", c.secondary_text, c.sidebar),
        (
            "muted_foreground on background",
            c.muted_foreground,
            c.background,
        ),
        ("muted_foreground on surface", c.muted_foreground, c.surface),
        ("muted_foreground on sidebar", c.muted_foreground, c.sidebar),
        ("primary on background", c.primary, c.background),
        ("primary on surface", c.primary, c.surface),
        (
            "primary_foreground on primary",
            c.primary_foreground,
            c.primary,
        ),
        ("destructive on background", c.destructive, c.background),
        ("destructive on surface", c.destructive, c.surface),
        ("ram_standby on background", c.ram_standby, c.background),
        ("ram_standby on surface", c.ram_standby, c.surface),
        ("ram_free on background", c.ram_free, c.background),
        ("ram_free on surface", c.ram_free, c.surface),
    ];

    for (label, fg, bg) in pairs {
        let ratio = wcag_contrast_ratio(fg, bg);
        assert!(
            ratio >= 4.5,
            "{mode_name} pair '{label}' contrast ratio {ratio:.2}:1 is below WCAG AA 4.5:1"
        );
    }
}

#[test]
fn dark_mode_text_pairs_meet_wcag_aa() {
    let c = OphanColors::from_mode(true);
    assert_mode_wcag_aa(&c, "Dark");
}

#[test]
fn light_mode_text_pairs_meet_wcag_aa() {
    let c = OphanColors::from_mode(false);
    assert_mode_wcag_aa(&c, "Light");
}
