use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
    component::{
        Sizable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        notification::NotificationType,
        scroll::ScrollableElement as _,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use ophan_core::format::{format_bytes, format_percent};
use ophan_core::paths::traces_dir;
use ophan_startup::open_in_explorer;
use ophan_ui::styles::motion::LayoutTier;
use ophan_ui::styles::theme::OphanColors;
use ophan_ui::ui::{SpecCell, render_spec_strip};
use ophan_ui::ui::{TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph};
use ophan_ui::ui::{pick_metric_color, render_section_band};

use crate::TracesHost;

pub fn render_traces_stage<T: TracesHost>(
    app: &T,
    tier: LayoutTier,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<T>,
) -> AnyElement {
    let state = app.traces();
    let wide = tier == LayoutTier::Wide;
    let compact = tier == LayoutTier::Compact;
    let spec_cols = if compact { 2 } else { 4 };
    let live_count = app.recorder().samples.len();
    let saved_count = state.saved_traces.len();

    let is_live_selected = state
        .loaded_trace
        .as_ref()
        .is_some_and(|(label, _)| label == "Live recorder buffer");

    let active_source =
        if app.recorder().is_recording && (state.loaded_trace.is_none() || is_live_selected) {
            Some((
                "Live recording".to_string(),
                app.recorder().started_at.as_deref(),
                app.recorder().samples.as_slice(),
            ))
        } else if let Some((label, doc)) = &state.loaded_trace {
            Some((
                label.clone(),
                doc.started_at.as_deref(),
                doc.samples.as_slice(),
            ))
        } else {
            None
        };

    let status_subtitle = if app.recorder().is_recording {
        let unit = if live_count == 1 { "frame" } else { "frames" };
        format!("Recording active · {live_count} {unit} buffered")
    } else if let Some((ref label, _, frames)) = active_source {
        let unit = if frames.len() == 1 {
            "sample"
        } else {
            "samples"
        };
        format!("Inspecting {label} ({} {unit})", frames.len())
    } else {
        "Capture live CPU, GPU, RAM, disk, and network timelines to JSON".to_string()
    };

    let rec_toggle = if app.recorder().is_recording {
        Button::new("trace-rec-toggle")
            .small()
            .danger()
            .outline()
            .label(format!("Stop recording ({live_count})"))
    } else {
        Button::new("trace-rec-toggle")
            .small()
            .primary()
            .label("Start recording")
    }
    .on_click(cx.listener(|this, _, window, cx| {
        if this.recorder_mut().is_recording {
            this.recorder_mut().stop();
            this.load_live_buffer_trace(cx);
            let count = this.recorder_mut().samples.len();
            let unit = if count == 1 { "frame" } else { "frames" };
            window.push_notification(
                (
                    NotificationType::Info,
                    format!("Recording stopped ({count} {unit})"),
                ),
                cx,
            );
        } else {
            this.traces_mut().loaded_trace = None;
            this.recorder_mut().start();
            window.push_notification((NotificationType::Info, "Telemetry recording started"), cx);
        }
        cx.notify();
    }));

    let control_band = div()
        .w_full()
        .flex_shrink_0()
        .px_6()
        .py_3()
        .bg(colors.surface.opacity(0.28))
        .border_b_1()
        .border_color(colors.border)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .min_w_0()
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded(px(99.0))
                        .flex_shrink_0()
                        .bg(if app.recorder().is_recording {
                            colors.destructive
                        } else {
                            colors.muted_foreground.opacity(0.45)
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(colors.foreground)
                                .child("Flight Recorder"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .truncate()
                                .child(status_subtitle),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(rec_toggle)
                .when(live_count > 0, |this| {
                    this.child(
                        Button::new("trace-export-btn")
                            .small()
                            .secondary()
                            .outline()
                            .label("Export JSON")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.export_flight_trace(window, cx);
                            })),
                    )
                    .child(
                        Button::new("trace-clear-live")
                            .small()
                            .ghost()
                            .label("Clear buffer")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_recorder_buffer(window, cx);
                            })),
                    )
                })
                .child(
                    Button::new("trace-open-dir")
                        .small()
                        .secondary()
                        .outline()
                        .label("Open folder")
                        .on_click(cx.listener(|_, _, window, cx| {
                            let dir = traces_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            if let Err(err) = open_in_explorer(&dir.display().to_string()) {
                                window.push_notification((NotificationType::Error, err), cx);
                            }
                        })),
                )
                .child(
                    Button::new("trace-refresh-files")
                        .small()
                        .secondary()
                        .outline()
                        .label("Refresh")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_saved_traces(cx);
                        })),
                ),
        );

    let show_live_row = app.recorder().is_recording || live_count > 0;
    let live_row_highlighted =
        (app.recorder().is_recording && state.loaded_trace.is_none()) || is_live_selected;

    let library_rows = div()
        .w_full()
        .flex()
        .flex_col()
        .when(show_live_row, |this| {
            let unit = if live_count == 1 { "frame" } else { "frames" };
            let detail = if app.recorder().is_recording {
                format!("Recording · {live_count} {unit}")
            } else {
                format!("{live_count} {unit} buffered")
            };

            this.child(
                div()
                    .id("trace-live-row")
                    .relative()
                    .px_5()
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(colors.border.opacity(0.6))
                    .cursor_pointer()
                    .bg(if live_row_highlighted {
                        colors.accent
                    } else {
                        colors.background
                    })
                    .hover(|s| s.bg(colors.row_hover))
                    .when(live_row_highlighted, |s| {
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
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.load_live_buffer_trace(cx);
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(app.recorder().is_recording, |row| {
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
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(colors.foreground)
                                    .child("Live capture buffer"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(detail),
                    ),
            )
        })
        .when(!show_live_row && state.saved_traces.is_empty(), |this| {
            this.child(
                div()
                    .px_5()
                    .py_6()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("No saved traces yet. Start recording and export JSON to archive a session."),
            )
        })
        .children(state.saved_traces.iter().enumerate().map(|(i, meta)| {
            let active = state
                .loaded_trace
                .as_ref()
                .is_some_and(|(label, _)| label == &meta.file_name);
            let path_load = meta.path.clone();
            let path_del = meta.path.clone();
            let unit = if meta.sample_count == 1 {
                "frame"
            } else {
                "frames"
            };
            let meta_line = match meta.started_at.as_ref() {
                Some(ts) => format!("{} {unit} · {ts}", meta.sample_count),
                None => format!("{} {unit}", meta.sample_count),
            };

            div()
                .id(("trace-file-row", i))
                .relative()
                .px_5()
                .py(px(10.0))
                .border_b_1()
                .border_color(colors.border.opacity(0.6))
                .cursor_pointer()
                .bg(if active {
                    colors.accent
                } else {
                    colors.background
                })
                .hover(|s| s.bg(colors.row_hover))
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
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.load_trace_file(path_load.clone(), window, cx);
                }))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .font_family(mono_font.clone())
                                .text_color(colors.foreground)
                                .truncate()
                                .child(meta.file_name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .truncate()
                                .child(meta_line),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new(("trace-del-btn", i))
                                .small()
                                .ghost()
                                .label("Delete")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.delete_trace_file(path_del.clone(), window, cx);
                                })),
                        ),
                )
        }));

    let replay_meta = active_source.as_ref().map(|(label, _, frames)| {
        let unit = if frames.len() == 1 { "frame" } else { "frames" };
        format!("{label} · {} {unit}", frames.len())
    });

    let replay_content = if let Some((label, started_at, frames)) = active_source {
        let cpu_vals: Vec<f32> = frames.iter().map(|f| f.cpu_pct).collect();
        let gpu_vals: Vec<f32> = frames.iter().map(|f| f.gpu_pct).collect();
        let ram_gb_vals: Vec<f32> = frames
            .iter()
            .map(|f| f.mem_used_bytes as f32 / (1024.0 * 1024.0 * 1024.0))
            .collect();
        let disk_read_vals: Vec<f32> = frames
            .iter()
            .map(|f| (f.disk_read_bps / (1024.0 * 1024.0)) as f32)
            .collect();
        let disk_write_vals: Vec<f32> = frames
            .iter()
            .map(|f| (f.disk_write_bps / (1024.0 * 1024.0)) as f32)
            .collect();
        let net_rx_vals: Vec<f32> = frames
            .iter()
            .map(|f| (f.net_rx_bps / 1024.0) as f32)
            .collect();
        let net_tx_vals: Vec<f32> = frames
            .iter()
            .map(|f| (f.net_tx_bps / 1024.0) as f32)
            .collect();

        let peak_cpu = cpu_vals.iter().copied().fold(0.0f32, f32::max);
        let peak_gpu = gpu_vals.iter().copied().fold(0.0f32, f32::max);
        let peak_ram = frames.iter().map(|f| f.mem_used_bytes).max().unwrap_or(0);
        let peak_procs = frames.iter().map(|f| f.process_count).max().unwrap_or(0);
        let frame_unit = if frames.len() == 1 { "frame" } else { "frames" };

        let summary_strip = render_spec_strip(
            vec![
                SpecCell {
                    label: "Active stream".into(),
                    value: format!("{} {frame_unit}", frames.len()),
                    detail: Some(label),
                    accent: None,
                },
                SpecCell {
                    label: "Peak CPU / GPU".into(),
                    value: format!(
                        "{} / {}",
                        format_percent(peak_cpu),
                        format_percent(peak_gpu)
                    ),
                    detail: Some("Max compute load in capture".into()),
                    accent: Some(pick_metric_color(peak_cpu.max(peak_gpu), colors)),
                },
                SpecCell {
                    label: "Peak physical RAM".into(),
                    value: format_bytes(peak_ram),
                    detail: None,
                    accent: Some(colors.ram_used),
                },
                SpecCell {
                    label: "Peak process count".into(),
                    value: format!("{peak_procs}"),
                    detail: started_at.map(str::to_string),
                    accent: None,
                },
            ],
            spec_cols,
            colors,
        );

        let graph_cpu_gpu = render_telemetry_graph(
            TelemetryGraphConfig {
                title: "CPU & GPU utilization".into(),
                subtitle: format!("{} samples across recorded window", frames.len()),
                primary: TelemetrySeries {
                    label: "CPU".into(),
                    values: cpu_vals,
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "GPU".into(),
                    values: gpu_vals,
                    color: colors.secondary_text,
                }),
                fixed_max: Some(100.0),
                threshold_pct: None,
                height: px(190.0),
                header_right: None,
                unit_formatter: format_percent,
            },
            colors,
        );

        let graph_ram = render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Physical RAM allocated".into(),
                subtitle: "Working memory footprint over capture".into(),
                primary: TelemetrySeries {
                    label: "RAM".into(),
                    values: ram_gb_vals,
                    color: colors.ram_used,
                },
                secondary: None,
                fixed_max: None,
                threshold_pct: None,
                height: px(190.0),
                header_right: None,
                unit_formatter: |gb| format!("{gb:.2} GB"),
            },
            colors,
        );

        let graph_disk = render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Disk throughput".into(),
                subtitle: "Process read & write rates".into(),
                primary: TelemetrySeries {
                    label: "Read".into(),
                    values: disk_read_vals,
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "Write".into(),
                    values: disk_write_vals,
                    color: colors.secondary_text,
                }),
                fixed_max: None,
                threshold_pct: None,
                height: px(190.0),
                header_right: None,
                unit_formatter: |mbps| format!("{mbps:.1} MB/s"),
            },
            colors,
        );

        let graph_network = render_telemetry_graph(
            TelemetryGraphConfig {
                title: "Network throughput".into(),
                subtitle: "Adapter download & upload rates".into(),
                primary: TelemetrySeries {
                    label: "Download".into(),
                    values: net_rx_vals,
                    color: colors.primary,
                },
                secondary: Some(TelemetrySeries {
                    label: "Upload".into(),
                    values: net_tx_vals,
                    color: colors.ram_free,
                }),
                fixed_max: None,
                threshold_pct: None,
                height: px(190.0),
                header_right: None,
                unit_formatter: |kbps| format!("{kbps:.0} KB/s"),
            },
            colors,
        );

        let graphs_grid = if wide {
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .border_r_1()
                                .border_color(colors.border)
                                .child(graph_cpu_gpu),
                        )
                        .child(div().flex_1().min_w_0().child(graph_ram)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .border_r_1()
                                .border_color(colors.border)
                                .child(graph_disk),
                        )
                        .child(div().flex_1().min_w_0().child(graph_network)),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(graph_cpu_gpu)
                .child(graph_ram)
                .child(graph_disk)
                .child(graph_network)
                .into_any_element()
        };

        div()
            .w_full()
            .flex()
            .flex_col()
            .child(summary_strip)
            .child(graphs_grid)
            .into_any_element()
    } else {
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
                    .text_base()
                    .font_semibold()
                    .text_color(colors.foreground)
                    .child("No trace selected"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child("Select a saved JSON trace from the library or start a live Flight Recorder capture to stream CPU, GPU, RAM, disk, and network timelines."),
            )
            .child(
                Button::new("trace-empty-start")
                    .small()
                    .primary()
                    .label("Start recording")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.traces_mut().loaded_trace = None;
                        this.recorder_mut().start();
                        window.push_notification(
                            (NotificationType::Info, "Telemetry recording started"),
                            cx,
                        );
                        cx.notify();
                    })),
            )
            .into_any_element()
    };

    if wide {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .child(control_band)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .child(
                        div()
                            .w(px(300.0))
                            .h_full()
                            .flex_shrink_0()
                            .border_r_1()
                            .border_color(colors.border)
                            .flex()
                            .flex_col()
                            .child(render_section_band(
                                "Trace library",
                                Some(format!("{saved_count} saved")),
                                colors,
                            ))
                            .child(
                                div()
                                    .id("traces-library-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_y_scrollbar()
                                    .child(library_rows),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(render_section_band("Trace replay", replay_meta, colors))
                            .child(
                                div()
                                    .id("traces-replay-scroll")
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_y_scrollbar()
                                    .child(replay_content),
                            ),
                    ),
            )
            .into_any_element()
    } else {
        div()
            .id("traces-stage-scroll")
            .size_full()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .bg(colors.background)
            .child(control_band)
            .child(
                div()
                    .w_full()
                    .border_b_1()
                    .border_color(colors.border)
                    .flex()
                    .flex_col()
                    .child(render_section_band(
                        "Trace library",
                        Some(format!("{saved_count} saved")),
                        colors,
                    ))
                    .child(library_rows),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(render_section_band("Trace replay", replay_meta, colors))
                    .child(replay_content),
            )
            .into_any_element()
    }
}
