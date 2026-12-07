use gpui_kit::{
    AnyElement, Bounds, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, Styled as _,
    canvas, div, point, px,
};

/// Compact inline telemetry sparkline using GPUI canvas vector paths.
pub fn render_sparkline(
    values: &[f32],
    fixed_max: Option<f32>,
    color: Hsla,
    fill_alpha: f32,
    width: Pixels,
    height: Pixels,
) -> AnyElement {
    div()
        .w(width)
        .h(height)
        .flex_shrink_0()
        .child(sparkline_canvas(values, fixed_max, color, fill_alpha))
        .into_any_element()
}

fn sparkline_canvas(
    values: &[f32],
    fixed_max: Option<f32>,
    color: Hsla,
    fill_alpha: f32,
) -> AnyElement {
    let vals: Vec<f32> = if values.len() > 36 {
        const BUCKETS: usize = 36;
        let n = values.len();
        (0..BUCKETS)
            .map(|b| {
                let start = b * n / BUCKETS;
                let end = ((b + 1) * n / BUCKETS).max(start + 1).min(n);
                values[start..end].iter().copied().fold(0.0f32, f32::max)
            })
            .collect()
    } else {
        values.to_vec()
    };
    let max_val = vals.iter().copied().fold(0.0f32, f32::max);
    let y_max = fixed_max.unwrap_or_else(|| (max_val * 1.15).max(1.0));

    canvas(
        move |bounds: Bounds<Pixels>, _, _| bounds,
        move |_bounds, bounds: Bounds<Pixels>, window, _| {
            let w = bounds.size.width.as_f32();
            let h = bounds.size.height.as_f32();
            if w <= 2.0 || h <= 2.0 {
                return;
            }
            let left = bounds.left().as_f32();
            let bottom = bounds.bottom().as_f32();

            if vals.len() < 2 {
                let y = bottom - 3.0;
                let mut base = PathBuilder::stroke(px(1.0));
                base.move_to(point(px(left), px(y)));
                base.line_to(point(px(left + w), px(y)));
                if let Ok(path) = base.build() {
                    window.paint_path(path, color.opacity(0.35));
                }
                return;
            }

            let n = vals.len();
            let dx = w / (n - 1).max(1) as f32;
            let pt_at = |i: usize, v: f32| {
                let norm = (v / y_max).clamp(0.0, 1.0);
                let x = left + i as f32 * dx;
                let y = bottom - norm * (h - 6.0) - 3.0;
                point(px(x), px(y))
            };

            if fill_alpha > 0.0 {
                let mut fill = PathBuilder::fill();
                fill.move_to(point(px(left), px(bottom)));
                for (i, &v) in vals.iter().enumerate() {
                    fill.line_to(pt_at(i, v));
                }
                fill.line_to(point(px(left + (n - 1) as f32 * dx), px(bottom)));
                fill.close();
                if let Ok(path) = fill.build() {
                    window.paint_path(path, color.opacity(fill_alpha));
                }
            }

            let mut stroke = PathBuilder::stroke(px(1.5));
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

            let last = pt_at(n - 1, vals[n - 1]);
            let lx = last.x.as_f32();
            let ly = last.y.as_f32();
            let r = 2.5;
            let mut dot = PathBuilder::fill();
            dot.move_to(point(px(lx), px(ly - r)));
            dot.line_to(point(px(lx + r), px(ly)));
            dot.line_to(point(px(lx), px(ly + r)));
            dot.line_to(point(px(lx - r), px(ly)));
            dot.close();
            if let Ok(path) = dot.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
    .into_any_element()
}
