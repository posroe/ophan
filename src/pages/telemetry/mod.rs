mod cpu;
mod gpu;
mod memory;
mod network;
mod storage;
mod thermals;

use gpui_kit::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _,
    component::{StyledExt as _, scroll::ScrollableElement as _},
    div, prelude::FluentBuilder as _, px,
};

use crate::app::OphanApp;
use crate::components::channel_rail::render_channel_rail;
use crate::pages::TelemetryChannel;
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Workspace 2: Edge-to-edge Cardless Hardware Telemetry Studio.
pub fn render_telemetry(
    app: &OphanApp,
    tier: LayoutTier,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let colors = OphanColors::current(cx);

    let channel_rail = render_channel_rail(app, tier, &colors, cx);
    let stage = if app
        .telemetry_channel
        .is_supported(crate::infra::platform::capabilities())
    {
        match app.telemetry_channel {
            TelemetryChannel::Cpu => cpu::render_cpu_stage(app, tier, &colors),
            TelemetryChannel::Memory => memory::render_memory_stage(app, tier, &colors),
            TelemetryChannel::Gpu => gpu::render_gpu_stage(app, tier, &colors, cx),
            TelemetryChannel::Storage => storage::render_storage_stage(app, tier, &colors),
            TelemetryChannel::Network => network::render_network_stage(app, tier, &colors),
            TelemetryChannel::Thermals => thermals::render_thermals_stage(app, &colors),
        }
    } else {
        crate::pages::render_unsupported(app.telemetry_channel.label(), &colors)
    };

    if tier == LayoutTier::Compact {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .child(channel_rail)
            .child(
                div()
                    .id("telemetry-stage-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(stage),
            )
            .into_any_element()
    } else {
        div()
            .size_full()
            .flex()
            .bg(colors.background)
            .child(channel_rail)
            .child(
                div()
                    .id("telemetry-stage-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scrollbar()
                    .child(stage),
            )
            .into_any_element()
    }
}

/// Shared full-bleed cardless Hero Band with subtle tonal surface separation.
pub(crate) fn render_stage_hero(
    eyebrow: &str,
    title: impl Into<SharedString>,
    subtitle: Option<String>,
    kpi_value: String,
    kpi_sub: Option<String>,
    kpi_color: Hsla,
    colors: &OphanColors,
) -> AnyElement {
    div()
        .w_full()
        .px_6()
        .py_4()
        .bg(colors.surface.opacity(0.26))
        .border_b_1()
        .border_color(colors.border)
        .flex()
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
                        .child(eyebrow.to_string()),
                )
                .child(
                    div()
                        .text_lg()
                        .font_semibold()
                        .text_color(colors.foreground)
                        .truncate()
                        .child(title.into()),
                )
                .when_some(subtitle, |this, sub| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .truncate()
                            .child(sub),
                    )
                }),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.0))
                .child(
                    div()
                        .text_2xl()
                        .font_semibold()
                        .text_color(kpi_color)
                        .child(kpi_value),
                )
                .when_some(kpi_sub, |this, sub| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(colors.secondary_text)
                            .child(sub),
                    )
                }),
        )
        .into_any_element()
}

/// Shared cardless hairline sub-band header used across Telemetry & Lab stages.
pub(crate) fn render_section_band(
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
pub(crate) fn hero_metric_color(pct: f32, colors: &OphanColors) -> Hsla {
    if pct >= 85.0 {
        colors.destructive
    } else if pct >= 65.0 {
        colors.primary
    } else {
        colors.foreground
    }
}
