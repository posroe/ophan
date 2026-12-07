use gpui_kit::{AnyElement, IntoElement, ParentElement as _, Styled as _, div, px};

use crate::app::OphanApp;
use crate::components::core_grid::render_core_grid;
use crate::components::spec_strip::{SpecCell, render_spec_strip};
use crate::components::telemetry_graph::{
    TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph,
};
use crate::infra::format::{format_freq_mhz, format_percent, format_uptime};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

use super::{hero_metric_color, render_section_band, render_stage_hero};

pub(super) fn render_cpu_stage(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
) -> AnyElement {
    let snap = &app.snapshot;
    let mem = &snap.mem_detail;
    let cols = if tier == LayoutTier::Compact { 2 } else { 4 };
    let sample_n = app.history.cpu_pct.len();
    let (avg_cpu, peak_cpu) = if sample_n > 0 {
        let sum: f32 = app.history.cpu_pct.iter().copied().sum();
        let peak = app
            .history
            .cpu_pct
            .iter()
            .copied()
            .fold(0.0f32, f32::max);
        (sum / sample_n as f32, peak)
    } else {
        (snap.global_cpu_pct, snap.global_cpu_pct)
    };

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(render_stage_hero(
            "Telemetry · CPU",
            snap.cpu_brand.clone(),
            Some(format!(
                "{} physical cores · {} logical processors",
                snap.physical_cores, snap.logical_cores
            )),
            format_percent(snap.global_cpu_pct),
            Some(format!(
                "{} · {} threads",
                format_freq_mhz(snap.avg_cpu_freq_mhz),
                mem.thread_count
            )),
            hero_metric_color(snap.global_cpu_pct, colors),
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Utilization waveform".into(),
                subtitle: "90-sample rolling capture across all logical cores".into(),
                primary: TelemetrySeries {
                    label: "Total".into(),
                    values: app.history.cpu_pct.iter().copied().collect(),
                    color: colors.primary,
                },
                secondary: None,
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
                    label: "Rolling average".into(),
                    value: format_percent(avg_cpu),
                    detail: Some(format!("Peak {} ({sample_n} samples)", format_percent(peak_cpu))),
                    accent: Some(hero_metric_color(peak_cpu, colors)),
                },
                SpecCell {
                    label: "Average frequency".into(),
                    value: format_freq_mhz(snap.avg_cpu_freq_mhz),
                    detail: Some(format!("{} physical cores", snap.physical_cores)),
                    accent: None,
                },
                SpecCell {
                    label: "Tasks & threads".into(),
                    value: format!("{} / {}", snap.processes.len(), mem.thread_count),
                    detail: Some(format!("{} handles", mem.handle_count)),
                    accent: None,
                },
                SpecCell {
                    label: "System uptime".into(),
                    value: format_uptime(snap.uptime_secs),
                    detail: Some(snap.os_version.clone()),
                    accent: None,
                },
            ],
            cols,
            colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(render_section_band(
                    "Logical processor equalizer",
                    Some(format!("{} logical cores", snap.cores.len())),
                    colors,
                ))
                .child(render_core_grid(&snap.cores, colors, true)),
        )
        .into_any_element()
}
