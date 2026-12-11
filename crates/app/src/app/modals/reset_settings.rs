use gpui_kit::{
    Context, ParentElement as _, Styled as _, Window,
    component::{
        WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div, px,
};

use crate::app::OphanApp;
use crate::shared::styles::theme::OphanColors;

pub fn open_reset_settings_modal(_app: &OphanApp, window: &mut Window, cx: &mut Context<OphanApp>) {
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
