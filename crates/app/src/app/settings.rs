//! Settings: theme mode, persisted preferences, and settings reset.

use gpui_kit::{
    Context, Window,
    component::{ThemeMode, WindowExt as _, notification::NotificationType},
};

use ophan_settings::{AppSettings, SettingsHost};
use ophan_telemetry::SystemSnapshot;
use ophan_ui::styles::motion::RefreshRate;
use ophan_ui::styles::theme::apply_ophan_theme;

use crate::app::OphanApp;
use ophan_tasks::TasksHost;

impl OphanApp {
    pub(crate) fn current_settings(&self) -> AppSettings {
        AppSettings {
            is_dark: self.is_dark,
            refresh_rate: self.refresh_rate,
            default_view_mode: self.tasks.view_mode,
            show_footer_telemetry: self.show_footer_telemetry,
            opt_options: self.memory.opt_options.clone(),
            auto_opt: self.memory.auto_opt.clone(),
        }
    }

    pub(crate) fn save_settings(&self) {
        let _ = self.current_settings().save();
    }

    pub(crate) fn set_theme_mode(
        &mut self,
        dark: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_dark = dark;
        let mode = if self.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        apply_ophan_theme(mode, Some(window), cx);
        self.save_settings();
        cx.notify();
    }

    pub(crate) fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = AppSettings::default();
        self.refresh_rate = defaults.refresh_rate;
        self.tasks.view_mode = defaults.default_view_mode;
        self.show_footer_telemetry = defaults.show_footer_telemetry;
        self.memory.opt_options = defaults.opt_options.clone();
        self.memory.auto_opt = defaults.auto_opt.clone();
        self.memory.threshold_slider.update(cx, |slider, cx| {
            slider.set_value(defaults.auto_opt.free_ram_threshold_pct, window, cx);
        });
        self.resort_and_rebuild_rows();
        self.set_theme_mode(defaults.is_dark, window, cx);
        window.push_notification(
            (NotificationType::Info, "Restored default Ophan settings"),
            cx,
        );
    }
}

impl SettingsHost for OphanApp {
    fn is_dark(&self) -> bool {
        self.is_dark
    }

    fn refresh_rate(&self) -> RefreshRate {
        self.refresh_rate
    }

    fn show_footer_telemetry(&self) -> bool {
        self.show_footer_telemetry
    }

    fn snapshot(&self) -> &SystemSnapshot {
        &self.snapshot
    }

    fn set_theme_mode(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        OphanApp::set_theme_mode(self, dark, window, cx);
    }

    fn set_refresh_rate(&mut self, rate: RefreshRate) {
        self.refresh_rate = rate;
    }

    fn set_show_footer_telemetry(&mut self, enabled: bool) {
        self.show_footer_telemetry = enabled;
    }

    fn save_settings(&mut self) {
        OphanApp::save_settings(self);
    }

    fn open_reset_settings_modal(&self, window: &mut Window, cx: &mut Context<Self>) {
        crate::app::modals::open_reset_settings_modal(self, window, cx);
    }
}
