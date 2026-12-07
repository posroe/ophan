use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, Styled as _, component::StyledExt as _, div, px,
    relative,
};

use crate::app::OphanApp;
use crate::components::telemetry_graph::{
    TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph,
};
use crate::styles::theme::OphanColors;

use super::{hero_metric_color, render_section_band, render_stage_hero};

pub(super) fn render_thermals_stage(
    app: &OphanApp,
    colors: &OphanColors,
) -> AnyElement {
    let sensors = &app.snapshot.sensors;
    if sensors.is_empty() {
        return div()
            .w_full()
            .px_6()
            .py_10()
            .border_b_1()
            .border_color(colors.border)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(colors.foreground)
                    .child("No thermal zones reported"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child("Windows only exposes temperature sensors here when motherboard firmware or ACPI thermal drivers surface them"),
            )
            .into_any_element();
    }

    let hottest = sensors
        .iter()
        .map(|s| s.temperature_c)
        .fold(f32::NEG_INFINITY, f32::max);
    let peak_overall = sensors
        .iter()
        .map(|s| s.max_c)
        .fold(f32::NEG_INFINITY, f32::max);

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(render_stage_hero(
            "Telemetry · Thermals",
            format!("{} ACPI Thermal Zones", sensors.len()),
            Some("Hottest sensor live envelope & session peak".to_string()),
            format!("{:.1} °C", hottest.max(0.0)),
            Some(format!("Peak {:.1} °C", peak_overall.max(0.0))),
            hero_metric_color(hottest, colors),
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Thermal envelope".into(),
                subtitle: "Hottest reported ACPI sensor over rolling window".into(),
                primary: TelemetrySeries {
                    label: "Peak °C".into(),
                    values: app.history.hottest_temp_c.iter().copied().collect(),
                    color: colors.destructive,
                },
                secondary: None,
                fixed_max: Some(100.0),
                threshold_pct: Some(85.0),
                height: px(220.0),
                header_right: None,
                unit_formatter: |c| format!("{:.1} °C", c),
            },
            colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(render_section_band(
                    "Thermal zones",
                    Some(format!("{} sensors", sensors.len())),
                    colors,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px_6()
                        .py_2()
                        .bg(colors.surface.opacity(0.25))
                        .border_b_1()
                        .border_color(colors.border)
                        .text_xs()
                        .font_medium()
                        .text_color(colors.muted_foreground)
                        .child(div().flex_1().child("Sensor zone"))
                        .child(div().w(px(90.0)).text_right().child("Current"))
                        .child(div().w(px(150.0)).pl_4().child("Range"))
                        .child(div().w(px(86.0)).text_right().child("Peak"))
                        .child(div().w(px(120.0)).text_right().child("Threshold")),
                )
                .children(sensors.iter().map(|s| {
                    let temp = s.temperature_c.max(0.0);
                    let pct = temp.clamp(0.0, 100.0);
                    let bar_color = colors.load_color(pct);
                    div()
                        .flex()
                        .items_center()
                        .h(px(40.0))
                        .px_6()
                        .border_b_1()
                        .border_color(colors.border.opacity(0.6))
                        .text_xs()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_medium()
                                .text_color(colors.foreground)
                                .truncate()
                                .child(s.label.clone()),
                        )
                        .child(
                            div()
                                .w(px(90.0))
                                .text_right()
                                .font_semibold()
                                .text_color(bar_color)
                                .child(format!("{:.1} °C", temp)),
                        )
                        .child(
                            div()
                                .w(px(150.0))
                                .pl_4()
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(4.0))
                                        .rounded(px(2.0))
                                        .bg(colors.secondary)
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(pct / 100.0))
                                                .bg(bar_color),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w(px(86.0))
                                .text_right()
                                .text_color(colors.secondary_text)
                                .child(format!("{:.1} °C", s.max_c)),
                        )
                        .child(
                            div()
                                .w(px(120.0))
                                .text_right()
                                .text_color(colors.muted_foreground)
                                .child(
                                    s.critical_c
                                        .map(|c| format!("Crit {:.0} °C", c))
                                        .unwrap_or_else(|| "Nominal".into()),
                                ),
                        )
                })),
        )
        .into_any_element()
}
