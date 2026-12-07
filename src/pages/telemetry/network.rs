use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, Styled as _, component::StyledExt as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::app::OphanApp;
use crate::components::telemetry_graph::{
    TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph,
};
use crate::infra::format::{format_bytes, format_rate};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

use super::{render_section_band, render_stage_hero};

pub(super) fn render_network_stage(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
) -> AnyElement {
    let snap = &app.snapshot;
    let show_totals = tier != LayoutTier::Compact;
    let total_rx: u64 = snap.networks.iter().map(|n| n.total_rx_bytes).sum();
    let total_tx: u64 = snap.networks.iter().map(|n| n.total_tx_bytes).sum();

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(render_stage_hero(
            "Telemetry · Network",
            format!("{} Network Interfaces", snap.networks.len()),
            Some(format!(
                "Session RX {} · TX {}",
                format_bytes(total_rx),
                format_bytes(total_tx)
            )),
            format_rate(snap.total_net_rx_rate + snap.total_net_tx_rate),
            Some(format!(
                "D {} · U {}",
                format_rate(snap.total_net_rx_rate),
                format_rate(snap.total_net_tx_rate)
            )),
            colors.foreground,
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Network interface throughput".into(),
                subtitle: format!("{} active adapters", snap.networks.len()),
                primary: TelemetrySeries {
                    label: "Download".into(),
                    values: app.history.net_rx_kbps.iter().copied().collect(),
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "Upload".into(),
                    values: app.history.net_tx_kbps.iter().copied().collect(),
                    color: colors.ram_free,
                }),
                fixed_max: None,
                threshold_pct: None,
                height: px(220.0),
                header_right: None,
                unit_formatter: |kbps| format!("{:.0} KB/s", kbps),
            },
            colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(render_section_band(
                    "Network adapters",
                    Some(format!("{} interfaces", snap.networks.len())),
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
                        .child(div().flex_1().child("Interface"))
                        .child(div().w(px(120.0)).text_right().child("Download"))
                        .child(div().w(px(120.0)).text_right().child("Upload"))
                        .when(show_totals, |this| {
                            this.child(div().w(px(128.0)).text_right().child("Received"))
                                .child(div().w(px(128.0)).text_right().child("Sent"))
                        }),
                )
                .children(snap.networks.iter().map(|net| {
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
                                .child(net.name.clone()),
                        )
                        .child(
                            div()
                                .w(px(120.0))
                                .text_right()
                                .text_color(colors.primary)
                                .child(format_rate(net.rx_bytes_per_sec)),
                        )
                        .child(
                            div()
                                .w(px(120.0))
                                .text_right()
                                .text_color(colors.secondary_text)
                                .child(format_rate(net.tx_bytes_per_sec)),
                        )
                        .when(show_totals, |this| {
                            this.child(
                                div()
                                    .w(px(128.0))
                                    .text_right()
                                    .text_color(colors.muted_foreground)
                                    .child(format_bytes(net.total_rx_bytes)),
                            )
                            .child(
                                div()
                                    .w(px(128.0))
                                    .text_right()
                                    .text_color(colors.muted_foreground)
                                    .child(format_bytes(net.total_tx_bytes)),
                            )
                        })
                })),
        )
        .into_any_element()
}
