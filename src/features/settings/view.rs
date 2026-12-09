use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _,
    component::{
        Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        switch::Switch,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::shared::format::{format_bytes, format_uptime};
use crate::shared::platform::shortcut_modifier_label;
use crate::shared::styles::motion::RefreshRate;
use crate::shared::styles::theme::OphanColors;

fn section_header(title: &'static str, subtitle: &'static str, colors: &OphanColors) -> AnyElement {
    div()
        .w_full()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(colors.border)
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_lg()
                .font_semibold()
                .text_color(colors.foreground)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(colors.muted_foreground)
                .child(subtitle),
        )
        .into_any_element()
}

fn setting_row(
    title: &'static str,
    description: impl Into<SharedString>,
    control: AnyElement,
    colors: &OphanColors,
) -> AnyElement {
    div()
        .w_full()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(colors.border.opacity(0.7))
        .flex()
        .items_center()
        .justify_between()
        .gap_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(colors.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(description.into()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

fn subsection_band(label: &'static str, colors: &OphanColors) -> AnyElement {
    div()
        .px_6()
        .py_3()
        .bg(colors.surface.opacity(0.45))
        .border_b_1()
        .border_color(colors.border)
        .text_xs()
        .font_semibold()
        .text_color(colors.muted_foreground)
        .child(label)
        .into_any_element()
}

pub(crate) fn render_preferences_section(
    app: &OphanApp,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let theme_seg = div()
        .h(px(32.0))
        .flex()
        .items_center()
        .gap_1()
        .p(px(2.0))
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .rounded(px(6.0))
        .children(
            [(true, "Dark"), (false, "Light")]
                .into_iter()
                .map(|(dark, lbl)| {
                    let active = app.is_dark == dark;
                    div()
                        .id(("set-theme", dark as usize))
                        .h_full()
                        .px_3()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .border_1()
                        .cursor_pointer()
                        .text_xs()
                        .when(active, |s| {
                            s.bg(colors.background)
                                .border_color(colors.border)
                                .font_semibold()
                                .text_color(colors.foreground)
                        })
                        .when(!active, |s| {
                            s.border_color(colors.surface)
                                .text_color(colors.muted_foreground)
                                .hover(|h| h.text_color(colors.foreground))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_theme_mode(dark, window, cx);
                        }))
                        .child(lbl)
                }),
        )
        .into_any_element();

    let footer_sw = Switch::new("set-footer-telem")
        .checked(app.show_footer_telemetry)
        .on_change(cx.listener(|this, val, _, cx| {
            this.show_footer_telemetry = *val;
            this.save_settings();
            cx.notify();
        }))
        .into_any_element();

    let rates = [
        RefreshRate::Fast250ms,
        RefreshRate::Balanced500ms,
        RefreshRate::Normal1s,
        RefreshRate::Low2s,
    ];
    let rate_seg = div()
        .h(px(32.0))
        .flex()
        .items_center()
        .gap_1()
        .p(px(2.0))
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .rounded(px(6.0))
        .children(rates.into_iter().map(|rate| {
            let active = app.refresh_rate == rate;
            div()
                .id(("set-rate", rate as usize))
                .h_full()
                .px_3()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .border_1()
                .cursor_pointer()
                .text_xs()
                .when(active, |s| {
                    s.bg(colors.background)
                        .border_color(colors.border)
                        .font_semibold()
                        .text_color(colors.foreground)
                })
                .when(!active, |s| {
                    s.border_color(colors.surface)
                        .text_color(colors.muted_foreground)
                        .hover(|h| h.text_color(colors.foreground))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.refresh_rate = rate;
                    this.save_settings();
                    cx.notify();
                }))
                .child(rate.label())
        }))
        .into_any_element();

    let reset_ctrl = Button::new("set-reset-all")
        .small()
        .danger()
        .outline()
        .label("Reset defaults")
        .on_click(cx.listener(|this, _, window, cx| {
            this.open_reset_settings_modal(window, cx);
        }))
        .into_any_element();

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(section_header(
            "Preferences",
            "Persistent appearance, sampling cadence, and defaults",
            colors,
        ))
        .child(subsection_band("Appearance & status bar", colors))
        .child(setting_row(
            "Color theme",
            "Switch Ophan between Dark and Light cockpit palettes",
            theme_seg,
            colors,
        ))
        .child(setting_row(
            "Footer telemetry readouts",
            "Show clickable CPU, GPU, and RAM metrics in the bottom status bar",
            footer_sw,
            colors,
        ))
        .child(subsection_band("Monitoring", colors))
        .child(setting_row(
            "Refresh cadence",
            "How frequently CPU, GPU, memory, and process metrics sample",
            rate_seg,
            colors,
        ))
        .child(subsection_band("Reset", colors))
        .child(setting_row(
            "Restore defaults",
            "Reset theme, sampling cadence, memory cleanup stages, and guardrails",
            reset_ctrl,
            colors,
        ))
        .into_any_element()
}

pub(crate) fn render_system_section(
    app: &OphanApp,
    mono_font: &SharedString,
    colors: &OphanColors,
) -> AnyElement {
    let snap = &app.snapshot;
    let mem = &snap.mem_detail;

    let mod_key = shortcut_modifier_label();
    let shortcuts = [
        (format!("{mod_key} + 1"), "Switch to Tasks workspace"),
        (format!("{mod_key} + 2"), "Switch to Telemetry oscilloscope"),
        (format!("{mod_key} + 3"), "Switch to Active Ports"),
        (format!("{mod_key} + 4"), "Switch to Services"),
        (format!("{mod_key} + 5"), "Switch to Startup apps"),
        (
            format!("{mod_key} + 6 / {mod_key} + ,"),
            "Switch to System (Tools & Settings)",
        ),
        (
            format!("{mod_key} + F"),
            "Focus search filter (active table)",
        ),
        (format!("{mod_key} + M"), "Run quick memory cleanup"),
        ("↑ / ↓".to_string(), "Move row selection in active table"),
        ("Delete".to_string(), "Confirm end selected process (Tasks)"),
        (
            "Esc".to_string(),
            "Clear current selection / close inspector",
        ),
    ];

    let env_rows = [
        ("Hostname", snap.host_name.clone()),
        ("Operating system", snap.os_version.clone()),
        ("Kernel build", snap.kernel_version.clone()),
        (
            "Session privilege",
            if mem.is_elevated {
                "Administrator (Full engine)".into()
            } else {
                "Standard user".into()
            },
        ),
        ("Processor", snap.cpu_brand.clone()),
        ("Physical memory", format_bytes(mem.total_phys)),
        ("System uptime", format_uptime(snap.uptime_secs)),
        ("Ophan version", "0.1.0".into()),
    ];

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(section_header(
            "System & Shortcuts",
            "Keyboard shortcuts and host telemetry runtime environment",
            colors,
        ))
        .child(
            div()
                .px_6()
                .py_3()
                .bg(colors.surface.opacity(0.45))
                .border_b_1()
                .border_color(colors.border)
                .text_xs()
                .font_semibold()
                .text_color(colors.muted_foreground)
                .child("Keyboard shortcuts"),
        )
        .children(shortcuts.into_iter().map(|(keys, desc)| {
            div()
                .px_6()
                .py_3()
                .border_b_1()
                .border_color(colors.border.opacity(0.6))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.secondary_text)
                        .child(desc),
                )
                .child(
                    div()
                        .px_2()
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(colors.surface)
                        .border_1()
                        .border_color(colors.border)
                        .text_xs()
                        .font_family(mono_font.clone())
                        .text_color(colors.foreground)
                        .child(keys),
                )
        }))
        .child(
            div()
                .px_6()
                .py_3()
                .bg(colors.surface.opacity(0.45))
                .border_b_1()
                .border_color(colors.border)
                .text_xs()
                .font_semibold()
                .text_color(colors.muted_foreground)
                .child("Host environment"),
        )
        .children(env_rows.into_iter().map(|(label, val)| {
            div()
                .px_6()
                .py_3()
                .border_b_1()
                .border_color(colors.border.opacity(0.6))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .text_xs()
                .child(div().text_color(colors.muted_foreground).child(label))
                .child(div().text_color(colors.foreground).truncate().child(val))
        }))
        .into_any_element()
}
