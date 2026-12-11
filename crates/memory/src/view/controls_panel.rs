use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _,
    component::{
        Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        input::Input,
        slider::Slider,
        switch::Switch,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::{MemoryHost, MemoryLabTab};
use crate::{OptimizeOptions, OptimizeTrigger, StageStatus};
use ophan_core::format::{format_bytes, format_signed_bytes};
use ophan_ui::styles::theme::OphanColors;

pub fn render_tab_body<T: MemoryHost>(
    app: &T,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.memory();
    match state.memory_lab_tab {
        MemoryLabTab::Stages => render_stages_tab(app, colors, cx),
        MemoryLabTab::Automation => render_automation_tab(app, colors, cx),
        MemoryLabTab::Exclusions => render_exclusions_tab(app, mono_font, colors, cx),
        MemoryLabTab::History => render_history_tab(app, colors, cx),
    }
}

fn render_stages_tab<T: MemoryHost>(
    app: &T,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.memory();
    let opts = &state.opt_options;

    let stage_row = |id: &'static str,
                     title: &'static str,
                     desc: &'static str,
                     needs_admin: bool,
                     checked: bool,
                     on_toggle: fn(&mut T, bool)| {
        div()
            .w_full()
            .px_6()
            .py_4()
            .border_b_1()
            .border_color(colors.border.opacity(0.7))
            .flex()
            .items_center()
            .justify_between()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(colors.foreground)
                                    .child(title),
                            )
                            .when(needs_admin, |this| {
                                this.child(
                                    div()
                                        .px_2()
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(colors.surface)
                                        .border_1()
                                        .border_color(colors.border)
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child("Admin"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(desc),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .child(Switch::new(id).checked(checked).on_change(cx.listener(
                        move |this, val, _, cx| {
                            on_toggle(this, *val);
                            this.save_settings();
                            cx.notify();
                        },
                    ))),
            )
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(stage_row(
            "lab-sw-ws",
            "Trim app working sets",
            "Release unused physical pages from running apps while skipping exclusions",
            false,
            opts.trim_working_sets,
            |this, v| this.memory_mut().opt_options.trim_working_sets = v,
        ))
        .child(stage_row(
            "lab-sw-standby",
            "Clear standby cache",
            "Drop cached standby lists held for previously closed programs",
            true,
            opts.purge_standby_list,
            |this, v| this.memory_mut().opt_options.purge_standby_list = v,
        ))
        .child(stage_row(
            "lab-sw-modified",
            "Flush modified pages",
            "Commit dirty memory pages to disk before standby eviction",
            true,
            opts.flush_modified_list,
            |this, v| this.memory_mut().opt_options.flush_modified_list = v,
        ))
        .child(stage_row(
            "lab-sw-syscache",
            "Clear system file cache",
            "Shrink Windows filesystem cache working set bounds",
            true,
            opts.clear_system_file_cache,
            |this, v| this.memory_mut().opt_options.clear_system_file_cache = v,
        ))
        .child(stage_row(
            "lab-sw-combine",
            "Combine identical pages",
            "Deduplicate matching physical memory pages across processes",
            true,
            opts.combine_memory_lists,
            |this, v| this.memory_mut().opt_options.combine_memory_lists = v,
        ))
        .child(stage_row(
            "lab-sw-defrag",
            "Compact fragmented memory",
            "Run a bounded pass up to 256 MB to consolidate free pages",
            false,
            opts.defragment_memory,
            |this, v| this.memory_mut().opt_options.defragment_memory = v,
        ))
        .into_any_element()
}

fn render_automation_tab<T: MemoryHost>(
    app: &T,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.memory();
    let auto = &state.auto_opt;
    let mem = &app.mem_detail();
    let threshold_gb =
        (mem.total_phys as f64 * (auto.free_ram_threshold_pct as f64 / 100.0)) as u64;

    let setting_row = |title: &'static str, desc: &'static str, control: AnyElement| {
        div()
            .w_full()
            .px_6()
            .py_4()
            .border_b_1()
            .border_color(colors.border.opacity(0.7))
            .flex()
            .items_center()
            .justify_between()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(colors.foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(desc),
                    ),
            )
            .child(div().flex_shrink_0().child(control))
    };

    let auto_sw = Switch::new("lab-auto-enabled")
        .checked(auto.enabled)
        .on_change(cx.listener(|this, val, _, cx| {
            this.memory_mut().auto_opt.enabled = *val;
            this.save_settings();
            cx.notify();
        }))
        .into_any_element();

    let idle_sw = Switch::new("lab-auto-cpu-idle")
        .checked(auto.only_when_cpu_idle)
        .on_change(cx.listener(|this, val, _, cx| {
            this.memory_mut().auto_opt.only_when_cpu_idle = *val;
            this.save_settings();
            cx.notify();
        }))
        .into_any_element();

    let cpu_ceil_ctrl = div()
        .h(px(32.0))
        .flex()
        .items_center()
        .gap_1()
        .p(px(2.0))
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .rounded(px(6.0))
        .children([10u32, 15, 25, 40].into_iter().map(|pct| {
            let active = (auto.cpu_idle_threshold_pct - pct as f32).abs() < 0.5;
            div()
                .id(("lab-cpu-idle", pct as usize))
                .h_full()
                .px_2()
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
                    this.memory_mut().auto_opt.cpu_idle_threshold_pct = pct as f32;
                    this.save_settings();
                    cx.notify();
                }))
                .child(format!("{pct}%"))
        }))
        .into_any_element();

    let cooldown_ctrl = div()
        .h(px(32.0))
        .flex()
        .items_center()
        .gap_1()
        .p(px(2.0))
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .rounded(px(6.0))
        .children(
            [(60u64, "1m"), (120, "2m"), (300, "5m"), (600, "10m")]
                .into_iter()
                .map(|(secs, lbl)| {
                    let active = auto.cooldown_secs == secs;
                    div()
                        .id(("lab-cooldown", secs as usize))
                        .h_full()
                        .px_2()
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
                            this.memory_mut().auto_opt.cooldown_secs = secs;
                            this.save_settings();
                            cx.notify();
                        }))
                        .child(lbl)
                }),
        )
        .into_any_element();

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(setting_row(
            "Automatic memory optimization",
            "Run enabled cleanup stages automatically when free RAM drops below the threshold",
            auto_sw,
        ))
        .child(
            div()
                .w_full()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(colors.border.opacity(0.7))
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
                                .text_sm()
                                .font_medium()
                                .text_color(colors.foreground)
                                .child("Free RAM trigger threshold"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(colors.primary)
                                .child(format!(
                                    "{:.0}% ({})",
                                    auto.free_ram_threshold_pct,
                                    format_bytes(threshold_gb)
                                )),
                        ),
                )
                .child(Slider::new(&state.threshold_slider)),
        )
        .child(setting_row(
            "Only run while CPU is idle",
            "Avoids cleanup stalls during games, rendering, or heavy builds",
            idle_sw,
        ))
        .when(auto.only_when_cpu_idle, |this| {
            this.child(setting_row(
                "Idle CPU ceiling",
                "Maximum global CPU utilization permitted for automatic runs",
                cpu_ceil_ctrl,
            ))
        })
        .child(setting_row(
            "Cooldown interval",
            "Minimum delay between consecutive automatic cleanup passes",
            cooldown_ctrl,
        ))
        .child(
            div()
                .w_full()
                .px_6()
                .py_3()
                .text_xs()
                .text_color(colors.muted_foreground)
                .child(format!(
                    "{} · Free RAM {:.1}% · CPU {:.1}%",
                    if auto.enabled { "Armed" } else { "Disarmed" },
                    mem.free_pct(),
                    app.global_cpu_pct()
                )),
        )
        .into_any_element()
}

fn render_exclusions_tab<T: MemoryHost>(
    app: &T,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.memory();
    let exclusions = &state.opt_options.excluded_processes;

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(colors.border)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&state.whitelist_input)))
                        .child(
                            Button::new("lab-wl-add")
                                .small()
                                .secondary()
                                .outline()
                                .label("Add")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.add_whitelist_entry(window, cx);
                                })),
                        )
                        .child(
                            Button::new("lab-wl-reset")
                                .small()
                                .ghost()
                                .label("Reset defaults")
                                .tooltip("Restore default exclusion list")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.memory_mut().opt_options.excluded_processes =
                                        OptimizeOptions::default_exclusions();
                                    this.save_settings();
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("Processes listed here are skipped during working set trimming (case-insensitive)"),
                ),
        )
        .child(if exclusions.is_empty() {
            div()
                .w_full()
                .px_6()
                .py_8()
                .text_sm()
                .text_color(colors.muted_foreground)
                .child("No excluded processes — all non-system apps will be trimmed")
                .into_any_element()
        } else {
            div()
                .w_full()
                .px_6()
                .py_4()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(exclusions.iter().enumerate().map(|(i, name)| {
                    let proc_name = name.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .pl_3()
                        .pr_1()
                        .py_1()
                        .bg(colors.surface)
                        .border_1()
                        .border_color(colors.border)
                        .rounded(px(4.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(mono_font.clone())
                                .text_color(colors.foreground)
                                .child(proc_name.clone()),
                        )
                        .child(
                            div()
                                .id(("lab-wl-del", i))
                                .w(px(24.0))
                                .h(px(24.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(4.0))
                                .text_sm()
                                .text_color(colors.muted_foreground)
                                .cursor_pointer()
                                .hover(|s| s.bg(colors.accent).text_color(colors.destructive))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.memory_mut().opt_options
                                        .excluded_processes
                                        .retain(|x| x != &proc_name);
                                    this.save_settings();
                                    cx.notify();
                                }))
                                .child("×"),
                        )
                }))
                .into_any_element()
        })
        .into_any_element()
}

fn render_history_tab<T: MemoryHost>(
    app: &T,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.memory();
    if state.opt_history.is_empty() {
        div()
            .w_full()
            .px_6()
            .py_10()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_semibold()
                            .text_color(colors.foreground)
                            .child("No cleanup runs recorded in this session"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .child("Run a cleanup pass to log freed memory and per-stage results"),
                    ),
            )
            .child(
                Button::new("lab-hist-run-now")
                    .small()
                    .secondary()
                    .outline()
                    .label("Reclaim memory now")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.trigger_optimize(OptimizeTrigger::Manual, window, cx);
                    })),
            )
            .into_any_element()
    } else {
        div()
            .w_full()
            .flex()
            .flex_col()
            .children(state.opt_history.iter().take(12).map(|rep| {
                div()
                    .px_6()
                    .py_3()
                    .border_b_1()
                    .border_color(colors.border.opacity(0.6))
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
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .text_color(colors.foreground)
                                            .child(rep.timestamp.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_color(colors.secondary_text)
                                            .child(rep.trigger.label()),
                                    )
                                    .child(div().text_color(colors.muted_foreground).child(
                                        format!(
                                            "{} trimmed · {} ms",
                                            rep.trimmed_processes, rep.duration_ms
                                        ),
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(if rep.freed_bytes >= 0 {
                                        colors.ram_free
                                    } else {
                                        colors.muted_foreground
                                    })
                                    .child(format_signed_bytes(rep.freed_bytes)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(rep.stages.iter().map(|st| {
                                let (sym, st_color) = match st.status {
                                    StageStatus::Succeeded => ("✓", colors.ram_free),
                                    StageStatus::NeedsAdmin => ("!", colors.ram_standby),
                                    StageStatus::Skipped => ("–", colors.muted_foreground),
                                    StageStatus::Failed => ("×", colors.destructive),
                                };
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(colors.surface)
                                    .text_xs()
                                    .text_color(st_color)
                                    .child(format!("{sym} {}: {}", st.name, st.status.label()))
                            })),
                    )
            }))
            .into_any_element()
    }
}
