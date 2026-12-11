//! Memory workspace state and actions: manual/automatic runs, whitelist edits, and history.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Entity, RenderImage, Window,
    component::{
        WindowExt as _, input::InputState, notification::NotificationType, slider::SliderState,
    },
};

use ophan_core::format::format_signed_bytes;

use crate::{
    AutoOptimizeConfig, MemoryDetail, MemoryLabTab, MemoryOptimizer, OptimizeOptions,
    OptimizeReport, OptimizeTrigger,
};

/// A top memory consumer, narrowed to what the memory console renders.
#[derive(Clone)]
pub struct TopRamProcess {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub icon: Option<Arc<RenderImage>>,
}

/// Everything the memory workspace owns, grouped so it can leave the app entity.
pub struct MemoryState {
    pub opt_options: OptimizeOptions,
    pub auto_opt: AutoOptimizeConfig,
    pub threshold_slider: Entity<SliderState>,
    pub whitelist_input: Entity<InputState>,
    pub memory_lab_tab: MemoryLabTab,
    pub is_optimizing: bool,
    pub last_opt_report: Option<OptimizeReport>,
    pub opt_history: Vec<OptimizeReport>,
    pub session_freed_bytes: i64,
    pub last_auto_opt_at: Option<Instant>,
}

/// What the memory workspace needs from the app that hosts it.
pub trait MemoryHost: 'static + Sized {
    fn memory(&self) -> &MemoryState;
    fn memory_mut(&mut self) -> &mut MemoryState;

    fn mem_detail(&self) -> &MemoryDetail;
    fn set_mem_detail(&mut self, detail: MemoryDetail);
    fn global_cpu_pct(&self) -> f32;
    fn top_ram(&self) -> Vec<TopRamProcess>;
    /// Persist the current settings, since the optimizer options live here.
    fn save_settings(&mut self);
    /// Select the host process in Tasks and switch workspace.
    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>);
    fn trim_process(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>);

    fn add_whitelist_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self
            .memory()
            .whitelist_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if raw.is_empty() {
            return;
        }
        if !MemoryOptimizer::is_process_excluded(
            &raw,
            &self.memory().opt_options.excluded_processes,
        ) {
            self.memory_mut()
                .opt_options
                .excluded_processes
                .push(raw.clone());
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
        self.memory()
            .whitelist_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn trigger_optimize(
        &mut self,
        trigger: OptimizeTrigger,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trigger_optimize_with_handle(trigger, Some(window.window_handle()), cx);
    }

    fn trigger_optimize_with_handle(
        &mut self,
        trigger: OptimizeTrigger,
        win_handle: Option<AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        if self.memory().is_optimizing {
            return;
        }
        self.memory_mut().is_optimizing = true;
        if trigger == OptimizeTrigger::Auto {
            self.memory_mut().last_auto_opt_at = Some(Instant::now());
        }
        let options = self.memory().opt_options.clone();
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
                let state = app.memory_mut();
                state.is_optimizing = false;
                if report.freed_bytes > 0 {
                    state.session_freed_bytes += report.freed_bytes;
                }
                state.last_opt_report = Some(report.clone());
                state.opt_history.insert(0, report);
                if state.opt_history.len() > 25 {
                    state.opt_history.truncate(25);
                }
                app.set_mem_detail(MemoryOptimizer::query_memory_detail());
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
