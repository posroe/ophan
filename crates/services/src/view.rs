use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    component::{
        Disableable as _, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        input::Input,
    },
    div,
    prelude::FluentBuilder as _,
    px, uniform_list,
};

use crate::{
    ServiceEntry, ServiceFilter, ServiceSortKey, ServiceState, ServicesHost,
    filtered_and_sorted_service_indices,
};
use ophan_core::sort::SortDir;
use ophan_ui::styles::motion::LayoutTier;
use ophan_ui::styles::theme::OphanColors;
use ophan_ui::ui::render_unsupported;
use ophan_ui::ui::{SpecCell, render_spec_strip};

/// Workspace 5: Edge-to-edge Cardless Services Manager.
pub fn render_services<T: ServicesHost>(
    app: &T,
    tier: LayoutTier,
    cx: &mut Context<T>,
) -> AnyElement {
    let colors = OphanColors::current(cx);
    if !ophan_platform::capabilities().services {
        return render_unsupported("Services", &colors);
    }
    let compact = tier == LayoutTier::Compact;
    let is_elevated = app.is_elevated();
    let state = app.services();

    let total_count = state.services.len();
    let running_count = state
        .services
        .iter()
        .filter(|s| s.state == ServiceState::Running)
        .count();
    let stopped_count = state
        .services
        .iter()
        .filter(|s| s.state == ServiceState::Stopped)
        .count();

    let filtered_indices = filtered_and_sorted_service_indices(
        &state.services,
        &state.search_query,
        state.filter,
        state.sort_key,
        state.sort_dir,
    );
    let has_active_filter =
        !state.search_query.trim().is_empty() || state.filter != ServiceFilter::All;

    let selected_service = state
        .selected_name
        .as_deref()
        .and_then(|name| state.services.iter().find(|s| s.name == name))
        .cloned();
    let sel_name = selected_service.as_ref().map(|s| s.name.clone());
    let sel_state = selected_service.as_ref().map(|s| s.state);
    let sel_pid = selected_service.as_ref().and_then(|s| s.pid);

    let sort_header =
        |label: &'static str, key: ServiceSortKey, width: Option<gpui_kit::Pixels>| {
            let active = state.sort_key == key;
            let arrow = if active {
                match state.sort_dir {
                    SortDir::Asc => " ↑",
                    SortDir::Desc => " ↓",
                }
            } else {
                ""
            };
            let mut el = div()
                .id(("svc-sort", key as usize))
                .cursor_pointer()
                .text_xs()
                .font_semibold()
                .text_color(if active {
                    colors.primary
                } else {
                    colors.muted_foreground
                })
                .hover(|s| s.text_color(colors.foreground))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.services().sort_key == key {
                        let dir = this.services().sort_dir.toggled();
                        this.services_mut().sort_dir = dir;
                    } else {
                        this.services_mut().sort_key = key;
                        this.services_mut().sort_dir = SortDir::Asc;
                    }
                    cx.notify();
                }))
                .child(format!("{label}{arrow}"));

            if let Some(w) = width {
                el = el.w(w).flex_shrink_0();
            } else {
                el = el.flex_1().min_w_0();
            }
            el
        };

    let services_snapshot = state.services.clone();
    let selected_name_cmp = state.selected_name.clone();
    let shown_count = filtered_indices.len();

    div()
        .size_full()
        .bg(colors.background)
        .flex()
        .flex_col()
        .child(render_spec_strip(
            vec![
                SpecCell {
                    label: "System services".into(),
                    value: format!("{total_count}"),
                    detail: Some(format!("{shown_count} shown")),
                    accent: None,
                },
                SpecCell {
                    label: "Running".into(),
                    value: format!("{running_count}"),
                    detail: Some("Active host & background services".into()),
                    accent: Some(colors.ram_free),
                },
                SpecCell {
                    label: "Stopped".into(),
                    value: format!("{stopped_count}"),
                    detail: Some("Idle / demand-start services".into()),
                    accent: Some(colors.muted_foreground),
                },
                SpecCell {
                    label: "SCM privilege".into(),
                    value: if is_elevated {
                        "Administrator".into()
                    } else {
                        "Standard user".into()
                    },
                    detail: Some(if is_elevated {
                        "Full Start / Stop / Restart control".into()
                    } else {
                        "Read-only for protected system services".into()
                    }),
                    accent: Some(if is_elevated {
                        colors.ram_free
                    } else {
                        colors.ram_standby
                    }),
                },
            ],
            if compact { 2 } else { 4 },
            &colors,
        ))
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .px_4()
                .py_2()
                .bg(colors.surface.opacity(0.35))
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(if compact { px(200.0) } else { px(260.0) })
                                .h(px(32.0))
                                .flex()
                                .items_center()
                                .child(Input::new(&state.search_input).cleanable(true)),
                        )
                        .child(
                            div()
                                .h(px(32.0))
                                .flex()
                                .items_center()
                                .gap_1()
                                .p(px(2.0))
                                .bg(colors.surface)
                                .border_1()
                                .border_color(colors.border)
                                .rounded(px(6.0))
                                .children(ServiceFilter::ALL.into_iter().map(|filter| {
                                    let active = state.filter == filter;
                                    div()
                                        .id(("svc-filter", filter as usize))
                                        .h_full()
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(4.0))
                                        .border_1()
                                        .cursor_pointer()
                                        .text_xs()
                                        .when(active, |s| {
                                            s.bg(colors.background)
                                                .border_color(colors.border)
                                                .font_semibold()
                                                .text_color(colors.foreground)
                                        })
                                        .when(!active, |s| {
                                            s.border_color(colors.surface)
                                                .text_color(colors.muted_foreground)
                                                .hover(|h| h.text_color(colors.foreground))
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.services_mut().filter = filter;
                                            cx.notify();
                                        }))
                                        .child(filter.label())
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child({
                            let can_start = !state.busy
                                && sel_state.is_some_and(|st| st != ServiceState::Running);
                            let name = sel_name.clone();
                            Button::new("svc-start-btn")
                                .small()
                                .secondary()
                                .outline()
                                .disabled(!can_start)
                                .label("Start")
                                .tooltip(if sel_name.is_none() {
                                    "Select a service first"
                                } else {
                                    "Start selected service"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(svc) = name.clone() {
                                        this.control_service(svc, "start", window, cx);
                                    }
                                }))
                        })
                        .child({
                            let can_stop = !state.busy && sel_state == Some(ServiceState::Running);
                            let name = sel_name.clone();
                            Button::new("svc-stop-btn")
                                .small()
                                .danger()
                                .outline()
                                .disabled(!can_stop)
                                .label("Stop")
                                .tooltip(if sel_name.is_none() {
                                    "Select a service first"
                                } else {
                                    "Stop running service"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(svc) = name.clone() {
                                        this.control_service(svc, "stop", window, cx);
                                    }
                                }))
                        })
                        .child({
                            let can_restart = !state.busy && sel_name.is_some();
                            let name = sel_name.clone();
                            Button::new("svc-restart-btn")
                                .small()
                                .secondary()
                                .outline()
                                .disabled(!can_restart)
                                .label("Restart")
                                .tooltip(if sel_name.is_none() {
                                    "Select a service first"
                                } else {
                                    "Stop and restart service"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(svc) = name.clone() {
                                        this.control_service(svc, "restart", window, cx);
                                    }
                                }))
                        })
                        .when_some(sel_pid, |this, pid| {
                            this.child(
                                Button::new("svc-goto-pid-btn")
                                    .small()
                                    .secondary()
                                    .outline()
                                    .label(format!("PID {pid}"))
                                    .tooltip("Jump to host process in Tasks")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_task(pid, window, cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("svc-refresh-btn")
                                .small()
                                .secondary()
                                .outline()
                                .loading(state.busy)
                                .label("Refresh")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_services(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .px_4()
                .bg(colors.surface.opacity(0.6))
                .border_b_1()
                .border_color(colors.border)
                .flex()
                .items_center()
                .gap_3()
                .text_xs()
                .font_semibold()
                .text_color(colors.muted_foreground)
                .child(sort_header(
                    "Display name",
                    ServiceSortKey::DisplayName,
                    None,
                ))
                .when(!compact, |this| {
                    this.child(sort_header(
                        "Service ID",
                        ServiceSortKey::Name,
                        Some(px(210.0)),
                    ))
                })
                .child(sort_header("State", ServiceSortKey::State, Some(px(96.0))))
                .child(div().w(px(96.0)).flex_shrink_0().child("Startup"))
                .child(sort_header("PID", ServiceSortKey::Pid, Some(px(72.0)))),
        )
        .child(if filtered_indices.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px_6()
                .py_10()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .text_base()
                        .font_semibold()
                        .text_color(colors.foreground)
                        .child(if state.busy {
                            "Enumerating services..."
                        } else {
                            "No services match this filter"
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child(if state.busy {
                            "Querying the service control manager"
                        } else {
                            "Try a display name, service ID, startup mode, or PID"
                        }),
                )
                .when(has_active_filter && !state.busy, |this| {
                    this.child(
                        Button::new("svc-clear-filters")
                            .small()
                            .secondary()
                            .outline()
                            .label("Clear filters")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_services_filters(window, cx);
                            })),
                    )
                })
                .into_any_element()
        } else {
            let total_rows = filtered_indices.len();
            let list = uniform_list(
                "ophan-services-list",
                total_rows,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let colors = OphanColors::current(cx);
                    range
                        .map(|pos| {
                            let idx = filtered_indices[pos];
                            let entry = &services_snapshot[idx];
                            let is_sel = selected_name_cmp.as_deref() == Some(entry.name.as_str());
                            render_service_row(entry, idx, pos, is_sel, !compact, &colors, cx)
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&state.scroll_handle)
            .flex_1()
            .size_full();

            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(list)
                .into_any_element()
        })
        .into_any_element()
}

fn render_service_row<T: ServicesHost>(
    entry: &ServiceEntry,
    idx: usize,
    pos: usize,
    is_selected: bool,
    show_service_id: bool,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let row_bg = if is_selected {
        colors.accent
    } else if pos % 2 == 1 {
        colors.table_even
    } else {
        colors.background
    };

    let state_color = match entry.state {
        ServiceState::Running => colors.ram_free,
        ServiceState::Stopped => colors.muted_foreground,
        ServiceState::Paused | ServiceState::Pending => colors.ram_standby,
    };

    let svc_name_click = entry.name.clone();

    div()
        .id(("svc-row", idx))
        .relative()
        .h(px(36.0))
        .w_full()
        .px_4()
        .bg(row_bg)
        .border_b_1()
        .border_color(colors.border.opacity(0.6))
        .hover(|s| s.bg(colors.row_hover))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.services_mut().selected_name = Some(svc_name_click.clone());
            cx.notify();
        }))
        .when(is_selected, |s| {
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
        .flex()
        .items_center()
        .gap_3()
        .text_xs()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_medium()
                .text_color(colors.foreground)
                .truncate()
                .child(entry.display_name.clone()),
        )
        .when(show_service_id, |this| {
            this.child(
                div()
                    .w(px(210.0))
                    .flex_shrink_0()
                    .text_color(colors.secondary_text)
                    .truncate()
                    .child(entry.name.clone()),
            )
        })
        .child(
            div()
                .w(px(96.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(6.0))
                        .h(px(6.0))
                        .rounded(px(99.0))
                        .bg(state_color),
                )
                .child(
                    div()
                        .font_medium()
                        .text_color(state_color)
                        .child(entry.state.label()),
                ),
        )
        .child(
            div()
                .w(px(96.0))
                .flex_shrink_0()
                .text_color(colors.muted_foreground)
                .child(entry.start_type),
        )
        .child(
            div()
                .w(px(72.0))
                .flex_shrink_0()
                .text_color(colors.muted_foreground)
                .child(
                    entry
                        .pid
                        .map(|p| format!("{p}"))
                        .unwrap_or_else(|| "—".into()),
                ),
        )
        .into_any_element()
}
