use gpui_kit::{
    AppContext as _, ClipboardItem, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
    component::{
        ActiveTheme as _, StyledExt as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        notification::NotificationType,
        switch::Switch,
        tooltip::Tooltip,
    },
    div, px,
};

use crate::app::OphanApp;
use crate::shared::app_icon::render_process_icon;
use crate::shared::styles::theme::OphanColors;
use ophan_startup::StartupHost;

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
                app.startup.apps.iter().find(|e| e.id == entry_id).cloned(),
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

        sheet.title(entry.name.clone()).size(px(440.0)).child(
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
                                .child(div().text_xs().text_color(colors.muted_foreground).child(
                                    if entry.source.requires_admin() && !is_elevated {
                                        "System entry · Requires Admin"
                                    } else if entry.enabled {
                                        "Enabled at sign-in"
                                    } else {
                                        "Disabled at sign-in"
                                    },
                                )),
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
                                    cx.write_to_clipboard(ClipboardItem::new_string(val.clone()));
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
