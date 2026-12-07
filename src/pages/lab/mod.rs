mod memory;
mod traces;

use gpui_kit::{AnyElement, Context, SharedString};

use crate::app::OphanApp;
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Render the Memory Console stage inside the unified System workspace.
pub(crate) fn render_memory_stage(
    app: &OphanApp,
    tier: LayoutTier,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    memory::render_memory_stage(app, tier, cx)
}

/// Render the Flight Traces stage inside the unified System workspace.
pub(crate) fn render_traces_stage(
    app: &OphanApp,
    tier: LayoutTier,
    mono_font: SharedString,
    colors: &OphanColors,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    traces::render_traces_stage(app, tier, mono_font, colors, cx)
}
