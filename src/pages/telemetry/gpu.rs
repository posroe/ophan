use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, component::StyledExt as _, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::app::OphanApp;
use crate::components::spec_strip::{SpecCell, render_spec_strip};
use crate::components::telemetry_graph::{
    TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph,
};
use crate::infra::format::{format_bytes, format_percent};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

use super::{hero_metric_color, render_section_band, render_stage_hero};

pub(super) fn render_gpu_stage(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let snap = &app.snapshot;
    if snap.gpus.is_empty() {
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
                    .child("No hardware GPU adapter detected"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child("Windows DXGI did not enumerate an active hardware display adapter for this session"),
            )
            .into_any_element();
    }

    let selected_idx = app.selected_gpu_idx.min(snap.gpus.len() - 1);
    let gpu = &snap.gpus[selected_idx];
    let spec_cols = if tier == LayoutTier::Compact { 2 } else { 4 };
    let engine_cols: u16 = match tier {
        LayoutTier::Wide => 4,
        LayoutTier::Medium => 2,
        LayoutTier::Compact => 1,
    };

    let board_detail = match (gpu.temperature_c, gpu.graphics_clock_mhz, gpu.power_watts) {
        (Some(t), Some(clk), Some(pwr)) => (
            "Thermal & board".to_string(),
            format!("{t:.0} °C · {clk} MHz"),
            Some(format!(
                "Power {pwr:.0} W{}",
                gpu.fan_speed_pct
                    .map(|f| format!(" · Fan {f}%"))
                    .unwrap_or_default()
            )),
            Some(hero_metric_color(t, colors)),
        ),
        (Some(t), Some(clk), None) => (
            "Thermal & clock".to_string(),
            format!("{t:.0} °C · {clk} MHz"),
            gpu.memory_clock_mhz.map(|mc| format!("Mem clock {mc} MHz")),
            Some(hero_metric_color(t, colors)),
        ),
        _ => (
            "Hardware vendor".to_string(),
            gpu.vendor.clone(),
            Some(format!(
                "LUID {:08X}:{:08X}",
                gpu.luid_high, gpu.luid_low
            )),
            None,
        ),
    };

    let gpu_sample_n = app.history.gpu_pct.len();
    let (avg_gpu, peak_gpu) = if gpu_sample_n > 0 {
        let sum: f32 = app.history.gpu_pct.iter().copied().sum();
        let peak = app
            .history
            .gpu_pct
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        (sum / gpu_sample_n as f32, peak)
    } else {
        (gpu.utilization_pct, gpu.utilization_pct)
    };

    let selector_bar = if snap.gpus.len() > 1 {
        Some(
            div()
                .w_full()
                .bg(colors.sidebar)
                .border_b_1()
                .border_color(colors.border)
                .flex()
                .flex_wrap()
                .items_center()
                .children(snap.gpus.iter().enumerate().map(|(i, adapter)| {
                    let active = i == selected_idx;
                    div()
                        .id(("gpu-sel", i))
                        .relative()
                        .px_4()
                        .py_2()
                        .border_r_1()
                        .border_color(colors.border)
                        .cursor_pointer()
                        .text_xs()
                        .when(active, |s| {
                            s.bg(colors.background)
                                .font_semibold()
                                .text_color(colors.foreground)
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
                            s.text_color(colors.muted_foreground)
                                .hover(|h| h.bg(colors.surface.opacity(0.6)).text_color(colors.foreground))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_gpu_idx = i;
                            cx.notify();
                        }))
                        .child(format!("GPU {}: {}", i, adapter.name))
                }))
                .into_any_element(),
        )
    } else {
        None
    };

    let vram_sub = if gpu.dedicated_total_bytes > 0 {
        format!(
            "VRAM {} / {}",
            format_bytes(gpu.dedicated_used_bytes),
            format_bytes(gpu.dedicated_total_bytes)
        )
    } else {
        format!("Shared {}", format_bytes(gpu.shared_used_bytes))
    };

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .when_some(selector_bar, |this, bar| this.child(bar))
        .child(render_stage_hero(
            "Telemetry · GPU",
            gpu.name.clone(),
            Some(format!(
                "{} · LUID {:08X}:{:08X} · {} active engines",
                gpu.vendor,
                gpu.luid_high,
                gpu.luid_low,
                gpu.engines.len()
            )),
            format_percent(gpu.utilization_pct),
            Some(vram_sub),
            hero_metric_color(gpu.utilization_pct, colors),
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "GPU engine utilization & VRAM".into(),
                subtitle: format!("Adapter {} · DirectX PDH & DXGI telemetry", gpu.index),
                primary: TelemetrySeries {
                    label: "GPU".into(),
                    values: app.history.gpu_pct.iter().copied().collect(),
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "VRAM".into(),
                    values: app.history.gpu_vram_pct.iter().copied().collect(),
                    color: colors.secondary_text,
                }),
                fixed_max: Some(100.0),
                threshold_pct: None,
                height: px(220.0),
                header_right: None,
                unit_formatter: format_percent,
            },
            colors,
        ))
        .child(render_spec_strip(
            vec![
                SpecCell {
                    label: "Rolling GPU peak".into(),
                    value: format_percent(peak_gpu),
                    detail: Some(format!(
                        "Avg {} · {} engines",
                        format_percent(avg_gpu),
                        gpu.engines.len()
                    )),
                    accent: Some(hero_metric_color(peak_gpu, colors)),
                },
                SpecCell {
                    label: "Dedicated VRAM".into(),
                    value: if gpu.dedicated_total_bytes > 0 {
                        format!(
                            "{} / {}",
                            format_bytes(gpu.dedicated_used_bytes),
                            format_bytes(gpu.dedicated_total_bytes)
                        )
                    } else {
                        format_bytes(gpu.dedicated_used_bytes)
                    },
                    detail: if gpu.dedicated_total_bytes > 0 {
                        Some(format!("{:.1}% allocated", gpu.vram_used_pct()))
                    } else {
                        Some("Integrated shared pool".into())
                    },
                    accent: Some(hero_metric_color(gpu.vram_used_pct(), colors)),
                },
                SpecCell {
                    label: "Shared GPU memory".into(),
                    value: format!(
                        "{} / {}",
                        format_bytes(gpu.shared_used_bytes),
                        format_bytes(gpu.shared_total_bytes)
                    ),
                    detail: Some("System RAM backing".into()),
                    accent: None,
                },
                SpecCell {
                    label: board_detail.0,
                    value: board_detail.1,
                    detail: board_detail.2,
                    accent: board_detail.3,
                },
            ],
            spec_cols,
            colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(render_section_band(
                    "GPU engines",
                    Some("3D · Copy · Video · Compute".to_string()),
                    colors,
                ))
                .when(gpu.engines.is_empty(), |this| {
                    this.child(
                        div()
                            .px_6()
                            .py_4()
                            .border_b_1()
                            .border_color(colors.border)
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .child("All hardware GPU engines are currently idle"),
                    )
                })
                .when(!gpu.engines.is_empty(), |this| {
                    let mut sorted_engines: Vec<_> = gpu.engines.iter().collect();
                    sorted_engines.sort_by(|a, b| {
                        b.utilization_pct
                            .partial_cmp(&a.utilization_pct)
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| a.name.cmp(&b.name))
                    });
                    let cols_usize = engine_cols as usize;
                    let total = sorted_engines.len();
                    let total_rows = total.max(1).div_ceil(cols_usize);
                    let trailing_fillers = (cols_usize - (total % cols_usize)) % cols_usize;

                    this.child(
                        div()
                            .w_full()
                            .border_b_1()
                            .border_color(colors.border)
                            .grid()
                            .grid_cols(engine_cols)
                            .children(sorted_engines.into_iter().enumerate().map(|(idx, eng)| {
                                let pct = eng.utilization_pct.clamp(0.0, 100.0);
                                let active = pct >= 0.1;
                                let val_color = if active {
                                    hero_metric_color(pct, colors)
                                } else {
                                    colors.muted_foreground
                                };
                                let bar_color = if active {
                                    colors.load_color(pct)
                                } else {
                                    colors.secondary
                                };
                                let col_idx = idx % cols_usize;
                                let row_idx = idx / cols_usize;
                                let is_last_col = col_idx + 1 == cols_usize;
                                let is_last_row = row_idx + 1 >= total_rows;

                                div()
                                    .px_5()
                                    .py_3()
                                    .border_color(colors.border.opacity(0.6))
                                    .when(!is_last_col, |s| s.border_r_1())
                                    .when(!is_last_row, |s| s.border_b_1())
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_medium()
                                                    .text_color(if active {
                                                        colors.foreground
                                                    } else {
                                                        colors.muted_foreground
                                                    })
                                                    .truncate()
                                                    .child(eng.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .when(active, |s| s.font_semibold())
                                                    .text_color(val_color)
                                                    .child(format_percent(pct)),
                                            ),
                                    )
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
                                    )
                            }))
                            .children((0..trailing_fillers).map(|f| {
                                let col_idx = (total % cols_usize) + f;
                                let is_last_col = col_idx + 1 == cols_usize;
                                div()
                                    .border_color(colors.border.opacity(0.6))
                                    .when(!is_last_col, |s| s.border_r_1())
                            })),
                    )
                }),
        )
        .into_any_element()
}
