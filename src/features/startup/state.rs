//! Startup workspace: autostart entries, enable/disable, filtering, and selection.

use gpui_kit::{
    Context, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use crate::features::startup::{
    StartupFilter, collect_startup_apps, filtered_and_sorted_startup_indices, open_in_explorer,
    set_startup_app_enabled,
};

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn clear_startup_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.startup_search_query.clear();
        self.startup_filter = StartupFilter::All;
        self.startup_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }
    pub(crate) fn move_startup_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let indices = filtered_and_sorted_startup_indices(
            &self.startup_apps,
            &self.startup_search_query,
            self.startup_filter,
            self.startup_sort_key,
            self.startup_sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match self.selected_startup_id.as_deref().and_then(|id| {
            indices
                .iter()
                .position(|&idx| self.startup_apps[idx].id == id)
        }) {
            Some(cur) => (cur as isize + delta).clamp(0, (indices.len() - 1) as isize) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    indices.len() - 1
                }
            }
        };
        let entry_idx = indices[next_pos];
        self.selected_startup_id = Some(self.startup_apps[entry_idx].id.clone());
        cx.notify();
    }
    pub(crate) fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        self.startup_apps = collect_startup_apps(&mut self.startup_icon_cache);
        if let Some(id) = &self.selected_startup_id
            && !self.startup_apps.iter().any(|item| &item.id == id)
        {
            self.selected_startup_id = None;
        }
        cx.notify();
    }

    pub(crate) fn toggle_startup_app(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.startup_apps.iter().position(|entry| entry.id == id) else {
            return;
        };
        let next_enabled = !self.startup_apps[idx].enabled;
        let name = self.startup_apps[idx].name.clone();
        match set_startup_app_enabled(&self.startup_apps[idx], next_enabled) {
            Ok(()) => {
                self.startup_apps[idx].enabled = next_enabled;
                let verb = if next_enabled { "Enabled" } else { "Disabled" };
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!("{verb} startup launch for {name}"),
                    ),
                    cx,
                );
            }
            Err(err) => {
                window.push_notification((NotificationType::Error, err), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn open_startup_location(
        &self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = open_in_explorer(path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }
}
