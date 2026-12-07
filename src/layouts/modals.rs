use gpui_kit::{
    AppContext as _, ClipboardItem, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        notification::NotificationType,
        switch::Switch,
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::infra::app_icon::render_process_icon;
use crate::infra::format::{format_bytes, format_percent, format_rate, format_uptime};
use crate::infra::win_proc::{ProcessPriority, is_protected_pid};
use crate::styles::theme::OphanColors;

pub fn open_kill_modal(
    _app: &OphanApp,
    pid: u32,
    name: String,
    mem_bytes: u64,
    is_tree: bool,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) {
    let app_entity = cx.entity();
    let title = if is_tree {
        "End process tree"
    } else {
        "End process"
    };
    let desc = if is_tree {
        format!(
            "End {name} (PID {pid}, {}) and all of its child processes? Unsaved data will be lost.",
            format_bytes(mem_bytes)
        )
    } else {
        format!(
            "End {name} (PID {pid}, {})? Unsaved data in this process will be lost.",
            format_bytes(mem_bytes)
        )
    };
    let confirm_label = if is_tree { "End tree" } else { "End task" };

    window.open_dialog(cx, move |dialog, _window, cx| {
        let colors = OphanColors::current(cx);
        let app_confirm = app_entity.clone();
        dialog
            .title(title)
            .w(px(460.0))
            .child(
                div()
                    .py_2()
                    .text_sm()
                    .text_color(colors.secondary_text)
                    .child(desc.clone()),
            )
            .footer(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dlg-kill-cancel")
                            .secondary()
                            .label("Cancel")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dlg-kill-confirm")
                            .danger()
                            .label(confirm_label)
                            .on_click(move |_, window, cx| {
                                app_confirm.update(cx, |app, cx| {
                                    app.kill_selected_process(pid, is_tree, window, cx);
                                });
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}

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
        let current_prio = app_entity.read(cx).selected_priority;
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

pub fn open_reset_settings_modal(
    _app: &OphanApp,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) {
    let app_entity = cx.entity();
    window.open_dialog(cx, move |dialog, _window, cx| {
        let colors = OphanColors::current(cx);
        let app_confirm = app_entity.clone();
        dialog
            .title("Restore default settings")
            .w(px(460.0))
            .child(
                div()
                    .py_2()
                    .text_sm()
                    .text_color(colors.secondary_text)
                    .child("Reset theme, refresh cadence, process grouping, memory cleanup stages, and excluded processes to Ophan defaults?"),
            )
            .footer(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dlg-reset-cancel")
                            .secondary()
                            .label("Cancel")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("dlg-reset-confirm")
                            .danger()
                            .label("Reset defaults")
                            .on_click(move |_, window, cx| {
                                app_confirm.update(cx, |app, cx| {
                                    app.reset_settings(window, cx);
                                });
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}

pub fn open_startup_sheet(
    _app: &OphanApp,
    entry_id: String,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) {
    let app_entity = cx.entity();
    window.open_sheet(cx, move |sheet, _window, cx| {
        let colors = OphanColors::current(cx);
        let mono = cx.theme().mono_font_family.clone();
        let (entry_opt, is_elevated) = {
            let app = app_entity.read(cx);
            (
                app.startup_apps.iter().find(|e| e.id == entry_id).cloned(),
                app.snapshot.mem_detail.is_elevated,
            )
        };
        let Some(entry) = entry_opt else {
            return sheet
                .title("Startup entry unavailable")
                .size(px(420.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child("This startup entry is no longer present."),
                );
        };

        let app_toggle = app_entity.clone();
        let app_reveal = app_entity.clone();
        let toggle_id = entry.id.clone();
        let exe_copy = entry.exe_path.clone();
        let cmd_copy = entry.command.clone();
        let open_target = if !entry.exe_path.is_empty() {
            entry.exe_path.clone()
        } else {
            entry.command.clone()
        };

        sheet
            .title(entry.name.clone())
            .size(px(440.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .pb_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(render_process_icon(
                                entry.icon.clone(),
                                &entry.name,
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
                                            .child(entry.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(entry.source.label()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .py_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(colors.foreground)
                                            .child("Launch on sign-in"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(if entry.source.requires_admin() && !is_elevated {
                                                "System entry · Requires Admin"
                                            } else if entry.enabled {
                                                "Approved in Windows StartupApproved"
                                            } else {
                                                "Blocked by Windows StartupApproved"
                                            }),
                                    ),
                            )
                            .child(
                                Switch::new("sheet-startup-sw")
                                    .checked(entry.enabled)
                                    .on_change(move |_, window, cx| {
                                        let id = toggle_id.clone();
                                        app_toggle.update(cx, |app, cx| {
                                            app.toggle_startup_app(&id, window, cx);
                                        });
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .py_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.muted_foreground)
                                    .child("Executable target"),
                            )
                            .child(if exe_copy.is_empty() {
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("No resolved path")
                                    .into_any_element()
                            } else {
                                let val = exe_copy.clone();
                                div()
                                    .id("sheet-startup-copy-exe")
                                    .text_xs()
                                    .font_family(mono.clone())
                                    .text_color(colors.secondary_text)
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(colors.foreground))
                                    .tooltip(|_, cx| {
                                        cx.new(|_| Tooltip::new("Click to copy executable path"))
                                            .into()
                                    })
                                    .on_click(move |_, window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            val.clone(),
                                        ));
                                        window.push_notification(
                                            (NotificationType::Info, "Copied executable path"),
                                            cx,
                                        );
                                    })
                                    .child(exe_copy)
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .py_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.muted_foreground)
                                    .child("Launch command"),
                            )
                            .child(
                                div()
                                    .id("sheet-startup-copy-cmd")
                                    .text_xs()
                                    .font_family(mono)
                                    .text_color(colors.secondary_text)
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(colors.foreground))
                                    .tooltip(|_, cx| {
                                        cx.new(|_| Tooltip::new("Click to copy command line"))
                                            .into()
                                    })
                                    .on_click(move |_, window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            cmd_copy.clone(),
                                        ));
                                        window.push_notification(
                                            (NotificationType::Info, "Copied launch command"),
                                            cx,
                                        );
                                    })
                                    .child(entry.command.clone()),
                            ),
                    )
                    .child(
                        div().pt_3().child(
                            Button::new("sheet-startup-reveal")
                                .secondary()
                                .outline()
                                .w_full()
                                .label("Reveal in Explorer")
                                .on_click(move |_, window, cx| {
                                    let target = open_target.clone();
                                    app_reveal.update(cx, |app, cx| {
                                        app.open_startup_location(&target, window, cx);
                                    });
                                }),
                        ),
                    ),
            )
    });
}
