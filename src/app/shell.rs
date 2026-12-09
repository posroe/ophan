use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Styled as _, Window, div,
};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use crate::app::{footer_bar::render_footer_bar, shortcuts, title_nav::render_title_nav};
use crate::features::{
    ports::view::render_ports, services::view::render_services, startup::view::render_startup,
    system::view::render_system, tasks::view::render_tasks, telemetry::view::render_telemetry,
};
use crate::shared::styles::motion::LayoutTier;
use crate::shared::styles::theme::OphanColors;

/// Root window layout combining unified TitleBar navigation, active workspace view,
/// keyboard shortcuts, and bottom interactive status bar.
pub fn render_shell(app: &OphanApp, window: &mut Window, cx: &mut Context<OphanApp>) -> AnyElement {
    let colors = OphanColors::current(cx);
    let viewport_w = window.viewport_size().width.as_f32();
    let tier = LayoutTier::from_width(viewport_w.max(400.0));

    let title_nav = render_title_nav(app, &colors, cx);
    let workspace_view = match app.active_workspace {
        Workspace::Tasks => render_tasks(app, tier, cx),
        Workspace::Telemetry => render_telemetry(app, tier, cx),
        Workspace::Ports => render_ports(app, tier, cx),
        Workspace::Services => render_services(app, tier, cx),
        Workspace::Startup => render_startup(app, tier, cx),
        Workspace::System => render_system(app, tier, cx),
    };
    let footer_bar = render_footer_bar(app, &colors, cx);

    div()
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
            shortcuts::handle_key_down(this, ev, window, cx);
        }))
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.background)
        .text_color(colors.foreground)
        .child(title_nav)
        .child(div().flex_1().min_h_0().w_full().child(workspace_view))
        .child(footer_bar)
        .into_any_element()
}
