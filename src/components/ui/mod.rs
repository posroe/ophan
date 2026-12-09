//! Reusable UI: charts and small layout primitives shared across workspaces.

mod sparkline;
mod spec_strip;
mod telemetry_graph;

pub use sparkline::render_sparkline;
pub use spec_strip::{SpecCell, render_spec_strip};
pub use telemetry_graph::{TelemetryGraphConfig, TelemetrySeries, render_telemetry_graph};
