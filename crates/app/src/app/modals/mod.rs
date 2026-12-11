//! Modal dialogs: process termination, the process inspector sheet, settings reset,
//! and the startup entry sheet.

pub mod kill;
pub mod process_sheet;
pub mod reset_settings;
pub mod startup_sheet;

pub use kill::open_kill_modal;
pub use process_sheet::open_process_sheet;
pub use reset_settings::open_reset_settings_modal;
pub use startup_sheet::open_startup_sheet;
