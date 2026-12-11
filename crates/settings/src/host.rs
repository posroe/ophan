//! What the preferences and system views need from the app that hosts them.

use gpui_kit::{Context, Window};

use ophan_telemetry::SystemSnapshot;
use ophan_ui::styles::motion::RefreshRate;

pub trait SettingsHost: 'static + Sized {
    fn is_dark(&self) -> bool;
    fn refresh_rate(&self) -> RefreshRate;
    fn show_footer_telemetry(&self) -> bool;
    fn snapshot(&self) -> &SystemSnapshot;

    fn set_theme_mode(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>);
    fn set_refresh_rate(&mut self, rate: RefreshRate);
    fn set_show_footer_telemetry(&mut self, enabled: bool);
    fn save_settings(&mut self);
    fn open_reset_settings_modal(&self, window: &mut Window, cx: &mut Context<Self>);
}
