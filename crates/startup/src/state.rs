//! Startup workspace state and actions: autostart entries, enable/disable, filtering, selection.

use gpui_kit::{
    Context, Entity, Window,
    component::{WindowExt as _, input::InputState, notification::NotificationType},
};

use ophan_core::sort::SortDir;
use ophan_ui::app_icon::AppIconCache;

use crate::{
    StartupAppEntry, StartupFilter, StartupSortKey, collect_startup_apps,
    filtered_and_sorted_startup_indices, open_in_explorer, set_startup_app_enabled,
};

/// Everything the startup workspace owns, grouped so it can leave the app entity.
pub struct StartupState {
    pub apps: Vec<StartupAppEntry>,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub filter: StartupFilter,
    pub sort_key: StartupSortKey,
    pub sort_dir: SortDir,
    pub selected_id: Option<String>,
    pub icon_cache: AppIconCache,
}

/// What the startup workspace needs from the app that hosts it.
pub trait StartupHost: 'static + Sized {
    fn startup(&self) -> &StartupState;
    fn startup_mut(&mut self) -> &mut StartupState;

    fn is_elevated(&self) -> bool;
    fn open_startup_sheet(&self, entry_id: String, window: &mut Window, cx: &mut Context<Self>);

    fn clear_startup_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.startup_mut();
        state.search_query.clear();
        state.filter = StartupFilter::All;
        state
            .search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn move_startup_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let state = self.startup_mut();
        let indices = filtered_and_sorted_startup_indices(
            &state.apps,
            &state.search_query,
            state.filter,
            state.sort_key,
            state.sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match state
            .selected_id
            .as_deref()
            .and_then(|id| indices.iter().position(|&idx| state.apps[idx].id == id))
        {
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
        state.selected_id = Some(state.apps[entry_idx].id.clone());
        cx.notify();
    }

    fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        let state = self.startup_mut();
        let apps = collect_startup_apps(&mut state.icon_cache);
        state.apps = apps;
        if let Some(id) = &state.selected_id
            && !state.apps.iter().any(|item| &item.id == id)
        {
            state.selected_id = None;
        }
        cx.notify();
    }

    fn toggle_startup_app(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.startup_mut();
        let Some(idx) = state.apps.iter().position(|entry| entry.id == id) else {
            return;
        };
        let next_enabled = !state.apps[idx].enabled;
        let name = state.apps[idx].name.clone();
        match set_startup_app_enabled(&state.apps[idx], next_enabled) {
            Ok(()) => {
                state.apps[idx].enabled = next_enabled;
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

    fn open_startup_location(&self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open_in_explorer(path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }
}
