use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    component::{ActiveTheme as _, StyledExt as _, scroll::ScrollableElement as _},
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::features::memory::view::render_memory_stage;
use crate::features::settings::view::{render_preferences_section, render_system_section};
use crate::features::system::SystemSection;
use crate::features::traces::view::render_traces_stage;
use crate::shared::format::format_percent;
use crate::shared::platform::capabilities;
use crate::shared::styles::motion::LayoutTier;
use crate::shared::styles::theme::OphanColors;
use crate::shared::ui::render_unsupported;

/// Workspace 6: Unified Cardless System Tools & Settings Workbench.
pub fn render_system(app: &OphanApp, tier: LayoutTier, cx: &mut Context<OphanApp>) -> AnyElement {
    let colors = OphanColors::current(cx);
    let mono_font = cx.theme().mono_font_family.clone();
    let caps = capabilities();

    let nav_rail = render_system_nav(app, tier, &colors, cx);
    let stage = if app.system_section.is_supported(caps) {
        match app.system_section {
            SystemSection::Memory => render_memory_stage(app, tier, cx),
            SystemSection::Traces => render_traces_stage(app, tier, mono_font, &colors, cx),
            SystemSection::Preferences => div()
                .id("system-settings-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(render_preferences_section(app, &colors, cx))
                .into_any_element(),
            SystemSection::About => div()
                .id("system-settings-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(render_system_section(app, &mono_font, &colors))
                .into_any_element(),
        }
    } else {
        render_unsupported(app.system_section.label(), &colors)
    };

    if tier == LayoutTier::Compact {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .child(nav_rail)
            .child(div().flex_1().min_h_0().w_full().child(stage))
            .into_any_element()
    } else {
        div()
            .size_full()
            .flex()
            .bg(colors.background)
            .child(nav_rail)
            .child(div().flex_1().min_w_0().h_full().child(stage))
            .into_any_element()
    }
}

fn render_system_nav(
    app: &OphanApp,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let caps = capabilities();
    let section_meta = |sec: SystemSection| -> String {
        match sec {
            SystemSection::Memory => {
                if caps.memory_optimizer {
                    format!(
                        "{} used",
                        format_percent(app.snapshot.mem_detail.used_pct())
                    )
                } else {
                    "Unavailable".to_string()
                }
            }
            SystemSection::Traces => {
                if app.recorder.is_recording {
                    let count = app.recorder.samples.len();
                    let unit = if count == 1 { "frame" } else { "frames" };
                    format!("Rec · {count} {unit}")
                } else {
                    let count = app.saved_traces.len();
                    let unit = if count == 1 { "trace" } else { "traces" };
                    format!("{count} {unit}")
                }
            }
            SystemSection::Preferences => format!(
                "{} · {}",
                if app.is_dark { "Dark" } else { "Light" },
                app.refresh_rate.label()
            ),
            SystemSection::About => "Keys & host info".to_string(),
        }
    };

    if tier == LayoutTier::Compact {
        return div()
            .w_full()
            .flex_shrink_0()
            .bg(colors.sidebar)
            .border_b_1()
            .border_color(colors.border)
            .flex()
            .flex_wrap()
            .items_center()
            .children(
                SystemSection::ALL
                    .into_iter()
                    .filter(|sec| sec.is_supported(caps))
                    .map(|sec| {
                        let active = app.system_section == sec;
                        let show_rec_dot =
                            sec == SystemSection::Traces && app.recorder.is_recording;

                        div()
                            .id(("sys-nav-c", sec as usize))
                            .relative()
                            .px_3()
                            .py_2()
                            .border_r_1()
                            .border_color(colors.border.opacity(0.6))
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
                                this.system_section = sec;
                                if sec == SystemSection::Traces {
                                    this.refresh_saved_traces(cx);
                                } else {
                                    cx.notify();
                                }
                            }))
                            .when(show_rec_dot, |s| {
                                s.child(
                                    div()
                                        .w(px(6.0))
                                        .h(px(6.0))
                                        .rounded(px(99.0))
                                        .bg(colors.destructive),
                                )
                            })
                            .child(sec.label())
                    }),
            )
            .into_any_element();
    }

    let group_header = |title: &'static str| {
        div()
            .px_4()
            .py_2()
            .bg(colors.surface.opacity(0.35))
            .border_b_1()
            .border_color(colors.border)
            .text_xs()
            .font_semibold()
            .text_color(colors.muted_foreground)
            .child(title)
    };

    let nav_row = |sec: SystemSection| {
        let active = app.system_section == sec;
        let show_rec_dot = sec == SystemSection::Traces && app.recorder.is_recording;

        div()
            .id(("sys-nav", sec as usize))
            .relative()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(colors.border.opacity(0.65))
            .cursor_pointer()
            .bg(if active {
                colors.background
            } else {
                colors.sidebar
            })
            .when(active, |s| {
                s.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.0))
                        .bg(colors.primary),
                )
            })
            .hover(|s| {
                s.bg(if active {
                    colors.background
                } else {
                    colors.surface.opacity(0.65)
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.system_section = sec;
                if sec == SystemSection::Traces {
                    this.refresh_saved_traces(cx);
                } else {
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(show_rec_dot, |row| {
                        row.child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded(px(99.0))
                                .bg(colors.destructive),
                        )
                    })
                    .child(
                        div()
                            .text_sm()
                            .when(active, |s| s.font_semibold().text_color(colors.foreground))
                            .when(!active, |s| {
                                s.font_medium().text_color(colors.muted_foreground)
                            })
                            .child(sec.label()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(section_meta(sec)),
            )
    };

    div()
        .w(px(210.0))
        .h_full()
        .flex_shrink_0()
        .bg(colors.sidebar)
        .border_r_1()
        .border_color(colors.border)
        .flex()
        .flex_col()
        .child(group_header("Tools"))
        .when(caps.memory_optimizer, |this| {
            this.child(nav_row(SystemSection::Memory))
        })
        .child(nav_row(SystemSection::Traces))
        .child(group_header("Settings"))
        .child(nav_row(SystemSection::Preferences))
        .child(nav_row(SystemSection::About))
        .into_any_element()
}
