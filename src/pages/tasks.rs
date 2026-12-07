use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _,
    component::ActiveTheme as _, div, prelude::FluentBuilder as _,
};

use crate::app::OphanApp;
use crate::components::{
    process_dock::render_process_dock, process_table::render_process_table,
    sparkline_ribbon::render_sparkline_ribbon,
};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Workspace 1: Split-Pane Live Task Workbench.
/// Left column stacks the 68px sparkline ribbon, toolbar, and sortable virtualized process matrix;
/// Right aside spans full workspace height (Process Inspector when selected, System Pulse otherwise).
pub fn render_tasks(app: &OphanApp, tier: LayoutTier, cx: &mut Context<OphanApp>) -> AnyElement {
    let colors = OphanColors::current(cx);
    let mono_font = cx.theme().mono_font_family.clone();
    let show_right_dock = tier == LayoutTier::Wide;

    let selected_proc = app
        .selected_pid
        .and_then(|pid| app.snapshot.processes.iter().find(|p| p.pid == pid))
        .cloned();

    let ribbon = render_sparkline_ribbon(app, tier, &colors, cx);
    let process_table =
        render_process_table(app, selected_proc.as_ref(), tier, &colors, cx);

    let left_matrix = div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .flex()
        .flex_col()
        .bg(colors.background)
        .child(ribbon)
        .child(process_table);

    div()
        .size_full()
        .flex()
        .child(left_matrix)
        .when(show_right_dock, |this| {
            this.when_some(selected_proc.as_ref(), |this, proc| {
                this.child(render_process_dock(app, proc, mono_font, &colors, cx))
            })
        })
        .into_any_element()
}
