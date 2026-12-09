use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, FontFeatures, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    assets::IconName,
    component::{
        Disableable as _, Sizable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        notification::NotificationType,
        scroll::ScrollableElement as _,
        switch::Switch,
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::app::OphanApp;
use crate::features::telemetry::ProcessEntry;
use crate::shared::app_icon::render_process_icon;
use crate::shared::format::{format_bytes, format_percent, format_rate, format_uptime};
use crate::shared::platform::capabilities;
use crate::shared::process_control::{ProcessPriority, is_protected_pid};
use crate::shared::styles::theme::OphanColors;

/// Pinned right-hand Process Inspector dock (shown when a process is selected).
pub fn render_process_dock(
    app: &OphanApp,
    proc: &ProcessEntry,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let body = render_dock_process_inspector(app, proc, mono_font, colors, cx);

    div()
        .w(px(360.0))
        .h_full()
        .flex_shrink_0()
        .bg(colors.background)
        .border_l_1()
        .border_color(colors.border)
        .child(
            div()
                .id("tasks-right-dock-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(body),
        )
        .into_any_element()
}

fn render_dock_process_inspector(
    app: &OphanApp,
    proc: &ProcessEntry,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let pid = proc.pid;
    let protected = is_protected_pid(pid);
    let caps = capabilities();
    let total_phys = app.snapshot.mem_detail.total_phys.max(1);
    let ram_pct = (proc.memory_bytes as f64 / total_phys as f64 * 100.0).clamp(0.0, 100.0) as f32;
    let vram_total = app.snapshot.total_vram_total.max(1);
    let vram_pct = if app.snapshot.total_vram_total > 0 {
        (proc.gpu_memory_bytes as f64 / vram_total as f64 * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    };

    let meter_cell = |label: &'static str,
                      value: String,
                      pct: f32,
                      bar_color: gpui_kit::Hsla,
                      border_r: bool,
                      border_b: bool| {
        div()
            .p_3()
            .border_color(colors.border)
            .when(border_r, |s| s.border_r_1())
            .when(border_b, |s| s.border_b_1())
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(colors.foreground)
                            .child(value),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(3.0))
                    .rounded(px(2.0))
                    .bg(colors.secondary)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative((pct / 100.0).clamp(0.0, 1.0)))
                            .bg(bar_color),
                    ),
            )
    };

    let spec_row = |label: &'static str, val: String, border_b: bool| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_4()
            .py_2()
            .when(border_b, |s| {
                s.border_b_1().border_color(colors.border.opacity(0.6))
            })
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(colors.foreground)
                    .child(val),
            )
    };

    let exe_copy = proc.exe_path.clone();
    let cmd_copy = proc.cmd_line.clone();

    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .child(render_process_icon(
                            proc.icon.clone(),
                            &proc.name,
                            32.0,
                            colors,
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
                                        .child(proc.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(format!("PID {pid} · {}", proc.status)),
                                ),
                        ),
                )
                .child(
                    Button::new("dock-close-proc")
                        .ghost()
                        .icon(IconName::X)
                        .tooltip("Close inspector (Esc)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.clear_selection();
                            cx.notify();
                        })),
                ),
        )
        .child({
            let current_prio = app.selected_priority.or(proc.priority);
            let eco_enabled = app.selected_eco_pids.contains(&pid);
            let max_cores = app.snapshot.logical_cores.min(64).max(1);
            let affinity = app.selected_affinity;

            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(colors.border)
                        .child(
                            div()
                                .w_full()
                                .h(px(32.0))
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .p(px(2.0))
                                .bg(colors.surface)
                                .border_1()
                                .border_color(colors.border)
                                .rounded(px(6.0))
                                .children(ProcessPriority::ALL.into_iter().map(|prio| {
                                    let active = current_prio == Some(prio);
                                    div()
                                        .id(("dock-prio", prio.rank() as usize))
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(4.0))
                                        .border_1()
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
                                                .when(!protected, |s| {
                                                    s.hover(|h| h.text_color(colors.foreground))
                                                })
                                        })
                                        .when(protected, |s| s.opacity(0.45))
                                        .when(!protected, |s| {
                                            s.cursor_pointer()
                                                .tooltip(move |_, cx| {
                                                    let text = format!(
                                                        "Set CPU priority to {}",
                                                        prio.label()
                                                    );
                                                    cx.new(|_| Tooltip::new(text)).into()
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.set_selected_priority(
                                                            pid, prio, window, cx,
                                                        );
                                                    },
                                                ))
                                        })
                                        .child(prio.label())
                                })),
                        ),
                )
                .when(caps.efficiency_mode, |this| {
                    this.child(
                        div()
                            .px_4()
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
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(colors.foreground)
                                            .child("Efficiency mode (EcoQoS)"),
                                    )
                                    .child(
                                        div().text_xs().text_color(colors.muted_foreground).child(
                                            "Throttle background CPU frequency & Idle priority",
                                        ),
                                    ),
                            )
                            .child(
                                Switch::new("dock-eco-sw")
                                    .checked(eco_enabled)
                                    .disabled(protected)
                                    .on_change(cx.listener(move |this, val, window, cx| {
                                        this.toggle_efficiency_mode(pid, *val, window, cx);
                                    })),
                            ),
                    )
                })
                .when_some(affinity, |this, aff| {
                    this.child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(colors.muted_foreground)
                                            .child(format!(
                                                "CPU affinity ({}/{} cores)",
                                                (aff.process_mask & aff.system_mask).count_ones(),
                                                aff.system_mask.count_ones()
                                            )),
                                    )
                                    .when(!protected, |s| {
                                        s.child(
                                            Button::new("dock-aff-all")
                                                .small()
                                                .ghost()
                                                .label("All")
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.reset_affinity_all_cores(
                                                            pid, window, cx,
                                                        );
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .child({
                                let tabular_nums =
                                    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .children((0..max_cores).map(|core_idx| {
                                        let bit = 1usize.checked_shl(core_idx as u32).unwrap_or(0);
                                        let allowed = (aff.system_mask & bit) != 0;
                                        let active = (aff.process_mask & bit) != 0;
                                        div()
                                            .id(("dock-aff-core", core_idx))
                                            .px_2()
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .border_1()
                                            .text_xs()
                                            .font_features(tabular_nums.clone())
                                            .when(active, |s| {
                                                s.bg(colors.primary.opacity(0.14))
                                                    .border_color(colors.primary)
                                                    .font_semibold()
                                                    .text_color(colors.primary)
                                            })
                                            .when(!active, |s| {
                                                s.bg(colors.surface)
                                                    .border_color(colors.border)
                                                    .text_color(colors.muted_foreground)
                                            })
                                            .when(protected || !allowed, |s| s.opacity(0.45))
                                            .when(!protected && allowed, |s| {
                                                s.cursor_pointer().on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.toggle_affinity_core(
                                                            pid, core_idx, window, cx,
                                                        );
                                                    },
                                                ))
                                            })
                                            .child(format!("C{core_idx:02}"))
                                    }))
                            }),
                    )
                })
        })
        .child(
            div()
                .w_full()
                .border_b_1()
                .border_color(colors.border)
                .grid()
                .grid_cols(2)
                .child(meter_cell(
                    "CPU",
                    format_percent(proc.cpu_pct),
                    proc.cpu_pct,
                    colors.load_color(proc.cpu_pct),
                    true,
                    true,
                ))
                .child(meter_cell(
                    "GPU",
                    format_percent(proc.gpu_pct),
                    proc.gpu_pct,
                    colors.load_color(proc.gpu_pct),
                    false,
                    true,
                ))
                .child(meter_cell(
                    "RAM",
                    format_bytes(proc.memory_bytes),
                    ram_pct,
                    colors.chart_2,
                    true,
                    false,
                ))
                .child(meter_cell(
                    "VRAM",
                    format_bytes(proc.gpu_memory_bytes),
                    vram_pct,
                    colors.ram_standby,
                    false,
                    false,
                )),
        )
        .child(
            div()
                .w_full()
                .border_b_1()
                .border_color(colors.border)
                .flex()
                .flex_col()
                .child(spec_row(
                    "Disk I/O",
                    format!(
                        "{} R / {} W",
                        format_rate(proc.disk_read_rate),
                        format_rate(proc.disk_write_rate)
                    ),
                    true,
                ))
                .child(spec_row(
                    "Virtual memory",
                    format_bytes(proc.virtual_bytes),
                    true,
                ))
                .child(spec_row("Uptime", format_uptime(proc.run_time_secs), false)),
        )
        .child(
            div()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(colors.border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(colors.muted_foreground)
                                .child("Executable path"),
                        )
                        .when(!proc.exe_path.is_empty(), |s| {
                            let target = exe_copy.clone();
                            s.child(
                                Button::new("dock-open-exe-folder")
                                    .small()
                                    .ghost()
                                    .label("Open folder")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_process_location(&target, window, cx);
                                    })),
                            )
                        }),
                )
                .child(if proc.exe_path.is_empty() {
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("Protected system path")
                        .into_any_element()
                } else {
                    let val = exe_copy.clone();
                    div()
                        .id("dock-copy-exe")
                        .text_xs()
                        .font_family(mono_font.clone())
                        .text_color(colors.secondary_text)
                        .cursor_pointer()
                        .hover(|s| s.text_color(colors.foreground))
                        .tooltip(|_, cx| {
                            cx.new(|_| Tooltip::new("Click to copy executable path"))
                                .into()
                        })
                        .on_click(cx.listener(move |_, _, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(val.clone()));
                            window.push_notification(
                                (NotificationType::Info, "Copied executable path"),
                                cx,
                            );
                        }))
                        .child(proc.exe_path.clone())
                        .into_any_element()
                }),
        )
        .when(!proc.cmd_line.is_empty(), |this| {
            let val = cmd_copy.clone();
            this.child(
                div()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(colors.muted_foreground)
                            .child("Command line"),
                    )
                    .child(
                        div()
                            .id("dock-copy-cmd")
                            .text_xs()
                            .font_family(mono_font.clone())
                            .text_color(colors.secondary_text)
                            .cursor_pointer()
                            .hover(|s| s.text_color(colors.foreground))
                            .tooltip(|_, cx| {
                                cx.new(|_| Tooltip::new("Click to copy command line"))
                                    .into()
                            })
                            .on_click(cx.listener(move |_, _, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(val.clone()));
                                window.push_notification(
                                    (NotificationType::Info, "Copied command line"),
                                    cx,
                                );
                            }))
                            .child(proc.cmd_line.clone()),
                    ),
            )
        })
        .into_any_element()
}
