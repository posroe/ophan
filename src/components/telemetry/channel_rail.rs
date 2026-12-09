use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, component::StyledExt as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::app::OphanApp;
use crate::components::sparkline::render_sparkline;
use crate::infra::format::{format_bytes, format_freq_mhz, format_percent, format_rate};
use crate::infra::platform::{Platform, capabilities};
use crate::pages::TelemetryChannel;
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Flush cardless left vertical channel selector rail (or compact horizontal underline strip).
pub fn render_channel_rail(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let snap = &app.snapshot;
    let mem = &snap.mem_detail;
    let caps = capabilities();

    let cpu_vals: Vec<f32> = app.history.cpu_pct.iter().copied().collect();
    let gpu_vals: Vec<f32> = app.history.gpu_pct.iter().copied().collect();
    let mem_vals: Vec<f32> = app.history.mem_used_pct.iter().copied().collect();
    let disk_vals: Vec<f32> = app
        .history
        .disk_read_mbps
        .iter()
        .zip(app.history.disk_write_mbps.iter())
        .map(|(r, w)| r + w)
        .collect();
    let net_vals: Vec<f32> = app
        .history
        .net_rx_kbps
        .iter()
        .zip(app.history.net_tx_kbps.iter())
        .map(|(r, t)| r + t)
        .collect();
    let temp_vals: Vec<f32> = app.history.hottest_temp_c.iter().copied().collect();

    let channel_summary =
        |ch: TelemetryChannel| -> (String, String, Option<Vec<f32>>, Option<f32>, gpui_kit::Hsla) {
            if !ch.is_supported(caps) {
                return (
                    "N/A".to_string(),
                    format!("Not available on {}", Platform::current().label()),
                    None,
                    None,
                    colors.muted_foreground,
                );
            }
            match ch {
                TelemetryChannel::Cpu => (
                    format_percent(snap.global_cpu_pct),
                    format_freq_mhz(snap.avg_cpu_freq_mhz),
                    Some(cpu_vals.clone()),
                    Some(100.0),
                    colors.primary,
                ),
                TelemetryChannel::Memory => (
                    format!("{:.1}%", mem.used_pct()),
                    format!("{} used", format_bytes(mem.used_phys)),
                    Some(mem_vals.clone()),
                    Some(100.0),
                    colors.ram_used,
                ),
                TelemetryChannel::Gpu => {
                    let sub = if snap.gpus.is_empty() {
                        "No GPU detected".to_string()
                    } else if snap.total_vram_total > 0 {
                        format!(
                            "{} / {}",
                            format_bytes(snap.total_vram_used),
                            format_bytes(snap.total_vram_total)
                        )
                    } else {
                        snap.gpus[0].name.clone()
                    };
                    (
                        format_percent(snap.global_gpu_pct),
                        sub,
                        Some(gpu_vals.clone()),
                        Some(100.0),
                        colors.primary,
                    )
                }
                TelemetryChannel::Storage => {
                    let count = snap.disks.len();
                    (
                        format_rate(snap.total_disk_read_rate + snap.total_disk_write_rate),
                        if count == 1 {
                            "1 volume".to_string()
                        } else {
                            format!("{count} volumes")
                        },
                        Some(disk_vals.clone()),
                        None,
                        colors.ram_standby,
                    )
                }
                TelemetryChannel::Network => {
                    let count = snap.networks.len();
                    (
                        format_rate(snap.total_net_rx_rate + snap.total_net_tx_rate),
                        if count == 1 {
                            "1 adapter".to_string()
                        } else {
                            format!("{count} adapters")
                        },
                        Some(net_vals.clone()),
                        None,
                        colors.ram_free,
                    )
                }
                TelemetryChannel::Thermals => {
                    let hottest = snap
                        .sensors
                        .iter()
                        .map(|s| s.temperature_c)
                        .fold(f32::NEG_INFINITY, f32::max);
                    let val = if snap.sensors.is_empty() || !hottest.is_finite() {
                        "N/A".to_string()
                    } else {
                        format!("{:.1} °C", hottest)
                    };
                    let spark = (!snap.sensors.is_empty()).then(|| temp_vals.clone());
                    let count = snap.sensors.len();
                    (
                        val,
                        if count == 1 {
                            "1 zone".to_string()
                        } else {
                            format!("{count} zones")
                        },
                        spark,
                        Some(100.0),
                        colors.destructive,
                    )
                }
            }
        };

    if tier == LayoutTier::Compact {
        return div()
            .w_full()
            .flex_shrink_0()
            .bg(colors.sidebar)
            .border_b_1()
            .border_color(colors.border)
            .flex()
            .flex_wrap()
            .items_center()
            .children(TelemetryChannel::ALL.into_iter().map(|ch| {
                let active = app.telemetry_channel == ch;
                let supported = ch.is_supported(caps);
                let (val, _, _, _, _) = channel_summary(ch);
                div()
                    .id(("ch-pill", ch as usize))
                    .relative()
                    .px_3()
                    .py_2()
                    .border_r_1()
                    .border_color(colors.border.opacity(0.6))
                    .when(supported, |s| s.cursor_pointer())
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .when(active && supported, |s| {
                        s.bg(colors.background)
                            .text_color(colors.foreground)
                            .font_semibold()
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .h(px(2.0))
                                    .bg(colors.primary),
                            )
                    })
                    .when(!active, |s| {
                        s.text_color(colors.muted_foreground).when(supported, |s| {
                            s.hover(|h| h.bg(colors.surface.opacity(0.6)).text_color(colors.foreground))
                        })
                    })
                    .when(!supported, |s| s.opacity(0.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if supported {
                            this.telemetry_channel = ch;
                            cx.notify();
                        }
                    }))
                    .child(ch.label())
                    .child(div().text_color(colors.secondary_text).child(val))
            }))
            .into_any_element();
    }

    let render_rail_row = |ch: TelemetryChannel, border_b: bool| {
        let active = app.telemetry_channel == ch;
        let supported = ch.is_supported(caps);
        let (val, sub, vals_opt, fixed_max, line_color) = channel_summary(ch);
        div()
            .id(("ch-rail", ch as usize))
            .relative()
            .px_4()
            .py_3()
            .when(border_b, |s| {
                s.border_b_1().border_color(colors.border.opacity(0.6))
            })
            .when(supported, |s| s.cursor_pointer())
            .bg(if active && supported {
                colors.background
            } else {
                colors.sidebar
            })
            .when(active && supported, |s| {
                s.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.0))
                        .bg(colors.primary),
                )
            })
            .when(supported, |s| {
                s.hover(|h| {
                    h.bg(if active {
                        colors.background
                    } else {
                        colors.surface.opacity(0.65)
                    })
                })
            })
            .when(!supported, |s| s.opacity(0.5))
            .on_click(cx.listener(move |this, _, _, cx| {
                if supported {
                    this.telemetry_channel = ch;
                    cx.notify();
                }
            }))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(if active {
                                colors.foreground
                            } else {
                                colors.muted_foreground
                            })
                            .child(ch.label()),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .text_color(colors.foreground)
                            .child(val),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .truncate()
                            .child(sub),
                    ),
            )
            .when_some(vals_opt, |this, vals| {
                this.child(render_sparkline(
                    &vals,
                    fixed_max,
                    line_color,
                    0.15,
                    px(58.0),
                    px(26.0),
                ))
            })
    };

    div()
        .w(px(220.0))
        .h_full()
        .flex_shrink_0()
        .bg(colors.sidebar)
        .border_r_1()
        .border_color(colors.border)
        .flex()
        .flex_col()
        .child(
            div()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(colors.border)
                .text_xs()
                .font_semibold()
                .text_color(colors.muted_foreground)
                .child("Channels"),
        )
        .children(
            TelemetryChannel::ALL
                .into_iter()
                .map(|ch| render_rail_row(ch, true)),
        )
        .into_any_element()
}
