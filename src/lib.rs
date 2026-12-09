//! Ophan — cross-platform system monitoring and management, rendered with GPUI.
//!
//! Layer map:
//! - [`shared`]: host backends, formatting, styles, and widgets used by every feature.
//! - [`features`]: one module per workspace, each with its own state, data, and view.
//! - [`app`]: the `OphanApp` entity, window shell, chrome, and modal dialogs.
//!
//! Dependencies point inward: `app` assembles features, features use `shared`, and
//! `shared` never reaches back into a feature's view.

pub mod app;
pub mod features;
pub mod shared;
