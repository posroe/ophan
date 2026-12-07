use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::Local;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement,
    Render, RenderImage, ScrollStrategy, UniformListScrollHandle, Window,
    component::{
        ThemeMode, WindowExt as _,
        input::{InputEvent, InputState},
        notification::NotificationType,
        slider::{SliderEvent, SliderState},
    },
};

use crate::infra::app_icon::{AppIconCache, apply_windows_window_icon, load_ophan_app_icon};
use crate::infra::format::{format_bytes, format_signed_bytes};
use crate::infra::memory_optimizer::{
    AutoOptimizeConfig, MemoryOptimizer, OptimizeOptions, OptimizeReport, OptimizeTrigger,
};
use crate::infra::ports::{
    NetworkPortEntry, PortFilter, PortSortKey, collect_network_ports,
    filtered_and_sorted_port_indices,
};
use crate::infra::services::{
    ServiceFilter, ServiceSortKey, WindowsServiceEntry, collect_windows_services,
    filtered_and_sorted_service_indices, restart_windows_service, start_windows_service,
    stop_windows_service,
};
use crate::infra::settings::AppSettings;
use crate::infra::startup::{
    StartupAppEntry, StartupFilter, StartupSortKey, collect_startup_apps,
    filtered_and_sorted_startup_indices, open_in_explorer, set_startup_app_enabled,
};
use crate::infra::telemetry::{
    DisplayProcessRow, FlightRecorder, FlightTraceDocument, ProcessEntry, ProcessFilterMode,
    ProcessSortKey, ProcessViewMode, SavedTraceMeta, SortDir, SystemSnapshot, TelemetryCollector,
    TelemetryHistory, build_display_rows, list_saved_traces, traces_dir,
};
use crate::infra::win_proc::{
    ProcessAffinityInfo, ProcessPriority, get_priority_class, get_process_affinity,
    resume_process, set_efficiency_mode, set_priority_class, set_process_affinity,
    suspend_process, terminate_process, terminate_process_tree, trim_single_process,
};
use crate::pages::{MemoryLabTab, SystemSection, TelemetryChannel, Workspace};
use crate::styles::motion::RefreshRate;
use crate::styles::theme::apply_ophan_theme;

pub struct OphanApp {
    collector: Arc<Mutex<TelemetryCollector>>,
    pub focus_handle: FocusHandle,
    pub app_icon: Option<Arc<RenderImage>>,
    pub snapshot: SystemSnapshot,
    pub history: TelemetryHistory,
    pub recorder: FlightRecorder,

    pub active_workspace: Workspace,
    pub telemetry_channel: TelemetryChannel,
    pub system_section: SystemSection,
    pub memory_lab_tab: MemoryLabTab,
    pub selected_gpu_idx: usize,
    pub is_dark: bool,
    pub refresh_rate: RefreshRate,
    pub show_footer_telemetry: bool,
    pub paused: bool,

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
    pub cached_top_gpu: Vec<ProcessEntry>,
    pub process_scroll_handle: UniformListScrollHandle,

    pub network_ports: Vec<NetworkPortEntry>,
    pub ports_search_input: Entity<InputState>,
    pub ports_search_query: String,
    pub ports_filter: PortFilter,
    pub ports_sort_key: PortSortKey,
    pub ports_sort_dir: SortDir,
    pub selected_port_idx: Option<usize>,
    pub ports_scroll_handle: UniformListScrollHandle,

    pub services: Vec<WindowsServiceEntry>,
    pub services_search_input: Entity<InputState>,
    pub services_search_query: String,
    pub services_filter: ServiceFilter,
    pub services_sort_key: ServiceSortKey,
    pub services_sort_dir: SortDir,
    pub selected_service_name: Option<String>,
    pub services_busy: bool,
    pub services_scroll_handle: UniformListScrollHandle,

    pub saved_traces: Vec<SavedTraceMeta>,
    pub loaded_trace: Option<(String, FlightTraceDocument)>,

    pub startup_apps: Vec<StartupAppEntry>,
    pub startup_search_input: Entity<InputState>,
    pub startup_search_query: String,
    pub startup_filter: StartupFilter,
    pub startup_sort_key: StartupSortKey,
    pub startup_sort_dir: SortDir,
    pub selected_startup_id: Option<String>,
    startup_icon_cache: AppIconCache,

    pub opt_options: OptimizeOptions,
    pub auto_opt: AutoOptimizeConfig,
    pub threshold_slider: Entity<SliderState>,
    pub whitelist_input: Entity<InputState>,
    pub is_optimizing: bool,
    pub last_opt_report: Option<OptimizeReport>,
    pub opt_history: Vec<OptimizeReport>,
    pub session_freed_bytes: i64,
    last_auto_opt_at: Option<Instant>,
}

impl OphanApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = AppSettings::load();
        // Ensure theme & 16px rem scale apply after Root initializes.
        apply_ophan_theme(
            if saved.is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(window),
            cx,
        );
        window.set_window_title("Ophan");
        let app_icon = load_ophan_app_icon();
        apply_windows_window_icon();
        window.defer(cx, move |_, _| {
            apply_windows_window_icon();
        });

        let mut collector = TelemetryCollector::new();
        let initial_snap = collector.collect();
        let mut history = TelemetryHistory::default();
        history.push(&initial_snap);
        let collector = Arc::new(Mutex::new(collector));

        let initial_pid_names: HashMap<u32, String> = initial_snap
            .processes
            .iter()
            .map(|p| (p.pid, p.name.clone()))
            .collect();
        let network_ports = collect_network_ports(&initial_pid_names);
        let saved_traces = list_saved_traces();

        let mut startup_icon_cache = AppIconCache::default();
        let startup_apps = collect_startup_apps(&mut startup_icon_cache);

        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search tasks"));
        let ports_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter ports"));
        let services_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter services"));
        let startup_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filter startup"));
        let whitelist_input = cx.new(|cx| InputState::new(window, cx).placeholder("chrome.exe"));
        let threshold_slider = cx.new(|_| {
            SliderState::new()
                .min(5.0)
                .max(60.0)
                .step(1.0)
                .default_value(saved.auto_opt.free_ram_threshold_pct)
        });

        cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().to_string();
                this.resort_and_rebuild_rows();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&ports_search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.ports_search_query = input.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&services_search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.services_search_query = input.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(&startup_search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.startup_search_query = input.read(cx).value().to_string();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe_in(
            &whitelist_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_whitelist_entry(window, cx);
                }
            },
        )
        .detach();

        cx.subscribe(
            &threshold_slider,
            |this, _, event: &SliderEvent, cx| match event {
                SliderEvent::Change(val) => {
                    this.auto_opt.free_ram_threshold_pct = val.start();
                    cx.notify();
                }
                SliderEvent::Release(val) => {
                    this.auto_opt.free_ram_threshold_pct = val.start();
                    this.save_settings();
                    cx.notify();
                }
            },
        )
        .detach();

        let win_handle = window.window_handle();

        cx.spawn(async move |this, cx| {
            loop {
                let Some((rate, paused)) = this
                    .read_with(cx, |app, _| (app.refresh_rate, app.paused))
                    .ok()
                else {
                    break;
                };

                cx.background_executor().timer(rate.duration()).await;

                if paused {
                    continue;
                }

                let Some(collector_arc) =
                    this.read_with(cx, |app, _| Arc::clone(&app.collector)).ok()
                else {
                    break;
                };

                let snap = cx
                    .background_executor()
                    .spawn(async move {
                        let mut guard = collector_arc.lock().expect("telemetry mutex poisoned");
                        guard.collect()
                    })
                    .await;

                let should_auto = this
                    .update(cx, |app, cx| {
                        app.snapshot = snap;
                        app.history.push(&app.snapshot);
                        app.recorder.record(&app.snapshot);
                        app.rebuild_snapshot_caches();

                        if let Some(pid) = app.selected_pid {
                            if app.snapshot.processes.iter().any(|p| p.pid == pid) {
                                app.selected_priority = get_priority_class(pid);
                                app.selected_affinity = get_process_affinity(pid);
                            } else {
                                app.clear_selection();
                            }
                        }

                        if app.active_workspace == Workspace::Ports {
                            let pid_names: HashMap<u32, String> = app
                                .snapshot
                                .processes
                                .iter()
                                .map(|p| (p.pid, p.name.clone()))
                                .collect();
                            app.network_ports = collect_network_ports(&pid_names);
                        }

                        let secs_since = app.last_auto_opt_at.map(|t| t.elapsed().as_secs());
                        let trigger_auto = !app.is_optimizing
                            && MemoryOptimizer::should_auto_optimize(
                                &app.auto_opt,
                                app.snapshot.mem_detail.free_pct(),
                                app.snapshot.global_cpu_pct,
                                secs_since,
                            );

                        cx.notify();
                        trigger_auto
                    })
                    .unwrap_or(false);

                if should_auto {
                    let _ = this.update(cx, |app, cx| {
                        app.trigger_optimize_with_handle(
                            OptimizeTrigger::Auto,
                            Some(win_handle),
                            cx,
                        );
                    });
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let initial_services = cx
                .background_executor()
                .spawn(async { collect_windows_services() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.services = initial_services;
                cx.notify();
            });
        })
        .detach();

        let mut app = Self {
            collector,
            focus_handle: cx.focus_handle(),
            app_icon,
            snapshot: initial_snap,
            history,
            recorder: FlightRecorder::default(),
            active_workspace: Workspace::Tasks,
            telemetry_channel: TelemetryChannel::Cpu,
            system_section: if crate::infra::platform::capabilities().memory_optimizer {
                SystemSection::Memory
            } else {
                SystemSection::Traces
            },
            memory_lab_tab: MemoryLabTab::Stages,
            selected_gpu_idx: 0,
            is_dark: saved.is_dark,
            refresh_rate: saved.refresh_rate,
            show_footer_telemetry: saved.show_footer_telemetry,
            paused: false,
            search_input,
            search_query: String::new(),
            view_mode: saved.default_view_mode,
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
            cached_top_ram: Vec::new(),
            cached_top_gpu: Vec::new(),
            process_scroll_handle: UniformListScrollHandle::new(),
            network_ports,
            ports_search_input,
            ports_search_query: String::new(),
            ports_filter: PortFilter::All,
            ports_sort_key: PortSortKey::Port,
            ports_sort_dir: SortDir::Asc,
            selected_port_idx: None,
            ports_scroll_handle: UniformListScrollHandle::new(),
            services: Vec::new(),
            services_search_input,
            services_search_query: String::new(),
            services_filter: ServiceFilter::All,
            services_sort_key: ServiceSortKey::DisplayName,
            services_sort_dir: SortDir::Asc,
            selected_service_name: None,
            services_busy: false,
            services_scroll_handle: UniformListScrollHandle::new(),
            saved_traces,
            loaded_trace: None,
            startup_apps,
            startup_search_input,
            startup_search_query: String::new(),
            startup_filter: StartupFilter::All,
            startup_sort_key: StartupSortKey::Name,
            startup_sort_dir: SortDir::Asc,
            selected_startup_id: None,
            startup_icon_cache,
            opt_options: saved.opt_options,
            auto_opt: saved.auto_opt,
            threshold_slider,
            whitelist_input,
            is_optimizing: false,
            last_opt_report: None,
            opt_history: Vec::new(),
            session_freed_bytes: 0,
            last_auto_opt_at: None,
        };
        app.rebuild_snapshot_caches();
        app
    }

    pub fn capture_pinned_order(&mut self) {
        self.pinned_order.clear();
        for (idx, row) in self.cached_rows.iter().enumerate() {
            self.pinned_order.insert(row.entry.pid, idx);
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_pid = None;
        self.selected_priority = None;
        self.selected_affinity = None;
        self.pinned_order.clear();
        self.rebuild_process_rows();
    }

    pub fn resort_and_rebuild_rows(&mut self) {
        self.pinned_order.clear();
        self.rebuild_process_rows();
        if self.selected_pid.is_some() {
            self.capture_pinned_order();
        }
    }

    pub fn rebuild_process_rows(&mut self) {
        let pinned = (!self.pinned_order.is_empty()).then_some(&self.pinned_order);
        self.cached_rows = Arc::new(build_display_rows(
            &self.snapshot.processes,
            &self.search_query,
            self.filter_mode,
            self.sort_key,
            self.sort_dir,
            self.view_mode,
            &self.expanded_pids,
            pinned,
        ));
    }

    pub fn rebuild_snapshot_caches(&mut self) {
        let procs = &self.snapshot.processes;

        let mut ram_idx: Vec<usize> = procs
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.pid > 4).then_some(i))
            .collect();
        ram_idx.sort_by(|&a, &b| procs[b].memory_bytes.cmp(&procs[a].memory_bytes));
        ram_idx.truncate(8);
        self.cached_top_ram = ram_idx.into_iter().map(|i| procs[i].clone()).collect();

        let mut gpu_idx: Vec<usize> = procs
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.gpu_pct >= 0.05 || p.gpu_memory_bytes > 0).then_some(i))
            .collect();
        gpu_idx.sort_by(|&a, &b| {
            procs[b]
                .gpu_pct
                .partial_cmp(&procs[a].gpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| procs[b].gpu_memory_bytes.cmp(&procs[a].gpu_memory_bytes))
        });
        gpu_idx.truncate(5);
        self.cached_top_gpu = gpu_idx.into_iter().map(|i| procs[i].clone()).collect();

        self.rebuild_process_rows();
    }

    pub fn select_process(&mut self, pid: u32, _window: &mut Window, cx: &mut Context<Self>) {
        self.selected_pid = Some(pid);
        self.selected_priority = get_priority_class(pid);
        self.selected_affinity = get_process_affinity(pid);
        if self.pinned_order.is_empty() {
            self.capture_pinned_order();
        }
        cx.notify();
    }

    pub fn toggle_affinity_core(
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
                (NotificationType::Warning, "At least one CPU core must stay enabled"),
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

    pub fn reset_affinity_all_cores(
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
                    (NotificationType::Success, format!("Reset CPU affinity for PID {pid}")),
                    cx,
                );
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub fn toggle_efficiency_mode(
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

    pub fn open_process_location(&self, exe_path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open_in_explorer(exe_path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }

    pub fn clear_process_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_query.clear();
        self.filter_mode = ProcessFilterMode::All;
        self.search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.resort_and_rebuild_rows();
        cx.notify();
    }

    pub fn trim_process_ws(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn set_selected_priority(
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

    pub fn suspend_selected_process(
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

    pub fn resume_selected_process(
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

    pub fn kill_selected_process(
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

    pub fn open_kill_modal(
        &self,
        pid: u32,
        name: String,
        mem_bytes: u64,
        is_tree: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::layouts::modals::open_kill_modal(self, pid, name, mem_bytes, is_tree, window, cx);
    }

    pub fn open_process_sheet(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>) {
        crate::layouts::modals::open_process_sheet(self, pid, window, cx);
    }

    pub fn open_reset_settings_modal(&self, window: &mut Window, cx: &mut Context<Self>) {
        crate::layouts::modals::open_reset_settings_modal(self, window, cx);
    }

    pub fn open_startup_sheet(
        &self,
        entry_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::layouts::modals::open_startup_sheet(self, entry_id, window, cx);
    }

    pub fn clear_startup_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.startup_search_query.clear();
        self.startup_filter = StartupFilter::All;
        self.startup_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub fn move_process_selection(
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

    pub fn move_startup_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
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

    pub fn add_whitelist_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn trigger_optimize(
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

    pub fn export_flight_trace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filename = format!("ophan-trace-{}.json", Local::now().format("%Y%m%d-%H%M%S"));
        let path = traces_dir().join(&filename);
        match self.recorder.export_json(&path) {
            Ok(n) => {
                self.refresh_saved_traces(cx);
                window.push_notification(
                    (
                        NotificationType::Success,
                        format!("Exported {n} frames to {}", path.display()),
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

    pub fn refresh_ports(&mut self, cx: &mut Context<Self>) {
        let pid_names: HashMap<u32, String> = self
            .snapshot
            .processes
            .iter()
            .map(|p| (p.pid, p.name.clone()))
            .collect();
        self.network_ports = collect_network_ports(&pid_names);
        if let Some(idx) = self.selected_port_idx
            && idx >= self.network_ports.len()
        {
            self.selected_port_idx = None;
        }
        cx.notify();
    }

    pub fn clear_ports_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ports_search_query.clear();
        self.ports_filter = PortFilter::All;
        self.ports_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub fn move_port_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let indices = filtered_and_sorted_port_indices(
            &self.network_ports,
            &self.ports_search_query,
            self.ports_filter,
            self.ports_sort_key,
            self.ports_sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match self
            .selected_port_idx
            .and_then(|idx| indices.iter().position(|&i| i == idx))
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
        self.selected_port_idx = Some(indices[next_pos]);
        self.ports_scroll_handle
            .scroll_to_item(next_pos, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub fn refresh_services(&mut self, cx: &mut Context<Self>) {
        if self.services_busy {
            return;
        }
        self.services_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let list = cx
                .background_executor()
                .spawn(async { collect_windows_services() })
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

    pub fn clear_services_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.services_search_query.clear();
        self.services_filter = ServiceFilter::All;
        self.services_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub fn control_service(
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
                        "start" => start_windows_service(&svc_name),
                        "stop" => stop_windows_service(&svc_name),
                        _ => restart_windows_service(&svc_name),
                    };
                    let refreshed = collect_windows_services();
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
                    (NotificationType::Success, format!("Service '{name}' {action} completed")),
                    cx,
                ),
                Err(err) => window.push_notification((NotificationType::Error, err), cx),
            });
        })
        .detach();
    }

    pub fn move_service_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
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

    pub fn refresh_saved_traces(&mut self, cx: &mut Context<Self>) {
        self.saved_traces = list_saved_traces();
        cx.notify();
    }

    pub fn load_trace_file(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match FlightRecorder::load_json(&path) {
            Ok(doc) => {
                let label = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Trace")
                    .to_string();
                self.loaded_trace = Some((label, doc));
                cx.notify();
            }
            Err(err) => window.push_notification((NotificationType::Error, err), cx),
        }
    }

    pub fn load_live_buffer_trace(&mut self, cx: &mut Context<Self>) {
        if self.recorder.samples.is_empty() {
            self.loaded_trace = None;
        } else {
            self.loaded_trace = Some((
                "Live recorder buffer".into(),
                FlightTraceDocument {
                    format: "ophan-flight-trace-v1".into(),
                    started_at: self.recorder.started_at.clone(),
                    sample_count: self.recorder.samples.len(),
                    samples: self.recorder.samples.clone(),
                },
            ));
        }
        cx.notify();
    }

    pub fn delete_trace_file(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match std::fs::remove_file(&path) {
            Ok(()) => {
                if let Some((label, _)) = &self.loaded_trace
                    && path.file_name().and_then(|s| s.to_str()) == Some(label.as_str())
                {
                    self.loaded_trace = None;
                }
                self.refresh_saved_traces(cx);
                window.push_notification((NotificationType::Info, "Deleted trace file"), cx);
            }
            Err(err) => window.push_notification(
                (NotificationType::Error, format!("Failed to delete trace: {err}")),
                cx,
            ),
        }
    }

    pub fn current_settings(&self) -> AppSettings {
        AppSettings {
            is_dark: self.is_dark,
            refresh_rate: self.refresh_rate,
            default_view_mode: self.view_mode,
            show_footer_telemetry: self.show_footer_telemetry,
            opt_options: self.opt_options.clone(),
            auto_opt: self.auto_opt.clone(),
        }
    }

    pub fn save_settings(&self) {
        let _ = self.current_settings().save();
    }

    pub fn set_theme_mode(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_theme_mode(!self.is_dark, window, cx);
    }

    pub fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn refresh_startup_apps(&mut self, cx: &mut Context<Self>) {
        self.startup_apps = collect_startup_apps(&mut self.startup_icon_cache);
        if let Some(id) = &self.selected_startup_id
            && !self.startup_apps.iter().any(|item| &item.id == id)
        {
            self.selected_startup_id = None;
        }
        cx.notify();
    }

    pub fn toggle_startup_app(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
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

    pub fn open_startup_location(&self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = open_in_explorer(path) {
            window.push_notification((NotificationType::Error, err), cx);
        }
    }

    pub fn clear_recorder_buffer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recorder.samples.clear();
        self.recorder.started_at = None;
        if self
            .loaded_trace
            .as_ref()
            .is_some_and(|(label, _)| label == "Live recorder buffer")
        {
            self.loaded_trace = None;
        }
        window.push_notification(
            (NotificationType::Info, "Cleared recorded telemetry buffer"),
            cx,
        );
        cx.notify();
    }
}

impl Focusable for OphanApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for OphanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::layouts::shell::render_shell(self, window, cx)
    }
}
