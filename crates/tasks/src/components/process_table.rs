use crate::TasksHost;
use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        input::Input,
    },
    div,
    prelude::FluentBuilder as _,
    px, relative, uniform_list,
};

use ophan_core::format::{format_bytes, format_percent, format_rate};
use ophan_core::sort::SortDir;
use ophan_platform::process_control::{ProcessPriority, is_protected_pid};
use ophan_telemetry::{DisplayProcessRow, ProcessEntry, ProcessSortKey, ProcessViewMode};
use ophan_ui::app_icon::render_process_icon;
use ophan_ui::styles::motion::LayoutTier;
use ophan_ui::styles::theme::OphanColors;

/// Filter toolbar + sortable column header + virtualized process table.
pub fn render_process_table<T: TasksHost>(
    app: &T,
    selected_proc: Option<&ProcessEntry>,
    tier: LayoutTier,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let list_rows = Arc::clone(&app.tasks().cached_rows);
    let total_count = app.snapshot().processes.len();
    let shown_count = list_rows.len();

    let sel_pid = selected_proc.map(|p| p.pid);
    let sel_protected = sel_pid.map_or(true, is_protected_pid);
    let sel_trim_disabled = sel_pid.map_or(true, |pid| pid == 0 || pid == 4);
    let sel_name = selected_proc.map(|p| p.name.clone()).unwrap_or_default();
    let sel_mem = selected_proc.map(|p| p.memory_bytes).unwrap_or(0);
    let sel_name_kill = sel_name.clone();
    let sel_name_tree = sel_name;

    let filter_bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .p_2()
        .bg(colors.background)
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
                        .w(if tier == LayoutTier::Compact {
                            px(200.0)
                        } else {
                            px(240.0)
                        })
                        .h(px(32.0))
                        .flex()
                        .items_center()
                        .child(Input::new(&app.tasks().search_input).cleanable(true)),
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
                        .children(ProcessViewMode::ALL.into_iter().map(|mode| {
                            let active = app.tasks().view_mode == mode;
                            div()
                                .id(("proc-view-mode", mode as usize))
                                .h_full()
                                .min_w(px(52.0))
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
                                    this.tasks_mut().view_mode = mode;
                                    this.tasks_mut().expanded_pids.clear();
                                    this.resort_and_rebuild_rows();
                                    cx.notify();
                                }))
                                .child(mode.label())
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when(app.tasks().view_mode.is_hierarchical(), |this| {
                    this.child(
                        Button::new("tree-expand-toggle")
                            .small()
                            .secondary()
                            .outline()
                            .label(if app.tasks().expanded_pids.is_empty() {
                                "Expand all"
                            } else {
                                "Collapse all"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tasks_mut().expanded_pids.is_empty() {
                                    this.tasks_mut().expanded_pids = match this.tasks().view_mode {
                                        ProcessViewMode::Tree => this
                                            .snapshot_mut()
                                            .processes
                                            .iter()
                                            .map(|p| p.pid)
                                            .collect(),
                                        ProcessViewMode::Flat => HashSet::new(),
                                    };
                                } else {
                                    this.tasks_mut().expanded_pids.clear();
                                }
                                this.rebuild_process_rows();
                                if this.tasks().selected_pid.is_some() {
                                    this.capture_pinned_order();
                                }
                                cx.notify();
                            })),
                    )
                    .child(div().w(px(1.0)).h(px(16.0)).bg(colors.border))
                })
                .child({
                    let tip = if sel_pid.is_none() {
                        "Select a process first"
                    } else if sel_trim_disabled {
                        "Protected system process"
                    } else {
                        "Trim selected process working set"
                    };
                    Button::new("bar-trim-btn")
                        .small()
                        .secondary()
                        .outline()
                        .disabled(sel_trim_disabled)
                        .label("Trim RAM")
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(pid) = sel_pid {
                                this.trim_process_ws(pid, window, cx);
                            }
                        }))
                })
                .child({
                    let tip = if sel_pid.is_none() {
                        "Select a process first"
                    } else if sel_protected {
                        "Protected system process"
                    } else {
                        "Suspend selected process"
                    };
                    Button::new("bar-suspend-btn")
                        .small()
                        .secondary()
                        .outline()
                        .disabled(sel_protected)
                        .label("Suspend")
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(pid) = sel_pid {
                                this.suspend_selected_process(pid, window, cx);
                            }
                        }))
                })
                .child({
                    let tip = if sel_pid.is_none() {
                        "Select a process first"
                    } else if sel_protected {
                        "Protected system process"
                    } else {
                        "Resume suspended process"
                    };
                    Button::new("bar-resume-btn")
                        .small()
                        .secondary()
                        .outline()
                        .disabled(sel_protected)
                        .label("Resume")
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(pid) = sel_pid {
                                this.resume_selected_process(pid, window, cx);
                            }
                        }))
                })
                .child({
                    let tip = if sel_pid.is_none() {
                        "Select a process first"
                    } else if sel_protected {
                        "Protected system process"
                    } else {
                        "End selected process (Delete)"
                    };
                    Button::new("bar-kill-btn")
                        .small()
                        .danger()
                        .outline()
                        .disabled(sel_protected)
                        .label("End task")
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(pid) = sel_pid {
                                this.open_kill_modal(
                                    pid,
                                    sel_name_kill.clone(),
                                    sel_mem,
                                    false,
                                    window,
                                    cx,
                                );
                            }
                        }))
                })
                .child({
                    let tip = if sel_pid.is_none() {
                        "Select a process first"
                    } else if sel_protected {
                        "Protected system process"
                    } else {
                        "End selected process and all child processes"
                    };
                    Button::new("bar-kill-tree-btn")
                        .small()
                        .danger()
                        .outline()
                        .disabled(sel_protected)
                        .label("End tree")
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(pid) = sel_pid {
                                this.open_kill_modal(
                                    pid,
                                    sel_name_tree.clone(),
                                    sel_mem,
                                    true,
                                    window,
                                    cx,
                                );
                            }
                        }))
                }),
        );

    let show_pid_col = tier != LayoutTier::Compact;
    let show_disk_col = tier != LayoutTier::Compact;
    let show_right_dock = tier == LayoutTier::Wide;

    let sort_header = |label: &'static str,
                       key: ProcessSortKey,
                       width: Option<gpui_kit::Pixels>,
                       align_right: bool| {
        let active = app.tasks().sort_key == key;
        let arrow = if active {
            match app.tasks().sort_dir {
                SortDir::Asc => " ↑",
                SortDir::Desc => " ↓",
            }
        } else {
            ""
        };
        let mut el = div()
            .id(("proc-col", key as usize))
            .px_3()
            .py_2()
            .text_xs()
            .font_medium()
            .text_color(if active {
                colors.primary
            } else {
                colors.muted_foreground
            })
            .cursor_pointer()
            .hover(|s| s.text_color(colors.foreground))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.tasks_mut().sort_key == key {
                    this.tasks_mut().sort_dir = this.tasks().sort_dir.toggled();
                } else {
                    this.tasks_mut().sort_key = key;
                    this.tasks_mut().sort_dir = match key {
                        ProcessSortKey::Name
                        | ProcessSortKey::Pid
                        | ProcessSortKey::Status
                        | ProcessSortKey::Priority => SortDir::Asc,
                        _ => SortDir::Desc,
                    };
                }
                this.resort_and_rebuild_rows();
                cx.notify();
            }))
            .child(format!("{label}{arrow}"));

        if let Some(w) = width {
            el = el.w(w).flex_shrink_0();
        } else {
            el = el.flex_1().min_w(px(160.0));
        }
        if align_right {
            el = el.text_right();
        }
        el
    };

    let count_text = if shown_count == total_count {
        format!("({total_count})")
    } else {
        format!("({shown_count}/{total_count})")
    };
    let name_active = app.tasks().sort_key == ProcessSortKey::Name;
    let name_arrow = if name_active {
        match app.tasks().sort_dir {
            SortDir::Asc => " ↑",
            SortDir::Desc => " ↓",
        }
    } else {
        ""
    };
    let process_header = div()
        .id(("proc-col", ProcessSortKey::Name as usize))
        .flex_1()
        .min_w(px(160.0))
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .gap_2()
        .text_xs()
        .font_medium()
        .text_color(if name_active {
            colors.primary
        } else {
            colors.muted_foreground
        })
        .cursor_pointer()
        .hover(|s| s.text_color(colors.foreground))
        .on_click(cx.listener(|this, _, _, cx| {
            if this.tasks_mut().sort_key == ProcessSortKey::Name {
                this.tasks_mut().sort_dir = this.tasks().sort_dir.toggled();
            } else {
                this.tasks_mut().sort_key = ProcessSortKey::Name;
                this.tasks_mut().sort_dir = SortDir::Asc;
            }
            this.resort_and_rebuild_rows();
            cx.notify();
        }))
        .child("Process")
        .child(
            div()
                .text_xs()
                .font_normal()
                .text_color(colors.muted_foreground)
                .child(count_text),
        )
        .when(!name_arrow.is_empty(), |this| this.child(name_arrow));

    let table_header = div()
        .flex()
        .items_center()
        .px_3()
        .bg(colors.surface)
        .border_b_1()
        .border_color(colors.border)
        .child(process_header)
        .when(show_pid_col, |this| {
            this.child(sort_header(
                "PID",
                ProcessSortKey::Pid,
                Some(px(68.0)),
                true,
            ))
            .child(sort_header(
                "Status",
                ProcessSortKey::Status,
                Some(px(68.0)),
                false,
            ))
            .child(sort_header(
                "Priority",
                ProcessSortKey::Priority,
                Some(px(88.0)),
                false,
            ))
        })
        .child(sort_header(
            "CPU",
            ProcessSortKey::Cpu,
            Some(px(84.0)),
            true,
        ))
        .when(show_pid_col, |this| {
            this.child(sort_header(
                "GPU",
                ProcessSortKey::Gpu,
                Some(px(74.0)),
                true,
            ))
        })
        .child(sort_header(
            "Memory",
            ProcessSortKey::Memory,
            Some(px(98.0)),
            true,
        ))
        .when(show_disk_col, |this| {
            this.child(sort_header(
                "Disk I/O",
                ProcessSortKey::Disk,
                Some(px(96.0)),
                true,
            ))
        })
        .when(!show_right_dock, |this| {
            this.child(div().w(px(80.0)).flex_shrink_0())
        });

    let row_count = list_rows.len();
    let selected_pid = app.tasks().selected_pid;
    let hierarchical = app.tasks().view_mode.is_hierarchical();
    let total_phys = app.snapshot().mem_detail.total_phys.max(1);

    let table_body = if row_count == 0 {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .text_color(colors.foreground)
                    .child("No tasks match your search"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child("Try a different process name or PID, or clear the search query"),
            )
            .child(
                Button::new("proc-clear-filters")
                    .small()
                    .secondary()
                    .outline()
                    .label("Clear search")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.clear_process_filters(window, cx);
                    })),
            )
            .into_any_element()
    } else {
        let process_list = uniform_list(
            "ophan-process-list",
            row_count,
            cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                let colors = OphanColors::current(cx);
                range
                    .map(|idx| {
                        render_process_row(
                            &list_rows[idx],
                            idx,
                            selected_pid == Some(list_rows[idx].entry.pid),
                            hierarchical,
                            show_pid_col,
                            show_disk_col,
                            !show_right_dock,
                            total_phys,
                            &colors,
                            cx,
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&app.tasks().process_scroll_handle)
        .flex_1()
        .size_full();

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(process_list)
            .into_any_element()
    };

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .child(filter_bar)
        .child(table_header)
        .child(table_body)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_process_row<T: TasksHost>(
    row: &DisplayProcessRow,
    idx: usize,
    is_selected: bool,
    hierarchical: bool,
    show_pid_col: bool,
    show_disk_col: bool,
    show_inspect_btn: bool,
    total_phys: u64,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = &row.entry;
    let pid = p.pid;
    let indent_px = if hierarchical {
        px((row.depth.min(8) * 18) as f32)
    } else {
        px(0.0)
    };

    let bg = if is_selected {
        colors.accent
    } else if idx % 2 == 1 {
        colors.table_even
    } else {
        colors.background
    };

    let cpu_ratio = (p.cpu_pct / 100.0).clamp(0.0, 1.0);
    let mem_ratio = (p.memory_bytes as f64 / total_phys as f64).clamp(0.0, 1.0) as f32;

    let cpu_color = if p.cpu_pct >= 25.0 {
        colors.destructive
    } else if p.cpu_pct >= 5.0 {
        colors.primary
    } else {
        colors.foreground
    };

    let mem_color = if p.memory_bytes >= 1536 * 1024 * 1024 {
        colors.ram_standby
    } else {
        colors.foreground
    };

    let cpu_bar_color = if p.cpu_pct >= 25.0 {
        colors.destructive
    } else {
        colors.primary
    };
    let mem_bar_color = if p.memory_bytes >= 1536 * 1024 * 1024 {
        colors.ram_standby
    } else {
        colors.chart_2
    };

    div()
        .id(("proc-row", pid))
        .relative()
        .h(px(36.0))
        .w_full()
        .px_3()
        .flex()
        .items_center()
        .bg(bg)
        .border_b_1()
        .border_color(colors.border.opacity(0.55))
        .hover(|s| s.bg(colors.row_hover))
        .cursor_pointer()
        .on_click(
            cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                this.select_process(pid, window, cx);
                if ev.click_count() >= 2 {
                    this.open_process_sheet(pid, window, cx);
                }
            }),
        )
        .when(is_selected, |this| {
            this.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(2.0))
                    .bg(colors.primary),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .flex()
                .items_center()
                .gap_2()
                .pl(indent_px)
                .overflow_hidden()
                .when(hierarchical && row.has_children, |this| {
                    this.child(
                        div()
                            .id(("proc-toggle", pid))
                            .w(px(20.0))
                            .h(px(20.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .hover(|s| s.bg(colors.secondary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.tasks_mut().expanded_pids.remove(&pid) {
                                    this.tasks_mut().expanded_pids.insert(pid);
                                }
                                this.rebuild_process_rows();
                                if this.tasks().selected_pid.is_some() {
                                    this.capture_pinned_order();
                                }
                                cx.stop_propagation();
                                cx.notify();
                            }))
                            .child(
                                Icon::new(if row.is_expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size_4()
                                .text_color(colors.muted_foreground),
                            ),
                    )
                })
                .when(hierarchical && !row.has_children, |this| {
                    this.child(div().w(px(20.0)).flex_shrink_0())
                })
                .child(render_process_icon(p.icon.clone(), &p.name, 20.0, colors))
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(colors.foreground)
                        .truncate()
                        .child(p.name.clone()),
                )
                .when(!show_pid_col, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format!("{pid}")),
                    )
                })
                .when(
                    hierarchical && row.has_children && !row.is_expanded,
                    |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(format!("({})", row.child_count)),
                        )
                    },
                ),
        )
        .when(show_pid_col, |this| {
            this.child(
                div()
                    .w(px(68.0))
                    .flex_shrink_0()
                    .px_3()
                    .text_right()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("{pid}")),
            )
            .child(
                div()
                    .w(px(68.0))
                    .flex_shrink_0()
                    .px_3()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .truncate()
                    .child(p.status.clone()),
            )
            .child(
                div()
                    .w(px(88.0))
                    .flex_shrink_0()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(if let Some(prio) = p.priority {
                        let prio_color = match prio {
                            ProcessPriority::High => colors.destructive,
                            ProcessPriority::AboveNormal => colors.primary,
                            ProcessPriority::Normal => colors.secondary_text,
                            ProcessPriority::BelowNormal | ProcessPriority::Idle => {
                                colors.muted_foreground
                            }
                        };
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(prio_color)
                            .child(prio.label())
                            .into_any_element()
                    } else {
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child("—")
                            .into_any_element()
                    }),
            )
        })
        .child(
            div()
                .w(px(84.0))
                .h_full()
                .flex_shrink_0()
                .px_3()
                .py_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap_1()
                .when_some(colors.cpu_heat_bg(p.cpu_pct), |s, tint| s.bg(tint))
                .child(
                    div()
                        .text_right()
                        .text_xs()
                        .font_medium()
                        .text_color(cpu_color)
                        .child(format_percent(p.cpu_pct)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(2.0))
                        .bg(colors.secondary)
                        .overflow_hidden()
                        .child(div().h_full().w(relative(cpu_ratio)).bg(cpu_bar_color)),
                ),
        )
        .when(show_pid_col, |this| {
            let gpu_ratio = (p.gpu_pct / 100.0).clamp(0.0, 1.0);
            let gpu_color = if p.gpu_pct >= 25.0 {
                colors.destructive
            } else if p.gpu_pct >= 5.0 {
                colors.primary
            } else if p.gpu_pct >= 0.1 {
                colors.foreground
            } else {
                colors.muted_foreground
            };
            this.child(
                div()
                    .w(px(74.0))
                    .h_full()
                    .flex_shrink_0()
                    .px_3()
                    .py_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap_1()
                    .when_some(colors.cpu_heat_bg(p.gpu_pct), |s, tint| s.bg(tint))
                    .child(
                        div()
                            .text_right()
                            .text_xs()
                            .font_medium()
                            .text_color(gpu_color)
                            .child(format_percent(p.gpu_pct)),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(2.0))
                            .bg(colors.secondary)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(gpu_ratio)).bg(colors.primary)),
                    ),
            )
        })
        .child(
            div()
                .w(px(98.0))
                .h_full()
                .flex_shrink_0()
                .px_3()
                .py_1()
                .flex()
                .flex_col()
                .justify_center()
                .gap_1()
                .when_some(colors.mem_heat_bg(p.memory_bytes), |s, tint| s.bg(tint))
                .child(
                    div()
                        .text_right()
                        .text_xs()
                        .font_medium()
                        .text_color(mem_color)
                        .child(format_bytes(p.memory_bytes)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(2.0))
                        .bg(colors.secondary)
                        .overflow_hidden()
                        .child(div().h_full().w(relative(mem_ratio)).bg(mem_bar_color)),
                ),
        )
        .when(show_disk_col, |this| {
            this.child(
                div()
                    .w(px(96.0))
                    .flex_shrink_0()
                    .px_3()
                    .text_right()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format_rate(p.total_disk_rate())),
            )
        })
        .when(show_inspect_btn, |this| {
            this.child(
                div()
                    .w(px(80.0))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .child(
                        Button::new(("row-inspect", pid))
                            .small()
                            .ghost()
                            .label("Inspect")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_process_sheet(pid, window, cx);
                            })),
                    ),
            )
        })
        .into_any_element()
}
