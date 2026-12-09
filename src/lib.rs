//! Ophan — cross-platform system monitoring and management, rendered with GPUI.
//!
//! Layer map:
//! - [`infra`]: host data and OS backends. No GPUI view code beyond icon images.
//! - [`app`]: the `OphanApp` entity. State plus actions, split by workspace.
//! - [`pages`]: one renderer per workspace, assembled from components and layouts.
//! - [`components`]: reusable widgets such as the process table and graphs.
//! - [`layouts`]: window chrome, shell, modal dialogs, and keyboard bindings.
//! - [`styles`]: theme tokens, motion constants, and responsive layout tiers.
//!
//! Dependencies point downward: pages and layouts use `app` and `infra`; `infra`
//! never renders a page; `styles` is shared by everything.

pub mod app;
pub mod components;
pub mod infra;
pub mod layouts;
pub mod pages;
pub mod styles;
