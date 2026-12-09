//! Settings: theme mode, persisted preferences, and settings reset.

use gpui_kit::{
    Context, Window,
    component::{ThemeMode, WindowExt as _, notification::NotificationType},
};

use crate::features::settings::AppSettings;
use crate::shared::styles::theme::apply_ophan_theme;

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn open_reset_settings_modal(&self, window: &mut Window, cx: &mut Context<Self>) {
        crate::app::modals::open_reset_settings_modal(self, window, cx);
    }

    pub(crate) fn open_startup_sheet(
        &self,
        entry_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::app::modals::open_startup_sheet(self, entry_id, window, cx);
    }
    pub(crate) fn current_settings(&self) -> AppSettings {
        AppSettings {
            is_dark: self.is_dark,
            refresh_rate: self.refresh_rate,
            default_view_mode: self.view_mode,
            show_footer_telemetry: self.show_footer_telemetry,
            opt_options: self.opt_options.clone(),
            auto_opt: self.auto_opt.clone(),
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

    pub(crate) fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_theme_mode(!self.is_dark, window, cx);
    }

    pub(crate) fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = AppSettings::default();
        self.refresh_rate = defaults.refresh_rate;
        self.view_mode = defaults.default_view_mode;
        self.show_footer_telemetry = defaults.show_footer_telemetry;
        self.opt_options = defaults.opt_options.clone();
        self.auto_opt = defaults.auto_opt.clone();
        self.threshold_slider.update(cx, |slider, cx| {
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
