//! Services workspace: service refresh, control actions, filtering, and selection.

use gpui_kit::{
    AppContext as _, Context, ScrollStrategy, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use crate::features::services::{
    ServiceFilter, collect_services, filtered_and_sorted_service_indices, restart_service,
    start_service, stop_service,
};

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn refresh_services(&mut self, cx: &mut Context<Self>) {
        if self.services_busy {
            return;
        }
        self.services_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async { collect_services() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.services = list;
                app.services_busy = false;
                if let Some(name) = &app.selected_service_name
                    && !app.services.iter().any(|s| &s.name == name)
                {
                    app.selected_service_name = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn clear_services_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.services_search_query.clear();
        self.services_filter = ServiceFilter::All;
        self.services_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn control_service(
        &mut self,
        name: String,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.services_busy {
            return;
        }
        self.services_busy = true;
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
                app.services = refreshed;
                app.services_busy = false;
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

    pub(crate) fn move_service_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let indices = filtered_and_sorted_service_indices(
            &self.services,
            &self.services_search_query,
            self.services_filter,
            self.services_sort_key,
            self.services_sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match self.selected_service_name.as_deref().and_then(|name| {
            indices
                .iter()
                .position(|&idx| self.services[idx].name == name)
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
        self.selected_service_name = Some(self.services[target_idx].name.clone());
        self.services_scroll_handle
            .scroll_to_item(next_pos, ScrollStrategy::Nearest);
        cx.notify();
    }
}
