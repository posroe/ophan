use gpui_kit::{
    AnyElement, AppContext as _, Context, ImageSource, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    component::{StyledExt as _, TitleBar, tooltip::Tooltip},
    div, img,
    prelude::FluentBuilder as _,
    px,
};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use crate::shared::platform::{Platform, capabilities, shortcut_modifier_label};
use crate::shared::styles::theme::OphanColors;
use ophan_ports::PortsHost;
use ophan_system::SystemSection;
use ophan_traces::TracesHost;

/// Unified custom window title bar + flush workspace navigation tabs.
pub fn render_title_nav(
    app: &OphanApp,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    TitleBar::new()
        .child(
            div()
                .h_full()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when_some(app.app_icon.clone(), |this, icon| {
                            this.child(
                                img(ImageSource::from(icon))
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .rounded(px(4.0)),
                            )
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(colors.foreground)
                                .child("Ophan"),
                        ),
                )
                .child(div().h_full().flex().items_center().children(
                    Workspace::ALL.into_iter().enumerate().map(|(idx, ws)| {
                        let active = app.active_workspace == ws;
                        let supported = ws.is_supported(capabilities());
                        let shortcut = format!("{}+{}", shortcut_modifier_label(), idx + 1);
                        div()
                            .id(("ws-tab", ws as usize))
                            .relative()
                            .h_full()
                            .px_3()
                            .flex()
                            .items_center()
                            .when(supported, |s| s.cursor_pointer())
                            .text_xs()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .when(active && supported, |s| {
                                s.bg(colors.background).text_color(colors.foreground)
                            })
                            .when(!active, |s| {
                                s.text_color(colors.muted_foreground).when(supported, |s| {
                                    s.hover(|h| h.text_color(colors.foreground))
                                })
                            })
                            .when(!supported, |s| s.opacity(0.5))
                            .tooltip(move |_, cx| {
                                let label = if supported {
                                    format!("Switch to {} ({})", ws.label(), shortcut)
                                } else {
                                    format!(
                                        "{} is not available on {}",
                                        ws.label(),
                                        Platform::current().label()
                                    )
                                };
                                cx.new(|_| Tooltip::new(label)).into()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !supported {
                                    return;
                                }
                                this.active_workspace = ws;
                                match ws {
                                    Workspace::Ports => this.refresh_ports(cx),
                                    Workspace::System
                                        if this.system_section == SystemSection::Traces =>
                                    {
                                        this.refresh_saved_traces(cx);
                                    }
                                    _ => cx.notify(),
                                }
                            }))
                            .child(ws.label())
                    }),
                )),
        )
        .into_any_element()
}
