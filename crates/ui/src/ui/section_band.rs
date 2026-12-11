//! Cardless hairline sub-band header and KPI color ramp shared across workspaces.

use gpui_kit::{
    AnyElement, Hsla, IntoElement as _, ParentElement as _, Styled as _, component::StyledExt as _,
    div, prelude::FluentBuilder as _, px,
};

use crate::styles::theme::OphanColors;

/// Shared cardless hairline sub-band header used across Telemetry & Lab stages.
pub fn render_section_band(
    title: &'static str,
    right_meta: Option<String>,
    colors: &OphanColors,
) -> AnyElement {
    div()
        .w_full()
        .px_6()
        .py(px(10.0))
        .bg(colors.surface.opacity(0.45))
        .border_b_1()
        .border_color(colors.border)
        .flex()
        .items_center()
        .justify_between()
        .text_xs()
        .child(
            div()
                .font_semibold()
                .text_color(colors.muted_foreground)
                .child(title),
        )
        .when_some(right_meta, |this, meta| {
            this.child(div().text_color(colors.muted_foreground).child(meta))
        })
        .into_any_element()
}

/// Calm neutral KPI color on idle/normal loads; amber on elevated and red on critical.
pub fn pick_metric_color(pct: f32, colors: &OphanColors) -> Hsla {
    if pct >= 85.0 {
        colors.destructive
    } else if pct >= 65.0 {
        colors.primary
    } else {
        colors.foreground
    }
}
