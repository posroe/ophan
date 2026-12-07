use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    assets::IconName,
    component::{
        ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::Input,
        notification::NotificationType,
        scroll::ScrollableElement as _,
        switch::Switch,
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::components::spec_strip::{SpecCell, render_spec_strip};
use crate::infra::app_icon::render_process_icon;
use crate::infra::startup::{
    StartupAppEntry, StartupFilter, StartupSortKey, filtered_and_sorted_startup_indices,
};
use crate::infra::telemetry::SortDir;
use crate::pages::render_unsupported;
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Workspace 4: Edge-to-edge Cardless Startup Applications Manager.
pub fn render_startup(
    app: &OphanApp,
    tier: LayoutTier,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let colors = OphanColors::current(cx);
    if !crate::infra::platform::capabilities().startup {
        return render_unsupported("Startup", &colors);
    }
    let mono_font = cx.theme().mono_font_family.clone();
    let is_elevated = app.snapshot.mem_detail.is_elevated;

    let total_count = app.startup_apps.len();
    let enabled_count = app.startup_apps.iter().filter(|a| a.enabled).count();
    let disabled_count = total_count.saturating_sub(enabled_count);
    let system_count = app
        .startup_apps
        .iter()
        .filter(|a| a.source.requires_admin())
        .count();
    let user_count = total_count.saturating_sub(system_count);

    let filtered_indices = filtered_and_sorted_startup_indices(
        &app.startup_apps,
        &app.startup_search_query,
        app.startup_filter,
        app.startup_sort_key,
        app.startup_sort_dir,
    );
    let has_active_filter =
        !app.startup_search_query.trim().is_empty() || app.startup_filter != StartupFilter::All;

    let selected_entry = app
        .selected_startup_id
        .as_deref()
        .and_then(|id| app.startup_apps.iter().find(|e| e.id == id));
    let selected_path = selected_entry.map(|e| {
        if !e.exe_path.is_empty() {
            e.exe_path.clone()
        } else {
            e.command.clone()
        }
    });
    let selected_cmd = selected_entry.map(|e| e.command.clone());

    let compact = tier == LayoutTier::Compact;
    let wide = tier == LayoutTier::Wide;
    let strip_cols = if compact { 2 } else { 4 };

    let sort_header =
        |label: &'static str, key: StartupSortKey, width: gpui_kit::Pixels, align_right: bool| {
            let active = app.startup_sort_key == key;
            let arrow = if active {
                match app.startup_sort_dir {
                    SortDir::Asc => " ↑",
                    SortDir::Desc => " ↓",
                }
            } else {
                ""
            };
            div()
                .id(("startup-sort", key as usize))
                .w(width)
                .flex_shrink_0()
                .when(align_right, |s| s.text_right())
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
                    if this.startup_sort_key == key {
                        this.startup_sort_dir = this.startup_sort_dir.toggled();
                    } else {
                        this.startup_sort_key = key;
                        this.startup_sort_dir = SortDir::Asc;
                    }
                    cx.notify();
                }))
                .child(format!("{label}{arrow}"))
        };

    let main_pane = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(colors.background)
        .flex()
        .flex_col()
        .child(render_spec_strip(
            vec![
                SpecCell {
                    label: "Startup apps".into(),
                    value: format!("{total_count}"),
                    detail: Some("HKCU · HKLM · Startup folders".into()),
                    accent: None,
                },
                SpecCell {
                    label: "Enabled".into(),
                    value: format!("{enabled_count}"),
                    detail: Some("Auto-launch on sign-in".into()),
                    accent: Some(colors.ram_free),
                },
                SpecCell {
                    label: "Disabled".into(),
                    value: format!("{disabled_count}"),
                    detail: Some("Suppressed by StartupApproved".into()),
                    accent: Some(if disabled_count > 0 {
                        colors.ram_standby
                    } else {
                        colors.muted_foreground
                    }),
                },
                SpecCell {
                    label: "Registry & folders".into(),
                    value: format!("{user_count} User · {system_count} System"),
                    detail: Some(if is_elevated {
                        "Elevated · Full control".into()
                    } else {
                        "Standard · User entries editable".into()
                    }),
                    accent: None,
                },
            ],
            strip_cols,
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
                                .child(Input::new(&app.startup_search_input).cleanable(true)),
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
                                .children(StartupFilter::ALL.into_iter().map(|filter| {
                                    let active = app.startup_filter == filter;
                                    div()
                                        .id(("startup-filter", filter as usize))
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
                                            this.startup_filter = filter;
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
                        .when_some(selected_cmd, |this, cmd_val| {
                            this.child(
                                Button::new("startup-copy-cmd-btn")
                                    .small()
                                    .secondary()
                                    .outline()
                                    .label("Copy cmd")
                                    .tooltip("Copy launch command for selected entry")
                                    .on_click(cx.listener(move |_, _, window, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            cmd_val.clone(),
                                        ));
                                        window.push_notification(
                                            (NotificationType::Info, "Copied launch command"),
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .when_some(selected_path, |this, target| {
                            this.child(
                                Button::new("startup-reveal-btn")
                                    .small()
                                    .secondary()
                                    .outline()
                                    .label("Reveal")
                                    .tooltip("Open containing folder in Explorer")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_startup_location(&target, window, cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("startup-refresh-btn")
                                .small()
                                .secondary()
                                .outline()
                                .label("Refresh")
                                .tooltip("Rescan startup registry and folders")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_startup_apps(cx);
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
                .child(sort_header("Application", StartupSortKey::Name, px(220.0), false))
                .child(sort_header("Source", StartupSortKey::Source, px(145.0), false))
                .when(!compact, |this| {
                    this.child(div().flex_1().min_w_0().child("Command"))
                })
                .child(sort_header("Enabled", StartupSortKey::Status, px(76.0), true))
                .when(!wide, |this| {
                    this.child(div().w(px(64.0)).flex_shrink_0())
                }),
        )
        .child(
            div()
                .id("startup-rows-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scrollbar()
                .when(filtered_indices.is_empty(), |this| {
                    this.child(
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
                                            .child("No startup entries match this filter"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(colors.muted_foreground)
                                            .child("Adjust your search query or filter, or rescan startup locations"),
                                    ),
                            )
                            .when(has_active_filter, |this| {
                                this.child(
                                    Button::new("startup-clear-filters")
                                        .small()
                                        .secondary()
                                        .outline()
                                        .label("Clear filters")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_startup_filters(window, cx);
                                        })),
                                )
                            }),
                    )
                })
                .children(filtered_indices.into_iter().enumerate().map(|(row_pos, idx)| {
                    let entry = &app.startup_apps[idx];
                    let is_selected = app.selected_startup_id.as_deref() == Some(entry.id.as_str());
                    let entry_id_sel = entry.id.clone();
                    let entry_id_sw = entry.id.clone();
                    let entry_id_sheet = entry.id.clone();
                    let needs_admin = entry.source.requires_admin() && !is_elevated;

                    let row_bg = if is_selected {
                        colors.accent
                    } else if row_pos % 2 == 1 {
                        colors.table_even
                    } else {
                        colors.background
                    };

                    div()
                        .id(("startup-row", idx))
                        .relative()
                        .w_full()
                        .h(px(40.0))
                        .px_4()
                        .bg(row_bg)
                        .border_b_1()
                        .border_color(colors.border.opacity(0.6))
                        .hover(|s| s.bg(colors.row_hover))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_startup_id = Some(entry_id_sel.clone());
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
                        .child(
                            div()
                                .w(px(220.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(render_process_icon(
                                    entry.icon.clone(),
                                    &entry.name,
                                    20.0,
                                    &colors,
                                ))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(colors.foreground)
                                        .truncate()
                                        .child(entry.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .w(px(145.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(colors.secondary_text)
                                        .truncate()
                                        .child(entry.source.label()),
                                )
                                .when(needs_admin, |this| {
                                    this.child(
                                        div()
                                            .px(px(4.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(colors.primary.opacity(0.14))
                                            .text_xs()
                                            .text_color(colors.primary)
                                            .child("Admin"),
                                    )
                                }),
                        )
                        .when(!compact, |this| {
                            this.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_family(mono_font.clone())
                                    .text_color(colors.muted_foreground)
                                    .truncate()
                                    .child(entry.command.clone()),
                            )
                        })
                        .child(
                            div()
                                .id(("startup-sw-wrap", idx))
                                .w(px(76.0))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_end()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .when(needs_admin, |s| {
                                    s.opacity(0.7).tooltip(|_, cx| {
                                        cx.new(|_| {
                                            Tooltip::new(
                                                "Administrator privileges required to modify system-wide startup entries",
                                            )
                                        })
                                        .into()
                                    })
                                })
                                .child(
                                    Switch::new(("startup-sw", idx))
                                        .checked(entry.enabled)
                                        .on_change(cx.listener(move |this, _, window, cx| {
                                            this.toggle_startup_app(&entry_id_sw, window, cx);
                                        })),
                                ),
                        )
                        .when(!wide, |this| {
                            this.child(
                                div()
                                    .w(px(64.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .child(
                                        Button::new(("startup-insp-btn", idx))
                                            .small()
                                            .ghost()
                                            .label("Inspect")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_startup_sheet(
                                                    entry_id_sheet.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                        })
                })),
        );

    div()
        .size_full()
        .flex()
        .bg(colors.background)
        .child(main_pane)
        .when(wide, |this| {
            this.when_some(selected_entry, |this, entry| {
                this.child(render_startup_inspector(
                    entry,
                    is_elevated,
                    mono_font,
                    &colors,
                    cx,
                ))
            })
        })
        .into_any_element()
}

fn render_startup_inspector(
    entry: &StartupAppEntry,
    is_elevated: bool,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let toggle_id = entry.id.clone();
    let exe_copy = entry.exe_path.clone();
    let cmd_copy = entry.command.clone();

    div()
        .w(px(340.0))
        .h_full()
        .flex_shrink_0()
        .bg(colors.background)
        .border_l_1()
        .border_color(colors.border)
        .child(
            div()
                .id("startup-inspector-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .child(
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
                                .items_center()
                                .gap_3()
                                .min_w_0()
                                .child(render_process_icon(
                                    entry.icon.clone(),
                                    &entry.name,
                                    28.0,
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
                            Button::new("startup-close-inspector")
                                .ghost()
                                .icon(IconName::X)
                                .tooltip("Close inspector (Esc)")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected_startup_id = None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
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
                                            "Approved in StartupApproved"
                                        } else {
                                            "Blocked by StartupApproved"
                                        }),
                                ),
                        )
                        .child(
                            Switch::new("startup-insp-switch")
                                .checked(entry.enabled)
                                .on_change(cx.listener(move |this, _, window, cx| {
                                    this.toggle_startup_app(&toggle_id, window, cx);
                                })),
                        ),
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
                                .id("startup-copy-exe")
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
                                .child(exe_copy)
                                .into_any_element()
                        }),
                )
                .child(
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
                                .child("Launch command"),
                        )
                        .child(
                            div()
                                .id("startup-copy-cmd")
                                .text_xs()
                                .font_family(mono_font)
                                .text_color(colors.secondary_text)
                                .cursor_pointer()
                                .hover(|s| s.text_color(colors.foreground))
                                .tooltip(|_, cx| {
                                    cx.new(|_| Tooltip::new("Click to copy command line"))
                                        .into()
                                })
                                .on_click(cx.listener(move |_, _, window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        cmd_copy.clone(),
                                    ));
                                    window.push_notification(
                                        (NotificationType::Info, "Copied launch command"),
                                        cx,
                                    );
                                }))
                                .child(entry.command.clone()),
                        ),
                ),
        )
        .into_any_element()
}
