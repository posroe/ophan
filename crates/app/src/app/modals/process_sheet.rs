use gpui_kit::{
    Context, InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::shared::app_icon::render_process_icon;
use crate::shared::format::{format_bytes, format_percent, format_rate, format_uptime};
use crate::shared::process_control::{ProcessPriority, is_protected_pid};
use crate::shared::styles::theme::OphanColors;
use ophan_tasks::TasksHost;

pub fn open_process_sheet(
    app: &mut OphanApp,
    pid: u32,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) {
    app.select_process(pid, window, cx);
    let Some(proc) = app
        .snapshot
        .processes
        .iter()
        .find(|p| p.pid == pid)
        .cloned()
    else {
        return;
    };
    let app_entity = cx.entity();
    let protected = is_protected_pid(pid);

    window.open_sheet(cx, move |sheet, _window, cx| {
        let colors = OphanColors::current(cx);
        let mono = cx.theme().mono_font_family.clone();
        let current_prio = app_entity.read(cx).tasks.selected_priority;
        let live_proc = app_entity
            .read(cx)
            .snapshot
            .processes
            .iter()
            .find(|p| p.pid == pid)
            .cloned()
            .unwrap_or_else(|| proc.clone());

        let stat_row = |label: &'static str, val: String| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .py_2()
                .border_b_1()
                .border_color(colors.border.opacity(0.6))
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(colors.foreground)
                        .child(val),
                )
        };

        let app_trim = app_entity.clone();
        let app_susp = app_entity.clone();
        let app_resm = app_entity.clone();
        let app_kill = app_entity.clone();
        let app_tree = app_entity.clone();
        let app_parent = app_entity.clone();
        let proc_name_k1 = live_proc.name.clone();
        let proc_name_k2 = live_proc.name.clone();
        let mem_bytes = live_proc.memory_bytes;

        sheet
            .title(format!("{} (PID {pid})", live_proc.name))
            .size(px(440.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .pb_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .child(render_process_icon(
                                live_proc.icon.clone(),
                                &live_proc.name,
                                28.0,
                                &colors,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_semibold()
                                            .text_color(colors.foreground)
                                            .truncate()
                                            .child(live_proc.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(format!("PID {pid}, {}", live_proc.status)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .pb_2()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .child(stat_row("Status", live_proc.status.clone()))
                            .child(stat_row(
                                "Priority",
                                live_proc
                                    .priority
                                    .map(|p| p.label().to_string())
                                    .unwrap_or_else(|| "—".into()),
                            ))
                            .child(stat_row("CPU", format_percent(live_proc.cpu_pct)))
                            .child(stat_row("GPU", format_percent(live_proc.gpu_pct)))
                            .child(stat_row(
                                "Working set",
                                format_bytes(live_proc.memory_bytes),
                            ))
                            .child(stat_row(
                                "GPU VRAM",
                                format_bytes(live_proc.gpu_memory_bytes),
                            ))
                            .child(stat_row(
                                "Virtual memory",
                                format_bytes(live_proc.virtual_bytes),
                            ))
                            .child(stat_row(
                                "Disk rate",
                                format!(
                                    "{} R / {} W",
                                    format_rate(live_proc.disk_read_rate),
                                    format_rate(live_proc.disk_write_rate)
                                ),
                            ))
                            .child(stat_row("Uptime", format_uptime(live_proc.run_time_secs)))
                            .when_some(live_proc.parent_pid, |this, ppid| {
                                let app_p = app_parent.clone();
                                this.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .pt_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(colors.muted_foreground)
                                                .child("Parent process"),
                                        )
                                        .child(
                                            Button::new("sheet-jump-parent")
                                                .secondary()
                                                .label(format!("Inspect PID {ppid}"))
                                                .on_click(move |_, window, cx| {
                                                    app_p.update(cx, |app, cx| {
                                                        app.open_process_sheet(ppid, window, cx);
                                                    });
                                                }),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(colors.foreground)
                                    .child("Actions"),
                            )
                            .child(
                                Button::new("sheet-trim")
                                    .primary()
                                    .w_full()
                                    .disabled(pid == 0 || pid == 4)
                                    .label("Trim working set")
                                    .on_click(move |_, window, cx| {
                                        app_trim.update(cx, |app, cx| {
                                            app.trim_process_ws(pid, window, cx);
                                        });
                                    }),
                            )
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_2()
                                    .child(
                                        Button::new("sheet-suspend")
                                            .secondary()
                                            .disabled(protected)
                                            .label("Suspend")
                                            .on_click(move |_, window, cx| {
                                                app_susp.update(cx, |app, cx| {
                                                    app.suspend_selected_process(pid, window, cx);
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("sheet-resume")
                                            .secondary()
                                            .disabled(protected)
                                            .label("Resume")
                                            .on_click(move |_, window, cx| {
                                                app_resm.update(cx, |app, cx| {
                                                    app.resume_selected_process(pid, window, cx);
                                                });
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_2()
                                    .child(
                                        Button::new("sheet-end")
                                            .danger()
                                            .disabled(protected)
                                            .label("End task")
                                            .on_click(move |_, window, cx| {
                                                let name = proc_name_k1.clone();
                                                app_kill.update(cx, |app, cx| {
                                                    app.open_kill_modal(
                                                        pid, name, mem_bytes, false, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new("sheet-end-tree")
                                            .danger()
                                            .disabled(protected)
                                            .label("End tree")
                                            .on_click(move |_, window, cx| {
                                                let name = proc_name_k2.clone();
                                                app_tree.update(cx, |app, cx| {
                                                    app.open_kill_modal(
                                                        pid, name, mem_bytes, true, window, cx,
                                                    );
                                                });
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(colors.foreground)
                                    .child("CPU priority"),
                            )
                            .child(div().flex().flex_wrap().gap_2().children(
                                ProcessPriority::ALL.into_iter().map(|prio| {
                                    let active = current_prio == Some(prio);
                                    let app_p = app_entity.clone();
                                    div()
                                        .id(("sheet-prio", prio as usize))
                                        .px_3()
                                        .py_2()
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(if active {
                                            colors.primary
                                        } else {
                                            colors.border
                                        })
                                        .bg(if active {
                                            colors.accent
                                        } else {
                                            colors.secondary
                                        })
                                        .text_sm()
                                        .font_medium()
                                        .text_color(if protected {
                                            colors.muted_foreground
                                        } else {
                                            colors.foreground
                                        })
                                        .when(!protected, |s| {
                                            s.cursor_pointer().hover(|h| h.bg(colors.row_hover))
                                        })
                                        .when(!protected, |s| {
                                            s.on_click(move |_, window, cx| {
                                                app_p.update(cx, |app, cx| {
                                                    app.set_selected_priority(
                                                        pid, prio, window, cx,
                                                    );
                                                });
                                            })
                                        })
                                        .child(prio.label())
                                }),
                            )),
                    )
                    .child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.muted_foreground)
                                    .child("Executable path"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .when(!live_proc.exe_path.is_empty(), |s| {
                                        s.font_family(mono.clone())
                                    })
                                    .text_color(colors.secondary_text)
                                    .child(if live_proc.exe_path.is_empty() {
                                        "Protected system path".to_string()
                                    } else {
                                        live_proc.exe_path.clone()
                                    }),
                            )
                            .when(!live_proc.cmd_line.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(colors.muted_foreground)
                                        .pt_1()
                                        .child("Command line"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(colors.muted_foreground)
                                        .child(live_proc.cmd_line.clone()),
                                )
                            }),
                    ),
            )
    });
}
