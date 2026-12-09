use gpui_kit::{
    AnyElement, Bounds, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, Styled as _,
    canvas, component::StyledExt as _, div, point, prelude::FluentBuilder as _, px,
};

use crate::shared::styles::theme::OphanColors;

#[derive(Clone)]
pub struct TelemetrySeries {
    pub label: String,
    pub values: Vec<f32>,
    pub color: Hsla,
}

pub struct TelemetryGraphConfig {
    pub title: String,
    pub subtitle: String,
    pub primary: TelemetrySeries,
    pub secondary: Option<TelemetrySeries>,
    pub fixed_max: Option<f32>,
    pub threshold_pct: Option<f32>,
    pub height: Pixels,
    pub header_right: Option<AnyElement>,
    pub unit_formatter: fn(f32) -> String,
}

pub fn render_telemetry_graph(cfg: TelemetryGraphConfig, colors: &OphanColors) -> AnyElement {
    let max_data = cfg
        .primary
        .values
        .iter()
        .chain(cfg.secondary.iter().flat_map(|s| s.values.iter()))
        .copied()
        .fold(0.0f32, f32::max);

    let y_max = cfg.fixed_max.unwrap_or_else(|| (max_data * 1.2).max(1.0));
    let y_mid = y_max * 0.5;

    let primary_vals = cfg.primary.values.clone();
    let primary_color = cfg.primary.color;
    let secondary_vals = cfg.secondary.as_ref().map(|s| s.values.clone());
    let secondary_color = cfg.secondary.as_ref().map(|s| s.color);
    let threshold = cfg.threshold_pct;
    let grid_color = colors.border;
    let warn_color = colors.ram_standby;

    let current_primary = cfg.primary.values.last().copied().unwrap_or(0.0);
    let sample_count = cfg.primary.values.len();
    let (avg_primary, peak_primary) = if sample_count > 0 {
        let sum: f32 = cfg.primary.values.iter().copied().sum();
        let peak = cfg
            .primary
            .values
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        (sum / sample_count as f32, peak)
    } else {
        (0.0, 0.0)
    };
    let current_primary_str = (cfg.unit_formatter)(current_primary);
    let avg_primary_str = (cfg.unit_formatter)(avg_primary);
    let peak_primary_str = (cfg.unit_formatter)(peak_primary);
    let threshold_label = cfg
        .threshold_pct
        .map(|th| format!("Trigger {}", (cfg.unit_formatter)(th)));
    let is_empty_series = primary_vals.len() < 2;
    let current_secondary_str = cfg.secondary.as_ref().map(|s| {
        format!(
            "{} {}",
            s.label,
            (cfg.unit_formatter)(s.values.last().copied().unwrap_or(0.0))
        )
    });
    let primary_label = cfg.primary.label.clone();

    let y_top_label = (cfg.unit_formatter)(y_max);
    let y_mid_label = (cfg.unit_formatter)(y_mid);
    let y_zero_label = (cfg.unit_formatter)(0.0);

    div()
        .w_full()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(colors.border)
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(colors.foreground)
                                .child(cfg.title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(cfg.subtitle),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .bg(colors.surface.opacity(0.65))
                                        .border_1()
                                        .border_color(colors.border.opacity(0.55))
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .w(px(6.0))
                                                .h(px(6.0))
                                                .rounded(px(99.0))
                                                .bg(primary_color),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(colors.foreground)
                                                .child(format!(
                                                    "{primary_label} {current_primary_str}"
                                                )),
                                        ),
                                )
                                .when_some(current_secondary_str, |this, sec_text| {
                                    let sec_c = secondary_color.unwrap_or(primary_color);
                                    this.child(
                                        div()
                                            .px_2()
                                            .py(px(3.0))
                                            .rounded(px(4.0))
                                            .bg(colors.surface.opacity(0.65))
                                            .border_1()
                                            .border_color(colors.border.opacity(0.55))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .rounded(px(99.0))
                                                    .bg(sec_c),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(colors.secondary_text)
                                                    .child(sec_text),
                                            ),
                                    )
                                }),
                        )
                        .when_some(cfg.header_right, |this, slot| this.child(slot)),
                ),
        )
        .child(
            div()
                .w_full()
                .h(cfg.height)
                .flex()
                .gap_2()
                .child(
                    div()
                        .w(px(68.0))
                        .h_full()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .py_1()
                        .text_right()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(y_top_label)
                        .child(y_mid_label)
                        .child(y_zero_label),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .bg(colors.surface.opacity(0.24))
                        .border_t_1()
                        .border_b_1()
                        .border_color(colors.border.opacity(0.65))
                        .overflow_hidden()
                        .child(if is_empty_series {
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .text_color(colors.muted_foreground)
                                .child("Collecting telemetry samples...")
                                .into_any_element()
                        } else {
                            canvas(
                                move |bounds: Bounds<Pixels>, _, _| bounds,
                                move |_bounds, bounds: Bounds<Pixels>, window, _| {
                                    let w = bounds.size.width.as_f32();
                                    let h = bounds.size.height.as_f32();
                                    if w <= 2.0 || h <= 2.0 {
                                        return;
                                    }
                                    let left = bounds.left().as_f32();
                                    let top = bounds.top().as_f32();
                                    let bottom = bounds.bottom().as_f32();

                                    for step in 1..4 {
                                        let y = top + h * (step as f32 / 4.0);
                                        let mut g = PathBuilder::stroke(px(1.0));
                                        g.move_to(point(px(left), px(y)));
                                        g.line_to(point(px(left + w), px(y)));
                                        if let Ok(path) = g.build() {
                                            window.paint_path(path, grid_color.opacity(0.30));
                                        }
                                    }

                                    if let Some(th) = threshold {
                                        let norm = (th / y_max).clamp(0.0, 1.0);
                                        let y = bottom - norm * (h - 4.0) - 2.0;
                                        let mut t = PathBuilder::stroke(px(1.5));
                                        t.move_to(point(px(left), px(y)));
                                        t.line_to(point(px(left + w), px(y)));
                                        if let Ok(path) = t.build() {
                                            window.paint_path(path, warn_color.opacity(0.8));
                                        }
                                    }

                                    let mut draw_series =
                                        |vals: &[f32],
                                         color: Hsla,
                                         fill_alpha: f32,
                                         draw_dot: bool| {
                                            if vals.len() < 2 {
                                                return;
                                            }
                                            let n = vals.len();
                                            let dx = w / (n - 1).max(1) as f32;

                                            let pt_at = |i: usize, v: f32| {
                                                let norm = (v / y_max).clamp(0.0, 1.0);
                                                let x = left + i as f32 * dx;
                                                let y = bottom - norm * (h - 8.0) - 4.0;
                                                point(px(x), px(y))
                                            };

                                            if fill_alpha > 0.0 {
                                                let mut fill = PathBuilder::fill();
                                                fill.move_to(point(px(left), px(bottom)));
                                                for (i, &v) in vals.iter().enumerate() {
                                                    fill.line_to(pt_at(i, v));
                                                }
                                                fill.line_to(point(
                                                    px(left + (n - 1) as f32 * dx),
                                                    px(bottom),
                                                ));
                                                fill.close();
                                                if let Ok(path) = fill.build() {
                                                    window.paint_path(
                                                        path,
                                                        color.opacity(fill_alpha),
                                                    );
                                                }
                                            }

                                            let mut stroke = PathBuilder::stroke(px(2.0));
                                            for (i, &v) in vals.iter().enumerate() {
                                                let p = pt_at(i, v);
                                                if i == 0 {
                                                    stroke.move_to(p);
                                                } else {
                                                    stroke.line_to(p);
                                                }
                                            }
                                            if let Ok(path) = stroke.build() {
                                                window.paint_path(path, color);
                                            }

                                            if draw_dot {
                                                let last = pt_at(n - 1, vals[n - 1]);
                                                let lx = last.x.as_f32();
                                                let ly = last.y.as_f32();
                                                let r = 3.0;
                                                let mut dot = PathBuilder::fill();
                                                dot.move_to(point(px(lx), px(ly - r)));
                                                dot.line_to(point(px(lx + r), px(ly)));
                                                dot.line_to(point(px(lx), px(ly + r)));
                                                dot.line_to(point(px(lx - r), px(ly)));
                                                dot.close();
                                                if let Ok(path) = dot.build() {
                                                    window.paint_path(path, color);
                                                }
                                            }
                                        };

                                    if let (Some(sec), Some(sec_color)) =
                                        (&secondary_vals, secondary_color)
                                    {
                                        draw_series(sec, sec_color, 0.08, false);
                                    }
                                    draw_series(&primary_vals, primary_color, 0.14, true);
                                },
                            )
                            .size_full()
                            .into_any_element()
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .pt_1()
                .text_xs()
                .text_color(colors.muted_foreground)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(format!("Window: {sample_count} samples"))
                        .when_some(threshold_label, |this, th_text| {
                            this.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(10.0)).h(px(2.0)).bg(warn_color))
                                    .child(div().text_color(colors.ram_standby).child(th_text)),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(format!("Avg {avg_primary_str}"))
                        .child(
                            div()
                                .text_color(colors.secondary_text)
                                .child(format!("Peak {peak_primary_str}")),
                        ),
                ),
        )
        .into_any_element()
}
