//! Task workspace: process selection, process controls, and kill dialogs.

use gpui_kit::{
    Context, ScrollStrategy, Window,
    component::{WindowExt as _, notification::NotificationType},
};

use crate::features::startup::open_in_explorer;
use crate::features::telemetry::ProcessFilterMode;
use crate::shared::format::format_bytes;
use crate::shared::process_control::{
    ProcessAffinityInfo, ProcessPriority, get_priority_class, get_process_affinity, resume_process,
    set_efficiency_mode, set_priority_class, set_process_affinity, suspend_process,
    terminate_process, terminate_process_tree, trim_single_process,
};

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn select_process(
        &mut self,
        pid: u32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_pid = Some(pid);
        self.selected_priority = get_priority_class(pid);
        self.selected_affinity = get_process_affinity(pid);
        if self.pinned_order.is_empty() {
            self.capture_pinned_order();
        }
        cx.notify();
    }

    pub(crate) fn toggle_affinity_core(
        &mut self,
        pid: u32,
        core_idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(info) = self.selected_affinity.or_else(|| get_process_affinity(pid)) else {
            return;
        };
        let bit = 1usize.checked_shl(core_idx as u32).unwrap_or(0);
        if bit == 0 || (info.system_mask & bit) == 0 {
            return;
        }
        let next_mask = info.process_mask ^ bit;
        if next_mask == 0 {
            window.push_notification(
                (
                    NotificationType::Warning,
                    "At least one CPU core must stay enabled",
                ),
                cx,
            );
            return;
        }
        match set_process_affinity(pid, next_mask) {
            Ok(()) => {
                self.selected_affinity = Some(ProcessAffinityInfo {
                    process_mask: next_mask,
                    system_mask: info.system_mask,
                });
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub(crate) fn reset_affinity_all_cores(
        &mut self,
        pid: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(info) = self.selected_affinity.or_else(|| get_process_affinity(pid)) else {
            return;
        };
        match set_process_affinity(pid, info.system_mask) {
            Ok(()) => {
                self.selected_affinity = Some(ProcessAffinityInfo {
                    process_mask: info.system_mask,
                    system_mask: info.system_mask,
                });
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!("Reset CPU affinity for PID {pid}"),
                    ),
                    cx,
                );
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub(crate) fn toggle_efficiency_mode(
        &mut self,
        pid: u32,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match set_efficiency_mode(pid, enabled) {
            Ok(()) => {
                let target_prio = if enabled {
                    self.selected_eco_pids.insert(pid);
                    ProcessPriority::Idle
                } else {
                    self.selected_eco_pids.remove(&pid);
                    ProcessPriority::Normal
                };
                self.selected_priority = Some(target_prio);
                for p in &mut self.snapshot.processes {
                    if p.pid == pid {
                        p.priority = Some(target_prio);
                        break;
                    }
                }
                self.rebuild_process_rows();
                window.push_notification(
                    (
                        NotificationType::Success,
                        if enabled {
                            format!("Enabled Efficiency Mode (EcoQoS) for PID {pid}")
                        } else {
                            format!("Disabled Efficiency Mode for PID {pid}")
                        },
                    ),
                    cx,
                );
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub(crate) fn open_process_location(
        &self,
        exe_path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(err) = open_in_explorer(exe_path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }

    pub(crate) fn clear_process_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_query.clear();
        self.filter_mode = ProcessFilterMode::All;
        self.search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.resort_and_rebuild_rows();
        cx.notify();
    }

    pub(crate) fn trim_process_ws(
        &mut self,
        pid: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match trim_single_process(pid) {
            Ok(freed) => {
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!(
                            "Trimmed working set for PID {pid}, freed {}",
                            format_bytes(freed)
                        ),
                    ),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn set_selected_priority(
        &mut self,
        pid: u32,
        priority: ProcessPriority,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match set_priority_class(pid, priority) {
            Ok(()) => {
                self.selected_priority = Some(priority);
                for p in &mut self.snapshot.processes {
                    if p.pid == pid {
                        p.priority = Some(priority);
                        break;
                    }
                }
                self.rebuild_process_rows();
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!("PID {pid} priority set to {}", priority.label()),
                    ),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn suspend_selected_process(
        &mut self,
        pid: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match suspend_process(pid) {
            Ok(()) => {
                window.push_notification(
                    (NotificationType::Info, format!("Suspended PID {pid}")),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn resume_selected_process(
        &mut self,
        pid: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match resume_process(pid) {
            Ok(()) => {
                window.push_notification(
                    (NotificationType::Success, format!("Resumed PID {pid}")),
                    cx,
                );
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn kill_selected_process(
        &mut self,
        pid: u32,
        tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let res = if tree {
            let pairs: Vec<(u32, Option<u32>)> = self
                .snapshot
                .processes
                .iter()
                .map(|p| (p.pid, p.parent_pid))
                .collect();
            terminate_process_tree(pid, &pairs).map(|n| format!("Ended {n} processes"))
        } else {
            terminate_process(pid).map(|()| format!("Ended PID {pid}"))
        };

        match res {
            Ok(msg) => {
                self.clear_selection();
                window.push_notification((NotificationType::Success, msg), cx);
            }
            Err(e) => {
                window.push_notification((NotificationType::Error, e), cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn open_kill_modal(
        &self,
        pid: u32,
        name: String,
        mem_bytes: u64,
        is_tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::app::modals::open_kill_modal(self, pid, name, mem_bytes, is_tree, window, cx);
    }

    pub(crate) fn open_process_sheet(
        &mut self,
        pid: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::app::modals::open_process_sheet(self, pid, window, cx);
    }
    pub(crate) fn move_process_selection(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.cached_rows.len();
        if len == 0 {
            return;
        }
        let next_idx = match self
            .selected_pid
            .and_then(|pid| self.cached_rows.iter().position(|r| r.entry.pid == pid))
        {
            Some(cur) => (cur as isize + delta).clamp(0, (len - 1) as isize) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    len - 1
                }
            }
        };
        let next_pid = self.cached_rows[next_idx].entry.pid;
        self.process_scroll_handle
            .scroll_to_item(next_idx, ScrollStrategy::Nearest);
        self.select_process(next_pid, window, cx);
    }
}
