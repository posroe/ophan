//! Task workspace: process selection, process controls, and kill dialogs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::{
    Context, Entity, ScrollStrategy, UniformListScrollHandle, Window,
    component::{WindowExt as _, input::InputState, notification::NotificationType},
};

use ophan_core::format::format_bytes;
use ophan_core::sort::SortDir;
use ophan_platform::process_control::{
    ProcessAffinityInfo, ProcessPriority, get_priority_class, get_process_affinity, resume_process,
    set_efficiency_mode, set_priority_class, set_process_affinity, suspend_process,
    terminate_process, terminate_process_tree, trim_single_process,
};
use ophan_startup::open_in_explorer;
use ophan_telemetry::{
    DisplayProcessRow, ProcessEntry, ProcessFilterMode, ProcessSortKey, ProcessViewMode,
    SystemSnapshot, TelemetryChannel, TelemetryHost, build_display_rows,
};

/// Everything the task workspace owns, grouped so it can leave the app entity.
pub struct TasksState {
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub view_mode: ProcessViewMode,
    pub filter_mode: ProcessFilterMode,
    pub sort_key: ProcessSortKey,
    pub sort_dir: SortDir,
    pub expanded_pids: HashSet<u32>,
    pub selected_pid: Option<u32>,
    pub selected_priority: Option<ProcessPriority>,
    pub selected_affinity: Option<ProcessAffinityInfo>,
    pub selected_eco_pids: HashSet<u32>,
    pub pinned_order: HashMap<u32, usize>,
    pub cached_rows: Arc<Vec<DisplayProcessRow>>,
    pub cached_top_ram: Vec<ProcessEntry>,
    pub process_scroll_handle: UniformListScrollHandle,
}

impl TasksState {
    pub fn new(
        search_input: Entity<InputState>,
        view_mode: ProcessViewMode,
        cached_top_ram: Vec<ProcessEntry>,
    ) -> Self {
        Self {
            search_input,
            search_query: String::new(),
            view_mode,
            filter_mode: ProcessFilterMode::All,
            sort_key: ProcessSortKey::Cpu,
            sort_dir: SortDir::Desc,
            expanded_pids: HashSet::new(),
            selected_pid: None,
            selected_priority: None,
            selected_affinity: None,
            selected_eco_pids: HashSet::new(),
            pinned_order: HashMap::new(),
            cached_rows: Arc::new(Vec::new()),
            cached_top_ram,
            process_scroll_handle: UniformListScrollHandle::new(),
        }
    }
}

/// What the task workspace needs from the app that hosts it.
pub trait TasksHost: TelemetryHost + 'static + Sized {
    fn tasks(&self) -> &TasksState;
    fn tasks_mut(&mut self) -> &mut TasksState;
    fn snapshot_mut(&mut self) -> &mut SystemSnapshot;

    /// App-level hooks: modals, workspace navigation, and cross-workspace selection.
    fn open_kill_modal(
        &self,
        pid: u32,
        name: String,
        mem_bytes: u64,
        is_tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    );
    fn open_process_sheet(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>);
    fn open_telemetry(&mut self, channel: TelemetryChannel);

    fn select_process(&mut self, pid: u32, _window: &mut Window, cx: &mut Context<Self>) {
        let priority = get_priority_class(pid);
        let affinity = get_process_affinity(pid);
        let needs_pin = {
            let state = self.tasks_mut();
            state.selected_pid = Some(pid);
            state.selected_priority = priority;
            state.selected_affinity = affinity;
            state.pinned_order.is_empty()
        };
        if needs_pin {
            self.capture_pinned_order();
        }
        cx.notify();
    }

    fn capture_pinned_order(&mut self) {
        let state = self.tasks_mut();
        state.pinned_order.clear();
        for (idx, row) in state.cached_rows.iter().enumerate() {
            state.pinned_order.insert(row.entry.pid, idx);
        }
    }

    fn clear_selection(&mut self) {
        let state = self.tasks_mut();
        state.selected_pid = None;
        state.selected_priority = None;
        state.selected_affinity = None;
        state.pinned_order.clear();
        self.rebuild_process_rows();
    }

    fn resort_and_rebuild_rows(&mut self) {
        self.tasks_mut().pinned_order.clear();
        self.rebuild_process_rows();
        if self.tasks().selected_pid.is_some() {
            self.capture_pinned_order();
        }
    }

    fn rebuild_process_rows(&mut self) {
        let (query, filter, key, dir, mode, expanded, pinned) = {
            let state = self.tasks();
            (
                state.search_query.clone(),
                state.filter_mode,
                state.sort_key,
                state.sort_dir,
                state.view_mode,
                state.expanded_pids.clone(),
                (!state.pinned_order.is_empty()).then(|| state.pinned_order.clone()),
            )
        };
        let rows = build_display_rows(
            &self.snapshot().processes,
            &query,
            filter,
            key,
            dir,
            mode,
            &expanded,
            pinned.as_ref(),
        );
        self.tasks_mut().cached_rows = Arc::new(rows);
    }

    fn rebuild_snapshot_caches(&mut self) {
        let mut ram_idx: Vec<usize> = self
            .snapshot()
            .processes
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.pid > 4).then_some(i))
            .collect();
        {
            let procs = &self.snapshot().processes;
            ram_idx.sort_by(|&a, &b| procs[b].memory_bytes.cmp(&procs[a].memory_bytes));
        }
        ram_idx.truncate(8);
        let procs = &self.snapshot().processes;
        let top_ram: Vec<ProcessEntry> = ram_idx.iter().map(|&i| procs[i].clone()).collect();
        self.tasks_mut().cached_top_ram = top_ram;
        self.rebuild_process_rows();
    }

    fn toggle_affinity_core(
        &mut self,
        pid: u32,
        core_idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(info) = self
            .tasks()
            .selected_affinity
            .or_else(|| get_process_affinity(pid))
        else {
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
                self.tasks_mut().selected_affinity = Some(ProcessAffinityInfo {
                    process_mask: next_mask,
                    system_mask: info.system_mask,
                });
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    fn reset_affinity_all_cores(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(info) = self
            .tasks()
            .selected_affinity
            .or_else(|| get_process_affinity(pid))
        else {
            return;
        };
        match set_process_affinity(pid, info.system_mask) {
            Ok(()) => {
                self.tasks_mut().selected_affinity = Some(ProcessAffinityInfo {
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

    fn toggle_efficiency_mode(
        &mut self,
        pid: u32,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match set_efficiency_mode(pid, enabled) {
            Ok(()) => {
                let target_prio = if enabled {
                    self.tasks_mut().selected_eco_pids.insert(pid);
                    ProcessPriority::Idle
                } else {
                    self.tasks_mut().selected_eco_pids.remove(&pid);
                    ProcessPriority::Normal
                };
                self.tasks_mut().selected_priority = Some(target_prio);
                for p in &mut self.snapshot_mut().processes {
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

    fn open_process_location(&self, exe_path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open_in_explorer(exe_path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }

    fn clear_process_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.tasks_mut();
        state.search_query.clear();
        state.filter_mode = ProcessFilterMode::All;
        state
            .search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.resort_and_rebuild_rows();
        cx.notify();
    }

    fn trim_process_ws(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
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

    fn set_selected_priority(
        &mut self,
        pid: u32,
        priority: ProcessPriority,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match set_priority_class(pid, priority) {
            Ok(()) => {
                self.tasks_mut().selected_priority = Some(priority);
                for p in &mut self.snapshot_mut().processes {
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

    fn suspend_selected_process(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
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

    fn resume_selected_process(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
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

    fn kill_selected_process(
        &mut self,
        pid: u32,
        tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let res = if tree {
            let pairs: Vec<(u32, Option<u32>)> = self
                .snapshot()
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

    fn move_process_selection(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.tasks().cached_rows.len();
        if len == 0 {
            return;
        }
        let next_idx = {
            let state = self.tasks();
            match state
                .selected_pid
                .and_then(|pid| state.cached_rows.iter().position(|r| r.entry.pid == pid))
            {
                Some(cur) => (cur as isize + delta).clamp(0, (len - 1) as isize) as usize,
                None => {
                    if delta >= 0 {
                        0
                    } else {
                        len - 1
                    }
                }
            }
        };
        let next_pid = self.tasks().cached_rows[next_idx].entry.pid;
        self.tasks_mut()
            .process_scroll_handle
            .scroll_to_item(next_idx, ScrollStrategy::Nearest);
        self.select_process(next_pid, window, cx);
    }
}
