use gpui_kit::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    component::{StyledExt as _, tooltip::Tooltip},
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use crate::features::telemetry::TelemetryChannel;
use crate::shared::format::{format_bytes, format_freq_mhz, format_percent, format_rate};
use crate::shared::styles::motion::LayoutTier;
use crate::shared::styles::theme::OphanColors;
use crate::shared::ui::render_sparkline;

/// Top 5-column live sparkline telemetry ribbon for the Tasks workspace.
pub fn render_sparkline_ribbon(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let snap = &app.snapshot;
    let mem = &snap.mem_detail;
    let show_spark = tier != LayoutTier::Compact;
    let cols: u16 = if tier == LayoutTier::Compact { 2 } else { 5 };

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

    let gpu_sub = if snap.gpus.is_empty() {
        "No DXGI GPU".to_string()
    } else {
        let base = if snap.total_vram_total > 0 {
            format!(
                "VRAM {} / {}",
                format_bytes(snap.total_vram_used),
                format_bytes(snap.total_vram_total)
            )
        } else {
            snap.gpus[0].name.clone()
        };
        if let Some(t) = snap.gpus.first().and_then(|g| g.temperature_c) {
            format!("{base} · {t:.0}°C")
        } else {
            base
        }
    };

    let ribbon_cell = |id: &'static str,
                       label: &'static str,
                       primary_str: String,
                       sub_str: String,
                       vals: Vec<f32>,
                       fixed_max: Option<f32>,
                       color: gpui_kit::Hsla,
                       channel: TelemetryChannel,
                       border_right: bool| {
        div()
            .id(id)
            .h(px(68.0))
            .px_3()
            .py_2()
            .bg(colors.background)
            .border_color(colors.border)
            .when(border_right, |s| s.border_r_1())
            .when(tier == LayoutTier::Compact, |s| s.border_b_1())
            .cursor_pointer()
            .hover(|s| s.bg(colors.surface.opacity(0.65)))
            .tooltip(move |_, cx| {
                let text = format!("Open {} telemetry", channel.label());
                cx.new(|_| Tooltip::new(text)).into()
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.active_workspace = Workspace::Telemetry;
                this.telemetry_channel = channel;
                cx.notify();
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
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.muted_foreground)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .text_color(colors.foreground)
                                    .child(primary_str),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .truncate()
                            .child(sub_str),
                    ),
            )
            .when(show_spark, |this| {
                this.child(render_sparkline(
                    &vals,
                    fixed_max,
                    color,
                    0.16,
                    px(56.0),
                    px(32.0),
                ))
            })
    };

    let compact = tier == LayoutTier::Compact;
    div()
        .w_full()
        .flex_shrink_0()
        .bg(colors.background)
        .border_b_1()
        .border_color(colors.border)
        .grid()
        .grid_cols(cols)
        .child(ribbon_cell(
            "rib-cpu",
            "CPU",
            format_percent(snap.global_cpu_pct),
            format!(
                "{} · {}T",
                format_freq_mhz(snap.avg_cpu_freq_mhz),
                snap.logical_cores
            ),
            cpu_vals,
            Some(100.0),
            colors.primary,
            TelemetryChannel::Cpu,
            true,
        ))
        .child(ribbon_cell(
            "rib-gpu",
            "GPU",
            format_percent(snap.global_gpu_pct),
            gpu_sub,
            gpu_vals,
            Some(100.0),
            colors.primary,
            TelemetryChannel::Gpu,
            !compact,
        ))
        .child(ribbon_cell(
            "rib-mem",
            "RAM",
            format!("{:.0}%", mem.used_pct()),
            format!(
                "{} / {}",
                format_bytes(mem.used_phys),
                format_bytes(mem.total_phys),
            ),
            mem_vals,
            Some(100.0),
            colors.ram_used,
            TelemetryChannel::Memory,
            true,
        ))
        .child(ribbon_cell(
            "rib-disk",
            "Disk",
            format_rate(snap.total_disk_read_rate + snap.total_disk_write_rate),
            format!(
                "R {} · W {}",
                format_rate(snap.total_disk_read_rate),
                format_rate(snap.total_disk_write_rate)
            ),
            disk_vals,
            None,
            colors.ram_standby,
            TelemetryChannel::Storage,
            !compact,
        ))
        .child(ribbon_cell(
            "rib-net",
            "Net",
            format_rate(snap.total_net_rx_rate + snap.total_net_tx_rate),
            format!(
                "D {} · U {}",
                format_rate(snap.total_net_rx_rate),
                format_rate(snap.total_net_tx_rate)
            ),
            net_vals,
            None,
            colors.ram_free,
            TelemetryChannel::Network,
            compact,
        ))
        .into_any_element()
}
