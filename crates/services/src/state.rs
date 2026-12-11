//! Services workspace state and actions: service refresh, control, filtering, and selection.

use gpui_kit::{
    AppContext as _, Context, Entity, ScrollStrategy, UniformListScrollHandle, Window,
    component::{WindowExt as _, input::InputState, notification::NotificationType},
};

use ophan_core::sort::SortDir;

use crate::{
    ServiceEntry, ServiceFilter, ServiceSortKey, collect_services,
    filtered_and_sorted_service_indices, restart_service, start_service, stop_service,
};

/// Everything the services workspace owns, grouped so it can leave the app entity.
pub struct ServicesState {
    pub services: Vec<ServiceEntry>,
    pub busy: bool,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub filter: ServiceFilter,
    pub sort_key: ServiceSortKey,
    pub sort_dir: SortDir,
    pub selected_name: Option<String>,
    pub scroll_handle: UniformListScrollHandle,
}

/// What the services workspace needs from the app that hosts it.
pub trait ServicesHost: 'static + Sized {
    fn services(&self) -> &ServicesState;
    fn services_mut(&mut self) -> &mut ServicesState;

    /// Whether Ophan is elevated, so control buttons can explain failures.
    fn is_elevated(&self) -> bool;
    /// Select the host process in Tasks and switch workspace.
    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>);

    fn refresh_services(&mut self, cx: &mut Context<Self>) {
        if self.services().busy {
            return;
        }
        self.services_mut().busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async { collect_services() })
                .await;
            let _ = this.update(cx, |app, cx| {
                let state = app.services_mut();
                state.services = list;
                state.busy = false;
                if let Some(name) = &state.selected_name
                    && !state.services.iter().any(|s| &s.name == name)
                {
                    state.selected_name = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn clear_services_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.services_mut();
        state.search_query.clear();
        state.filter = ServiceFilter::All;
        state
            .search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn control_service(
        &mut self,
        name: String,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.services().busy {
            return;
        }
        self.services_mut().busy = true;
        let handle = window.window_handle();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let svc_name = name.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let res = match action {
                        "start" => start_service(&svc_name),
                        "stop" => stop_service(&svc_name),
                        _ => restart_service(&svc_name),
                    };
                    let refreshed = collect_services();
                    (res, refreshed)
                })
                .await;

            let (res, refreshed) = result;
            let _ = this.update(cx, |app, cx| {
                let state = app.services_mut();
                state.services = refreshed;
                state.busy = false;
                cx.notify();
            });
            let _ = cx.update_window(handle, |_, window, cx| match res {
                Ok(()) => window.push_notification(
                    (
                        NotificationType::Success,
                        format!("Service '{name}' {action} completed"),
                    ),
                    cx,
                ),
                Err(err) => window.push_notification((NotificationType::Error, err), cx),
            });
        })
        .detach();
    }

    fn move_service_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let state = self.services_mut();
        let indices = filtered_and_sorted_service_indices(
            &state.services,
            &state.search_query,
            state.filter,
            state.sort_key,
            state.sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match state.selected_name.as_deref().and_then(|name| {
            indices
                .iter()
                .position(|&idx| state.services[idx].name == name)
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
        let target_idx = indices[next_pos];
        state.selected_name = Some(state.services[target_idx].name.clone());
        state
            .scroll_handle
            .scroll_to_item(next_pos, ScrollStrategy::Nearest);
        cx.notify();
    }
}
