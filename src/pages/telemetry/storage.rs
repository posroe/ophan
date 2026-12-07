use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, Styled as _, component::StyledExt as _, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::app::OphanApp;
use crate::components::telemetry_graph::{
    TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph,
};
use crate::infra::format::{format_bytes, format_rate};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

use super::{render_section_band, render_stage_hero};

pub(super) fn render_storage_stage(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
) -> AnyElement {
    let snap = &app.snapshot;
    let total_cap: u64 = snap.disks.iter().map(|d| d.total_bytes).sum();
    let total_avail: u64 = snap.disks.iter().map(|d| d.available_bytes).sum();
    let total_rate = snap.total_disk_read_rate + snap.total_disk_write_rate;
    let compact = tier == LayoutTier::Compact;

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(render_stage_hero(
            "Telemetry · Storage",
            format!("{} Mounted Volumes", snap.disks.len()),
            Some(format!(
                "Capacity {} · Free {}",
                format_bytes(total_cap),
                format_bytes(total_avail)
            )),
            format_rate(total_rate),
            Some(format!(
                "R {} · W {}",
                format_rate(snap.total_disk_read_rate),
                format_rate(snap.total_disk_write_rate)
            )),
            colors.foreground,
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Aggregate disk throughput".into(),
                subtitle: "Measured across active processes".into(),
                primary: TelemetrySeries {
                    label: "Read".into(),
                    values: app.history.disk_read_mbps.iter().copied().collect(),
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "Write".into(),
                    values: app.history.disk_write_mbps.iter().copied().collect(),
                    color: colors.secondary_text,
                }),
                fixed_max: None,
                threshold_pct: None,
                height: px(220.0),
                header_right: None,
                unit_formatter: |mbps| format!("{:.1} MB/s", mbps),
            },
            colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(render_section_band(
                    "Mounted volumes",
                    Some(format!("{} volumes", snap.disks.len())),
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
                        .child(div().flex_1().min_w_0().child("Volume"))
                        .when(!compact, |this| {
                            this.child(div().w(px(130.0)).child("Media · FS"))
                        })
                        .child(div().w(px(170.0)).child("Usage"))
                        .child(div().w(px(96.0)).text_right().child("Used"))
                        .child(div().w(px(96.0)).text_right().child("Free"))
                        .when(!compact, |this| {
                            this.child(div().w(px(96.0)).text_right().child("Total"))
                        }),
                )
                .children(snap.disks.iter().map(|d| {
                    let pct = d.used_pct().clamp(0.0, 100.0);
                    let bar_color = if pct > 88.0 {
                        colors.destructive
                    } else {
                        colors.chart_2
                    };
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
                                .min_w_0()
                                .text_sm()
                                .font_medium()
                                .text_color(colors.foreground)
                                .truncate()
                                .child(format!("{} {}", d.mount_point, d.name)),
                        )
                        .when(!compact, |this| {
                            this.child(
                                div()
                                    .w(px(130.0))
                                    .text_color(colors.muted_foreground)
                                    .truncate()
                                    .child(format!("{} · {}", d.kind, d.fs_type)),
                            )
                        })
                        .child(
                            div()
                                .w(px(170.0))
                                .pr_3()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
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
                                )
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .text_right()
                                        .text_color(colors.secondary_text)
                                        .child(format!("{:.0}%", pct)),
                                ),
                        )
                        .child(
                            div()
                                .w(px(96.0))
                                .text_right()
                                .text_color(colors.foreground)
                                .child(format_bytes(d.used_bytes())),
                        )
                        .child(
                            div()
                                .w(px(96.0))
                                .text_right()
                                .text_color(colors.ram_free)
                                .child(format_bytes(d.available_bytes)),
                        )
                        .when(!compact, |this| {
                            this.child(
                                div()
                                    .w(px(96.0))
                                    .text_right()
                                    .text_color(colors.muted_foreground)
                                    .child(format_bytes(d.total_bytes)),
                            )
                        })
                })),
        )
        .into_any_element()
}
