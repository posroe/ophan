use gpui_kit::{
    AnyElement, IntoElement, ParentElement as _, Styled as _, component::StyledExt as _, div,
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

pub(super) fn render_memory_stage(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
) -> AnyElement {
    let mem = &app.snapshot.mem_detail;
    let total = mem.total_phys.max(1) as f64;
    let standby = mem.system_cache.min(mem.avail_phys);
    let pure_free = mem.avail_phys.saturating_sub(standby);

    let used_ratio = (mem.used_phys as f64 / total).clamp(0.0, 1.0) as f32;
    let standby_ratio = (standby as f64 / total).clamp(0.0, 1.0) as f32;
    let free_ratio = (pure_free as f64 / total).clamp(0.0, 1.0) as f32;
    let commit_pct = if mem.commit_limit > 0 {
        (mem.commit_total as f64 / mem.commit_limit as f64 * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    };
    let commit_ratio = (commit_pct / 100.0).clamp(0.0, 1.0);
    let spec_cols = if tier == LayoutTier::Compact { 2 } else { 4 };
    let bar_cols = if tier == LayoutTier::Compact { 1 } else { 2 };
    let pool_cols: u16 = match tier {
        LayoutTier::Wide => 3,
        LayoutTier::Medium => 2,
        LayoutTier::Compact => 1,
    };

    let pool_items = [
        ("Kernel total", format_bytes(mem.kernel_total)),
        ("Paged pool", format_bytes(mem.kernel_paged)),
        ("Non-paged pool", format_bytes(mem.kernel_nonpaged)),
        (
            "Commit headroom",
            format_bytes(mem.commit_limit.saturating_sub(mem.commit_total)),
        ),
        ("System handles", format!("{}", mem.handle_count)),
        ("OS threads", format!("{}", mem.thread_count)),
    ];
    let pool_cols_usize = pool_cols as usize;
    let pool_total = pool_items.len();
    let pool_rows = pool_total.div_ceil(pool_cols_usize);

    div()
        .w_full()
        .min_h_full()
        .flex()
        .flex_col()
        .child(render_stage_hero(
            "Telemetry · Memory",
            format!("{} Physical RAM", format_bytes(mem.total_phys)),
            Some(format!(
                "{} in use · {} standby · {} free",
                format_bytes(mem.used_phys),
                format_bytes(standby),
                format_bytes(pure_free)
            )),
            format!("{:.1}%", mem.used_pct()),
            Some(format!(
                "{} / {}",
                format_bytes(mem.used_phys),
                format_bytes(mem.total_phys)
            )),
            hero_metric_color(mem.used_pct(), colors),
            colors,
        ))
        .child(render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Physical memory and standby cache".into(),
                subtitle: "Working sets vs standby list allocation".into(),
                primary: TelemetrySeries {
                    label: "In use".into(),
                    values: app.history.mem_used_pct.iter().copied().collect(),
                    color: colors.ram_used,
                },
                secondary: Some(TelemetrySeries {
                    label: "Standby".into(),
                    values: app.history.mem_standby_pct.iter().copied().collect(),
                    color: colors.secondary_text,
                }),
                fixed_max: Some(100.0),
                threshold_pct: if app.auto_opt.enabled {
                    Some(100.0 - app.auto_opt.free_ram_threshold_pct)
                } else {
                    None
                },
                height: px(220.0),
                header_right: None,
                unit_formatter: format_percent,
            },
            colors,
        ))
        .child(render_spec_strip(
            vec![
                SpecCell {
                    label: "In use".into(),
                    value: format_bytes(mem.used_phys),
                    detail: Some(format!("{:.1}% of physical RAM", mem.used_pct())),
                    accent: Some(hero_metric_color(mem.used_pct(), colors)),
                },
                SpecCell {
                    label: "Standby cache".into(),
                    value: format_bytes(standby),
                    detail: Some(format!("Available {}", format_bytes(mem.avail_phys))),
                    accent: None,
                },
                SpecCell {
                    label: "Pure free".into(),
                    value: format_bytes(pure_free),
                    detail: Some(format!(
                        "{:.1}% immediately free",
                        pure_free as f64 / total * 100.0
                    )),
                    accent: None,
                },
                SpecCell {
                    label: "Committed charge".into(),
                    value: format_bytes(mem.commit_total),
                    detail: Some(format!("Limit {}", format_bytes(mem.commit_limit))),
                    accent: Some(hero_metric_color(commit_pct, colors)),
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
                    "Memory map & OS pools",
                    None,
                    colors,
                ))
                .child(
                    div()
                        .w_full()
                        .border_b_1()
                        .border_color(colors.border)
                        .grid()
                        .grid_cols(bar_cols)
                        .child(
                            div()
                                .px_6()
                                .py_4()
                                .border_color(colors.border.opacity(0.6))
                                .when(bar_cols == 2, |s| s.border_r_1())
                                .when(bar_cols == 1, |s| s.border_b_1())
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
                                                .text_color(colors.muted_foreground)
                                                .child("Physical RAM allocation"),
                                        )
                                        .child(
                                            div()
                                                .text_color(colors.secondary_text)
                                                .child(format!(
                                                    "{} / {}",
                                                    format_bytes(mem.used_phys),
                                                    format_bytes(mem.total_phys)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(colors.secondary)
                                        .overflow_hidden()
                                        .flex()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(used_ratio))
                                                .bg(colors.ram_used),
                                        )
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(standby_ratio))
                                                .bg(colors.ram_standby),
                                        )
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(free_ratio))
                                                .bg(colors.ram_free),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_4()
                                        .text_xs()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .w(px(8.0))
                                                        .h(px(8.0))
                                                        .rounded(px(2.0))
                                                        .bg(colors.ram_used),
                                                )
                                                .child(div().text_color(colors.foreground).child(
                                                    format!(
                                                        "In use {:.0}%",
                                                        used_ratio * 100.0
                                                    ),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .w(px(8.0))
                                                        .h(px(8.0))
                                                        .rounded(px(2.0))
                                                        .bg(colors.ram_standby),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(colors.secondary_text)
                                                        .child(format!(
                                                            "Standby {:.0}%",
                                                            standby_ratio * 100.0
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .w(px(8.0))
                                                        .h(px(8.0))
                                                        .rounded(px(2.0))
                                                        .bg(colors.ram_free),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(colors.secondary_text)
                                                        .child(format!(
                                                            "Free {:.0}%",
                                                            free_ratio * 100.0
                                                        )),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px_6()
                                .py_4()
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
                                                .text_color(colors.muted_foreground)
                                                .child("Commit utilization"),
                                        )
                                        .child(
                                            div()
                                                .text_color(colors.secondary_text)
                                                .child(format!(
                                                    "{commit_pct:.1}% of {}",
                                                    format_bytes(mem.commit_limit)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(6.0))
                                        .rounded(px(3.0))
                                        .bg(colors.secondary)
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(commit_ratio))
                                                .bg(colors.primary),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(format!("Committed {}", format_bytes(mem.commit_total)))
                                        .child(format!(
                                            "Headroom {}",
                                            format_bytes(mem.commit_limit.saturating_sub(mem.commit_total))
                                        )),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .border_b_1()
                        .border_color(colors.border)
                        .grid()
                        .grid_cols(pool_cols)
                        .children(pool_items.into_iter().enumerate().map(|(idx, (label, val))| {
                            let col_idx = idx % pool_cols_usize;
                            let row_idx = idx / pool_cols_usize;
                            let is_last_col = col_idx + 1 == pool_cols_usize;
                            let is_last_row = row_idx + 1 >= pool_rows;

                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_6()
                                .py_3()
                                .border_color(colors.border.opacity(0.6))
                                .when(!is_last_col, |s| s.border_r_1())
                                .when(!is_last_row, |s| s.border_b_1())
                                .text_xs()
                                .child(div().text_color(colors.muted_foreground).child(label))
                                .child(
                                    div()
                                        .font_medium()
                                        .text_color(colors.foreground)
                                        .child(val),
                                )
                        })),
                ),
        )
        .into_any_element()
}
