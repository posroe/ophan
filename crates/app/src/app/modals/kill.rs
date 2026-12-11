use gpui_kit::{
    Context, ParentElement as _, Styled as _, Window,
    component::{
        WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div, px,
};

use crate::app::OphanApp;
use crate::shared::format::format_bytes;
use crate::shared::styles::theme::OphanColors;
use ophan_tasks::TasksHost;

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
