mod controls_panel;
mod overview_panel;

use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    component::{ActiveTheme as _, StyledExt as _, scroll::ScrollableElement as _},
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::features::memory::MemoryLabTab;
use crate::shared::styles::motion::LayoutTier;
use crate::shared::styles::theme::OphanColors;

/// Lab · Memory section: Full-width Cardless Precision Memory Console.
pub(crate) fn render_memory_stage(
    app: &OphanApp,
    tier: LayoutTier,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let colors = OphanColors::current(cx);
    let mono_font = cx.theme().mono_font_family.clone();
    let compact = tier == LayoutTier::Compact;
    let wide = tier == LayoutTier::Wide;
    let is_elevated = app.snapshot.mem_detail.is_elevated;

    let opts = &app.opt_options;
    let active_stages = [
        opts.trim_working_sets,
        opts.purge_standby_list,
        opts.flush_modified_list,
        opts.clear_system_file_cache,
        opts.combine_memory_lists,
        opts.defragment_memory,
    ]
    .into_iter()
    .filter(|&on| on)
    .count();

    let console_band = overview_panel::render_memory_console_band(app, tier, &colors, cx);

    let sub_tab_bar =
        div()
            .w_full()
            .flex_shrink_0()
            .bg(colors.surface.opacity(0.4))
            .border_b_1()
            .border_color(colors.border)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .child(div().flex().flex_wrap().items_center().children(
                MemoryLabTab::ALL.into_iter().map(|tab| {
                    let active = app.memory_lab_tab == tab;
                    let label = match tab {
                        MemoryLabTab::Stages => format!("Stages ({active_stages}/6)"),
                        MemoryLabTab::Automation => "Automation".to_string(),
                        MemoryLabTab::Exclusions => {
                            format!("Exclusions ({})", opts.excluded_processes.len())
                        }
                        MemoryLabTab::History => format!("History ({})", app.opt_history.len()),
                    };
                    let show_armed_dot = tab == MemoryLabTab::Automation && app.auto_opt.enabled;

                    div()
                        .id(("memlab-tab", tab as usize))
                        .relative()
                        .px_6()
                        .py(px(10.0))
                        .border_r_1()
                        .border_color(colors.border)
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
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
                            s.text_color(colors.muted_foreground).hover(|h| {
                                h.bg(colors.surface.opacity(0.6))
                                    .text_color(colors.foreground)
                            })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.memory_lab_tab = tab;
                            cx.notify();
                        }))
                        .when(show_armed_dot, |s| {
                            s.child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded(px(99.0))
                                    .bg(colors.ram_free),
                            )
                        })
                        .child(label)
                }),
            ))
            .when(!compact, |this| {
                this.child(
                    div()
                        .px_6()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(if is_elevated {
                            "All 6 stages available"
                        } else {
                            "Admin stages require elevated session"
                        }),
                )
            });

    let tab_body = controls_panel::render_tab_body(app, mono_font, &colors, cx);
    let consumers_rail = overview_panel::render_top_consumers_rail(app, wide, &colors, cx);

    let workspace_body = if wide {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .child(
                div()
                    .id("memory-lab-main-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scrollbar()
                    .child(tab_body),
            )
            .child(
                div()
                    .w(px(340.0))
                    .h_full()
                    .flex_shrink_0()
                    .border_l_1()
                    .border_color(colors.border)
                    .child(consumers_rail),
            )
            .into_any_element()
    } else {
        div()
            .id("memory-lab-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .border_b_1()
                    .border_color(colors.border)
                    .child(tab_body),
            )
            .child(consumers_rail)
            .into_any_element()
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.background)
        .child(console_band)
        .child(sub_tab_bar)
        .child(workspace_body)
        .into_any_element()
}
