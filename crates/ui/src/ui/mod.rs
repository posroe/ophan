//! Reusable UI: charts and small layout primitives shared across workspaces.

mod section_band;
mod sparkline;
mod spec_strip;
mod telemetry_graph;
mod unsupported;

pub use section_band::{pick_metric_color, render_section_band};
pub use sparkline::render_sparkline;
pub use spec_strip::{SpecCell, render_spec_strip};
pub use telemetry_graph::{TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph};
pub use unsupported::render_unsupported;
