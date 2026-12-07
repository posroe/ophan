use gpui_kit::{
    AnyElement, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::Input,
        notification::NotificationType,
    },
    div,
    prelude::FluentBuilder as _,
    px, uniform_list,
};

use crate::app::OphanApp;
use crate::components::spec_strip::{SpecCell, render_spec_strip};
use crate::infra::ports::{
    NetworkPortEntry, PortFilter, PortSortKey, filtered_and_sorted_port_indices,
};
use crate::infra::telemetry::SortDir;
use crate::infra::win_proc::is_protected_pid;
use crate::pages::{Workspace, render_unsupported};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Workspace 4: Edge-to-edge Cardless Active TCP/UDP Ports & Connections Explorer.
pub fn render_ports(
    app: &OphanApp,
    tier: LayoutTier,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let colors = OphanColors::current(cx);
    if !crate::infra::platform::capabilities().ports {
        return render_unsupported("Ports", &colors);
    }
    let compact = tier == LayoutTier::Compact;

    let total_count = app.network_ports.len();
    let listen_count = app
        .network_ports
        .iter()
        .filter(|p| p.state == "LISTEN")
        .count();
    let est_count = app
        .network_ports
        .iter()
        .filter(|p| p.state == "ESTABLISHED")
        .count();
    let udp_count = app
        .network_ports
        .iter()
        .filter(|p| p.protocol.is_udp())
        .count();

    let filtered_indices = filtered_and_sorted_port_indices(
        &app.network_ports,
        &app.ports_search_query,
        app.ports_filter,
        app.ports_sort_key,
        app.ports_sort_dir,
    );
    let has_active_filter =
        !app.ports_search_query.trim().is_empty() || app.ports_filter != PortFilter::All;

    let selected_entry = app
        .selected_port_idx
        .and_then(|idx| app.network_ports.get(idx))
        .cloned();
    let sel_pid = selected_entry.as_ref().map(|p| p.pid);
    let sel_protected = sel_pid.map_or(true, is_protected_pid);
    let sel_endpoint = selected_entry.as_ref().map(|p| p.local_endpoint());
    let sel_proc_name = selected_entry
        .as_ref()
        .map(|p| p.process_name.clone())
        .unwrap_or_default();
    let sel_mem = sel_pid
        .and_then(|pid| app.snapshot.processes.iter().find(|p| p.pid == pid))
        .map(|p| p.memory_bytes)
        .unwrap_or(0);

    let sort_header = |label: &'static str, key: PortSortKey, width: Option<gpui_kit::Pixels>| {
        let active = app.ports_sort_key == key;
        let arrow = if active {
            match app.ports_sort_dir {
                SortDir::Asc => " ↑",
                SortDir::Desc => " ↓",
            }
        } else {
            ""
        };
        let mut el = div()
            .id(("ports-sort", key as usize))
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
                if this.ports_sort_key == key {
                    this.ports_sort_dir = this.ports_sort_dir.toggled();
                } else {
                    this.ports_sort_key = key;
                    this.ports_sort_dir = SortDir::Asc;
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

    let entries_snapshot = app.network_ports.clone();
    let selected_idx = app.selected_port_idx;
    let shown_count = filtered_indices.len();

    div()
        .size_full()
        .bg(colors.background)
        .flex()
        .flex_col()
        .child(render_spec_strip(
            vec![
                SpecCell {
                    label: "Active endpoints".into(),
                    value: format!("{total_count}"),
                    detail: Some(format!("{shown_count} matching current filter")),
                    accent: None,
                },
                SpecCell {
                    label: "Listening ports".into(),
                    value: format!("{listen_count}"),
                    detail: Some("TCP sockets awaiting inbound traffic".into()),
                    accent: Some(colors.ram_free),
                },
                SpecCell {
                    label: "Established".into(),
                    value: format!("{est_count}"),
                    detail: Some("Active outbound & inbound TCP sessions".into()),
                    accent: Some(colors.primary),
                },
                SpecCell {
                    label: "UDP bound".into(),
                    value: format!("{udp_count}"),
                    detail: Some("IPv4 & IPv6 datagram sockets".into()),
                    accent: Some(colors.ram_standby),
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
                                .child(Input::new(&app.ports_search_input).cleanable(true)),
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
                                .children(PortFilter::ALL.into_iter().map(|filter| {
                                    let active = app.ports_filter == filter;
                                    div()
                                        .id(("ports-filter", filter as usize))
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
                                            this.ports_filter = filter;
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
                        .when_some(sel_endpoint, |this, endpoint| {
                            this.child(
                                Button::new("ports-copy-btn")
                                    .small()
                                    .secondary()
                                    .outline()
                                    .label("Copy addr")
                                    .tooltip("Copy selected local IP:port")
                                    .on_click(cx.listener(move |_, _, window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            endpoint.clone(),
                                        ));
                                        window.push_notification(
                                            (NotificationType::Info, "Copied local endpoint"),
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .child(
                            Button::new("ports-inspect-btn")
                                .small()
                                .secondary()
                                .outline()
                                .disabled(sel_pid.is_none_or(|pid| pid == 0))
                                .label("Inspect task")
                                .tooltip(if sel_pid.is_none() {
                                    "Select a socket row first"
                                } else {
                                    "Jump to owning process in Tasks"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(pid) = sel_pid {
                                        this.select_process(pid, window, cx);
                                        this.active_workspace = Workspace::Tasks;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            Button::new("ports-kill-btn")
                                .small()
                                .danger()
                                .outline()
                                .disabled(sel_protected)
                                .label("End task")
                                .tooltip(if sel_pid.is_none() {
                                    "Select a socket row first"
                                } else if sel_protected {
                                    "Protected Windows system process"
                                } else {
                                    "End process holding this port"
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(pid) = sel_pid {
                                        this.open_kill_modal(
                                            pid,
                                            sel_proc_name.clone(),
                                            sel_mem,
                                            false,
                                            window,
                                            cx,
                                        );
                                    }
                                })),
                        )
                        .child(
                            Button::new("ports-refresh-btn")
                                .small()
                                .secondary()
                                .outline()
                                .label("Refresh")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_ports(cx);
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
                .child(sort_header("Port", PortSortKey::Port, Some(px(82.0))))
                .child(sort_header("Proto", PortSortKey::Protocol, Some(px(64.0))))
                .child(
                    div()
                        .w(px(195.0))
                        .flex_shrink_0()
                        .child("Local address"),
                )
                .when(!compact, |this| {
                    this.child(
                        div()
                            .w(px(195.0))
                            .flex_shrink_0()
                            .child("Remote address"),
                    )
                })
                .child(sort_header("State", PortSortKey::State, Some(px(108.0))))
                .child(sort_header("Process", PortSortKey::Process, None))
                .child(div().w(px(66.0)).flex_shrink_0().text_right().child("PID")),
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
                        .child("No network sockets match this filter"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child("Try a port number (8080, 443), IP address, or process name"),
                )
                .when(has_active_filter, |this| {
                    this.child(
                        Button::new("ports-clear-filters")
                            .small()
                            .secondary()
                            .outline()
                            .label("Clear filters")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_ports_filters(window, cx);
                            })),
                    )
                })
                .into_any_element()
        } else {
            let total_rows = filtered_indices.len();
            let list = uniform_list(
                "ophan-ports-list",
                total_rows,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let colors = OphanColors::current(cx);
                    let mono = cx.theme().mono_font_family.clone();
                    range
                        .map(|pos| {
                            let entry_idx = filtered_indices[pos];
                            let entry = &entries_snapshot[entry_idx];
                            let is_sel = selected_idx == Some(entry_idx);
                            render_port_row(
                                entry,
                                entry_idx,
                                pos,
                                is_sel,
                                !compact,
                                mono.clone(),
                                &colors,
                                cx,
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&app.ports_scroll_handle)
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

#[allow(clippy::too_many_arguments)]
fn render_port_row(
    entry: &NetworkPortEntry,
    entry_idx: usize,
    pos: usize,
    is_selected: bool,
    show_remote: bool,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let row_bg = if is_selected {
        colors.accent
    } else if pos % 2 == 1 {
        colors.table_even
    } else {
        colors.background
    };

    let state_color = match entry.state {
        "LISTEN" => colors.ram_free,
        "ESTABLISHED" => colors.primary,
        "BOUND" => colors.ram_standby,
        _ => colors.muted_foreground,
    };

    div()
        .id(("port-row", entry_idx))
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
            this.selected_port_idx = Some(entry_idx);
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
                .w(px(82.0))
                .flex_shrink_0()
                .font_semibold()
                .font_family(mono_font.clone())
                .text_color(colors.foreground)
                .child(format!(":{}", entry.local_port)),
        )
        .child(
            div()
                .w(px(64.0))
                .flex_shrink_0()
                .text_color(colors.secondary_text)
                .child(entry.protocol.label()),
        )
        .child(
            div()
                .w(px(195.0))
                .flex_shrink_0()
                .font_family(mono_font.clone())
                .text_color(colors.secondary_text)
                .truncate()
                .child(entry.local_endpoint()),
        )
        .when(show_remote, |this| {
            this.child(
                div()
                    .w(px(195.0))
                    .flex_shrink_0()
                    .font_family(mono_font.clone())
                    .text_color(colors.muted_foreground)
                    .truncate()
                    .child(entry.remote_endpoint()),
            )
        })
        .child(
            div()
                .w(px(108.0))
                .flex_shrink_0()
                .font_medium()
                .text_color(state_color)
                .child(entry.state),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_medium()
                .text_color(colors.foreground)
                .truncate()
                .child(entry.process_name.clone()),
        )
        .child(
            div()
                .w(px(66.0))
                .flex_shrink_0()
                .text_right()
                .text_color(colors.muted_foreground)
                .child(format!("{}", entry.pid)),
        )
        .into_any_element()
}
