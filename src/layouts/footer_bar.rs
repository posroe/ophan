use gpui_kit::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
    component::{StyledExt as _, tooltip::Tooltip},
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::infra::format::{format_bytes, format_percent, format_uptime};
use crate::pages::{SystemSection, TelemetryChannel, Workspace};
use crate::styles::theme::OphanColors;

/// Bottom 32px edge-to-edge live status bar: flush hairline cells matching TitleBar geometry.
pub fn render_footer_bar(
    app: &OphanApp,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let mem = &app.snapshot.mem_detail;

    let live_dot_color = if app.paused {
        colors.muted_foreground
    } else {
        colors.ram_free
    };

    let status_label = if app.paused { "Paused" } else { "Live" };
    let cell_divider = colors.border.opacity(0.65);

    let metric_value_color = |pct: f32| {
        if pct >= 80.0 {
            colors.primary
        } else if pct >= 65.0 {
            colors.ram_standby
        } else {
            colors.foreground
        }
    };

    let uptime_value = format_uptime(app.snapshot.uptime_secs);
    let ram_tip = format!("Open System · Memory · {} free", format_bytes(mem.avail_phys));

    let telemetry_cell = |id: &'static str,
                          label: &'static str,
                          value: String,
                          value_color: gpui_kit::Hsla,
                          tip: SharedString,
                          on_click: Box<
                              dyn Fn(&mut OphanApp, &gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut Context<OphanApp>)
                                  + 'static,
                          >| {
        div()
            .id(id)
            .h_full()
            .px_3()
            .border_l_1()
            .border_color(cell_divider)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(|s| s.bg(colors.accent.opacity(0.65)))
            .tooltip(move |_, cx| {
                let text = tip.clone();
                cx.new(|_| Tooltip::new(text)).into()
            })
            .on_click(cx.listener(move |this, ev, window, cx| on_click(this, ev, window, cx)))
            .child(div().text_color(colors.muted_foreground).child(label))
            .child(
                div()
                    .font_medium()
                    .text_color(value_color)
                    .child(value),
            )
    };

    div()
        .h(px(32.0))
        .w_full()
        .flex_shrink_0()
        .bg(colors.sidebar)
        .border_t_1()
        .border_color(colors.border)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .text_xs()
                .child(
                    div()
                        .id("ftr-live-pill")
                        .h_full()
                        .px_3()
                        .border_r_1()
                        .border_color(cell_divider)
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(colors.accent.opacity(0.65)))
                        .tooltip({
                            let paused_tip = if app.paused {
                                "Resume live sampling"
                            } else {
                                "Pause live sampling"
                            };
                            move |_, cx| cx.new(|_| Tooltip::new(paused_tip)).into()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.paused = !this.paused;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded(px(99.0))
                                .bg(live_dot_color),
                        )
                        .child(
                            div()
                                .font_medium()
                                .text_color(if app.paused {
                                    colors.muted_foreground
                                } else {
                                    colors.foreground
                                })
                                .child(status_label),
                        ),
                )
                .child(
                    div()
                        .id("ftr-rate")
                        .h_full()
                        .px_3()
                        .border_r_1()
                        .border_color(cell_divider)
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_color(colors.secondary_text)
                        .hover(|s| {
                            s.bg(colors.accent.opacity(0.65))
                                .text_color(colors.foreground)
                        })
                        .tooltip(|_, cx| {
                            cx.new(|_| {
                                Tooltip::new("Cycle refresh interval (250ms, 500ms, 1.0s, 2.0s)")
                            })
                            .into()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_rate = this.refresh_rate.next();
                            this.save_settings();
                            cx.notify();
                        }))
                        .child(app.refresh_rate.label()),
                )
                .when(app.recorder.is_recording, |this| {
                    this.child(
                        div()
                            .id("ftr-rec-indicator")
                            .h_full()
                            .px_3()
                            .border_r_1()
                            .border_color(cell_divider)
                            .bg(colors.destructive.opacity(0.14))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_color(colors.destructive)
                            .tooltip(|_, cx| {
                                cx.new(|_| Tooltip::new("Open System · Traces")).into()
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_workspace = Workspace::System;
                                this.system_section = SystemSection::Traces;
                                this.refresh_saved_traces(cx);
                            }))
                            .child(
                                div()
                                    .w(px(6.0))
                                    .h(px(6.0))
                                    .rounded(px(99.0))
                                    .bg(colors.destructive),
                            )
                            .child(div().font_medium().child("Rec"))
                            .child(div().child(format!("({})", app.recorder.samples.len()))),
                    )
                })
                .child(
                    div()
                        .id("ftr-privilege")
                        .h_full()
                        .px_3()
                        .border_r_1()
                        .border_color(cell_divider)
                        .flex()
                        .items_center()
                        .tooltip({
                            let priv_tip = if mem.is_elevated {
                                "Running as Administrator — full access to services, startup, and memory stages"
                            } else {
                                "Standard user — some service, startup, and memory stages require Administrator"
                            };
                            move |_, cx| cx.new(|_| Tooltip::new(priv_tip)).into()
                        })
                        .child(if mem.is_elevated {
                            div()
                                .font_medium()
                                .text_color(colors.primary)
                                .child("Admin")
                        } else {
                            div().text_color(colors.muted_foreground).child("Standard")
                        }),
                )
                .child(
                    div()
                        .h_full()
                        .px_3()
                        .border_r_1()
                        .border_color(cell_divider)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(colors.muted_foreground).child("Up"))
                        .child(
                            div()
                                .text_color(colors.secondary_text)
                                .child(uptime_value),
                        ),
                ),
        )
        .when(app.show_footer_telemetry, |this| {
            this.child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .text_xs()
                    .child(telemetry_cell(
                        "ftr-cpu-pill",
                        "CPU",
                        format_percent(app.snapshot.global_cpu_pct),
                        metric_value_color(app.snapshot.global_cpu_pct),
                        "Inspect CPU telemetry".into(),
                        Box::new(|this, _, _, cx| {
                            this.active_workspace = Workspace::Telemetry;
                            this.telemetry_channel = TelemetryChannel::Cpu;
                            cx.notify();
                        }),
                    ))
                    .child(telemetry_cell(
                        "ftr-gpu-pill",
                        "GPU",
                        format_percent(app.snapshot.global_gpu_pct),
                        metric_value_color(app.snapshot.global_gpu_pct),
                        "Inspect GPU telemetry".into(),
                        Box::new(|this, _, _, cx| {
                            this.active_workspace = Workspace::Telemetry;
                            this.telemetry_channel = TelemetryChannel::Gpu;
                            cx.notify();
                        }),
                    ))
                    .child(telemetry_cell(
                        "ftr-ram-pill",
                        "RAM",
                        format!("{:.0}%", mem.used_pct()),
                        metric_value_color(mem.used_pct()),
                        ram_tip.into(),
                        Box::new(|this, _, _, cx| {
                            this.active_workspace = Workspace::System;
                            this.system_section = SystemSection::Memory;
                            cx.notify();
                        }),
                    )),
            )
        })
        .into_any_element()
}
