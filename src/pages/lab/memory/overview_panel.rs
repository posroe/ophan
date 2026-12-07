use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    assets::IconName,
    component::{
        Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        scroll::ScrollableElement as _,
    },
    div,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::app::OphanApp;
use crate::infra::app_icon::render_process_icon;
use crate::infra::format::{format_bytes, format_signed_bytes};
use crate::infra::memory_optimizer::OptimizeTrigger;
use crate::pages::Workspace;
use crate::pages::telemetry::{hero_metric_color, render_section_band};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

pub(super) fn render_memory_console_band(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let mem = &app.snapshot.mem_detail;
    let total = mem.total_phys.max(1) as f64;
    let standby = mem.system_cache.min(mem.avail_phys);
    let pure_free = mem.avail_phys.saturating_sub(standby);

    let used_ratio = (mem.used_phys as f64 / total).clamp(0.0, 1.0) as f32;
    let standby_ratio = (standby as f64 / total).clamp(0.0, 1.0) as f32;
    let free_ratio = (pure_free as f64 / total).clamp(0.0, 1.0) as f32;

    let used_pct = (mem.used_phys as f64 / total * 100.0).clamp(0.0, 100.0);
    let standby_pct = (standby as f64 / total * 100.0).clamp(0.0, 100.0);
    let free_pct = (pure_free as f64 / total * 100.0).clamp(0.0, 100.0);
    let trigger_pos = ((100.0 - app.auto_opt.free_ram_threshold_pct) / 100.0).clamp(0.0, 1.0);

    let legend_item = |label: &'static str, bytes: u64, pct: f64, swatch: gpui_kit::Hsla| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(8.0)).h(px(8.0)).rounded(px(2.0)).bg(swatch))
            .child(div().text_color(colors.muted_foreground).child(label))
            .child(
                div()
                    .font_medium()
                    .text_color(colors.foreground)
                    .child(format!("{} ({pct:.0}%)", format_bytes(bytes))),
            )
    };

    div()
        .w_full()
        .px_6()
        .py_4()
        .bg(colors.surface.opacity(0.24))
        .border_b_1()
        .border_color(colors.border)
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(colors.muted_foreground)
                                .child("Physical RAM"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_baseline()
                                .gap_3()
                                .child(
                                    div()
                                        .text_2xl()
                                        .font_semibold()
                                        .text_color(hero_metric_color(mem.used_pct(), colors))
                                        .child(format!("{:.1}%", mem.used_pct())),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(colors.secondary_text)
                                        .child(format!(
                                            "{} / {}",
                                            format_bytes(mem.used_phys),
                                            format_bytes(mem.total_phys)
                                        )),
                                )
                                .when(app.session_freed_bytes > 0, |this| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(colors.ram_free)
                                            .child(format!(
                                                "· Session freed {}",
                                                format_signed_bytes(app.session_freed_bytes)
                                            )),
                                    )
                                }),
                        ),
                )
                .child(
                    div().flex_shrink_0().child(
                        Button::new("lab-reclaim-now")
                            .small()
                            .primary()
                            .loading(app.is_optimizing)
                            .icon(IconName::Zap)
                            .label(if app.is_optimizing {
                                "Reclaiming..."
                            } else {
                                "Reclaim memory"
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.trigger_optimize(OptimizeTrigger::Manual, window, cx);
                            })),
                    ),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(8.0))
                .rounded(px(3.0))
                .bg(colors.secondary)
                .relative()
                .overflow_hidden()
                .flex()
                .child(div().h_full().w(relative(used_ratio)).bg(colors.ram_used))
                .child(
                    div()
                        .h_full()
                        .w(relative(standby_ratio))
                        .bg(colors.ram_standby),
                )
                .child(div().h_full().w(relative(free_ratio)).bg(colors.ram_free))
                .when(app.auto_opt.enabled, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(trigger_pos))
                            .w(px(2.0))
                            .bg(colors.foreground),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .text_xs()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .child(legend_item("In use", mem.used_phys, used_pct, colors.ram_used))
                        .child(legend_item("Standby", standby, standby_pct, colors.ram_standby))
                        .child(legend_item("Pure free", pure_free, free_pct, colors.ram_free)),
                )
                .when(tier != LayoutTier::Compact, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_color(colors.muted_foreground)
                            .when_some(app.last_opt_report.as_ref(), |this, rep| {
                                this.child(
                                    div()
                                        .text_color(colors.ram_free)
                                        .child(format!(
                                            "Last run {} ({} trimmed)",
                                            format_signed_bytes(rep.freed_bytes),
                                            rep.trimmed_processes
                                        )),
                                )
                                .child("·")
                            })
                            .child(format!(
                                "Commit {} / {}",
                                format_bytes(mem.commit_total),
                                format_bytes(mem.commit_limit)
                            )),
                    )
                }),
        )
        .into_any_element()
}

pub(super) fn render_top_consumers_rail(
    app: &OphanApp,
    scroll_rows: bool,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let top_ram = app.cached_top_ram.clone();
    let ram_len = top_ram.len();
    let total_phys = app.snapshot.mem_detail.total_phys.max(1) as f64;

    let rows_list = div()
        .w_full()
        .flex()
        .flex_col()
        .when(top_ram.is_empty(), |this| {
            this.child(
                div()
                    .px_5()
                    .py_6()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("Waiting for process memory snapshot..."),
            )
        })
        .children(top_ram.into_iter().map(|proc| {
            let pid = proc.pid;
            let mem_ratio = (proc.memory_bytes as f64 / total_phys).clamp(0.0, 1.0) as f32;

            div()
                .id(("lab-consumer-row", pid))
                .px_5()
                .py_3()
                .border_b_1()
                .border_color(colors.border.opacity(0.6))
                .cursor_pointer()
                .hover(|s| s.bg(colors.row_hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_process(pid, window, cx);
                    this.active_workspace = Workspace::Tasks;
                    cx.notify();
                }))
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .child(render_process_icon(
                            proc.icon.clone(),
                            &proc.name,
                            20.0,
                            colors,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(colors.foreground)
                                        .truncate()
                                        .child(proc.name),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(format!(
                                            "PID {pid} · {}",
                                            format_bytes(proc.memory_bytes)
                                        )),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(2.0))
                                        .bg(colors.secondary)
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(mem_ratio))
                                                .bg(colors.ram_used),
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new(("lab-trim-proc", pid))
                                .small()
                                .secondary()
                                .outline()
                                .label("Trim")
                                .tooltip(format!("Trim working set for PID {pid}"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.trim_process_ws(pid, window, cx);
                                })),
                        ),
                )
        }));

    let body = if scroll_rows {
        div()
            .id("memory-lab-rail-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(rows_list)
            .into_any_element()
    } else {
        rows_list.into_any_element()
    };

    div()
        .w_full()
        .when(scroll_rows, |this| this.h_full())
        .flex()
        .flex_col()
        .child(render_section_band(
            "Top memory consumers",
            (ram_len > 0).then(|| format!("Top {ram_len}")),
            colors,
        ))
        .child(body)
        .into_any_element()
}
