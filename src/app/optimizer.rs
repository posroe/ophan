//! Memory optimizer: manual/automatic runs, whitelist edits, and result history.

use std::time::Instant;

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use crate::infra::format::format_signed_bytes;
use crate::infra::memory_optimizer::{MemoryOptimizer, OptimizeTrigger};

use super::OphanApp;

impl OphanApp {
    pub(crate) fn add_whitelist_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.whitelist_input.read(cx).value().trim().to_string();
        if raw.is_empty() {
            return;
        }
        if !MemoryOptimizer::is_process_excluded(&raw, &self.opt_options.excluded_processes) {
            self.opt_options.excluded_processes.push(raw.clone());
            self.save_settings();
            window.push_notification(
                (
                    NotificationType::Success,
                    format!("Added {raw} to exclusions"),
                ),
                cx,
            );
        } else {
            window.push_notification(
                (NotificationType::Info, format!("{raw} is already excluded")),
                cx,
            );
        }
        self.whitelist_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn trigger_optimize(
        &mut self,
        trigger: OptimizeTrigger,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trigger_optimize_with_handle(trigger, Some(window.window_handle()), cx);
    }

    pub(super) fn trigger_optimize_with_handle(
        &mut self,
        trigger: OptimizeTrigger,
        win_handle: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        if self.is_optimizing {
            return;
        }
        self.is_optimizing = true;
        if trigger == OptimizeTrigger::Auto {
            self.last_auto_opt_at = Some(Instant::now());
        }
        let options = self.opt_options.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { MemoryOptimizer::run(&options, trigger) })
                .await;

            let summary = format!(
                "Cleaned {} across {} processes",
                format_signed_bytes(report.freed_bytes),
                report.trimmed_processes
            );

            let _ = this.update(cx, |app, cx| {
                app.is_optimizing = false;
                if report.freed_bytes > 0 {
                    app.session_freed_bytes += report.freed_bytes;
                }
                app.snapshot.mem_detail = MemoryOptimizer::query_memory_detail();
                app.last_opt_report = Some(report.clone());
                app.opt_history.insert(0, report);
                if app.opt_history.len() > 25 {
                    app.opt_history.truncate(25);
                }
                cx.notify();
            });

            if let Some(handle) = win_handle {
                let _ = cx.update_window(handle, |_, window, cx| {
                    window.push_notification((NotificationType::Success, summary), cx);
                });
            }
        })
        .detach();
    }
}
