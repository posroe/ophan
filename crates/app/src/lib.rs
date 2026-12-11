//! Ophan — cross-platform system monitoring and management, rendered with GPUI.
//!
//! Workspace crates:
//! - `ophan-core`: platform-independent formatting, paths, and sorting.
//! - `ophan-platform`: host OS backends — platform identity, services, GPU, process control.
//! - `ophan-ui`: design system, theme, motion, widgets, and the icon cache.
//! - `ophan-{memory,ports,services,settings,startup,system,tasks,telemetry,traces}`:
//!   one crate per feature, each with its own state, host trait, and view.
//!
//! Layer map of this crate:
//! - [`shared`]: re-exports of the workspace crates plus app-local capability policy.
//! - [`app`]: the `OphanApp` entity, host-trait wiring, window shell, chrome, and modals.
//!
//! Each feature crate owns its state and view behind an `XHost` trait; `app` only
//! implements those traits for `OphanApp` and wires the shell together.

pub mod app;
pub mod shared;
