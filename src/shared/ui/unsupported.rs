//! Full-stage notice for a feature with no backend on the current platform.

use gpui_kit::{AnyElement, IntoElement, ParentElement as _, Styled as _, div};

use crate::shared::platform::Platform;
use crate::shared::styles::theme::OphanColors;

pub fn render_unsupported(area: &str, colors: &OphanColors) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(colors.muted_foreground)
        .child(format!(
            "{area} is not available on {}",
            Platform::current().label()
        ))
        .into_any_element()
}
