//! Cross-cutting pieces the app composes from the workspace crates.

pub mod platform;

pub use ophan_core::{format, paths, sort};
pub use ophan_platform::{gpu, process_control};
pub use ophan_ui::{app_icon, styles, ui};
