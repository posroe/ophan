//! `OphanApp` root entity: workspace state, shared row caches, and construction.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render,
    RenderImage, UniformListScrollHandle, Window,
    component::{
        ThemeMode,
        input::{InputEvent, InputState},
        slider::{SliderEvent, SliderState},
    },
};

use crate::features::memory::{
    AutoOptimizeConfig, MemoryOptimizer, OptimizeOptions, OptimizeReport, OptimizeTrigger,
};
use crate::features::ports::{NetworkPortEntry, PortFilter, PortSortKey, collect_network_ports};
use crate::features::services::{ServiceEntry, ServiceFilter, ServiceSortKey, collect_services};
use crate::features::settings::AppSettings;
use crate::features::startup::{
    StartupAppEntry, StartupFilter, StartupSortKey, collect_startup_apps,
};
use crate::features::telemetry::{
    DisplayProcessRow, FlightRecorder, FlightTraceDocument, ProcessEntry, ProcessFilterMode,
    ProcessSortKey, ProcessViewMode, SavedTraceMeta, SystemSnapshot, TelemetryCollector,
    TelemetryHistory, build_display_rows, list_saved_traces,
};
use crate::features::{memory::MemoryLabTab, system::SystemSection, telemetry::TelemetryChannel};
use crate::shared::app_icon::{AppIconCache, apply_windows_window_icon, load_ophan_app_icon};
use crate::shared::process_control::{
    ProcessAffinityInfo, ProcessPriority, get_priority_class, get_process_affinity,
};
use crate::shared::sort::SortDir;
use crate::shared::styles::motion::RefreshRate;
use crate::shared::styles::theme::apply_ophan_theme;

mod footer_bar;
pub mod modals;
pub mod navigation;
mod shell;
mod shortcuts;
mod title_nav;

pub use navigation::Workspace;

pub struct OphanApp {
    collector: Arc<Mutex<TelemetryCollector>>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) app_icon: Option<Arc<RenderImage>>,
    pub(crate) snapshot: SystemSnapshot,
    pub(crate) history: TelemetryHistory,
    pub(crate) recorder: FlightRecorder,

    pub(crate) active_workspace: Workspace,
    pub(crate) telemetry_channel: TelemetryChannel,
    pub(crate) system_section: SystemSection,
    pub(crate) memory_lab_tab: MemoryLabTab,
    pub(crate) selected_gpu_idx: usize,
    pub(crate) is_dark: bool,
    pub(crate) refresh_rate: RefreshRate,
    pub(crate) show_footer_telemetry: bool,
    pub(crate) paused: bool,

    pub(crate) search_input: Entity<InputState>,
    pub(crate) search_query: String,
    pub(crate) view_mode: ProcessViewMode,
    pub(crate) filter_mode: ProcessFilterMode,
    pub(crate) sort_key: ProcessSortKey,
    pub(crate) sort_dir: SortDir,
    pub(crate) expanded_pids: HashSet<u32>,
    pub(crate) selected_pid: Option<u32>,
    pub(crate) selected_priority: Option<ProcessPriority>,
    pub(crate) selected_affinity: Option<ProcessAffinityInfo>,
    pub(crate) selected_eco_pids: HashSet<u32>,
    pub(crate) pinned_order: HashMap<u32, usize>,
    pub(crate) cached_rows: Arc<Vec<DisplayProcessRow>>,
    pub(crate) cached_top_ram: Vec<ProcessEntry>,
    pub(crate) cached_top_gpu: Vec<ProcessEntry>,
    pub(crate) process_scroll_handle: UniformListScrollHandle,

    pub(crate) network_ports: Vec<NetworkPortEntry>,
    pub(crate) ports_search_input: Entity<InputState>,
    pub(crate) ports_search_query: String,
    pub(crate) ports_filter: PortFilter,
    pub(crate) ports_sort_key: PortSortKey,
    pub(crate) ports_sort_dir: SortDir,
    pub(crate) selected_port_idx: Option<usize>,
    pub(crate) ports_scroll_handle: UniformListScrollHandle,

    pub(crate) services: Vec<ServiceEntry>,
    pub(crate) services_search_input: Entity<InputState>,
    pub(crate) services_search_query: String,
    pub(crate) services_filter: ServiceFilter,
    pub(crate) services_sort_key: ServiceSortKey,
    pub(crate) services_sort_dir: SortDir,
    pub(crate) selected_service_name: Option<String>,
    pub(crate) services_busy: bool,
    pub(crate) services_scroll_handle: UniformListScrollHandle,

    pub(crate) saved_traces: Vec<SavedTraceMeta>,
    pub(crate) loaded_trace: Option<(String, FlightTraceDocument)>,

    pub(crate) startup_apps: Vec<StartupAppEntry>,
    pub(crate) startup_search_input: Entity<InputState>,
    pub(crate) startup_search_query: String,
    pub(crate) startup_filter: StartupFilter,
    pub(crate) startup_sort_key: StartupSortKey,
    pub(crate) startup_sort_dir: SortDir,
    pub(crate) selected_startup_id: Option<String>,
    pub(crate) startup_icon_cache: AppIconCache,

    pub(crate) opt_options: OptimizeOptions,
    pub(crate) auto_opt: AutoOptimizeConfig,
    pub(crate) threshold_slider: Entity<SliderState>,
    pub(crate) whitelist_input: Entity<InputState>,
    pub(crate) is_optimizing: bool,
    pub(crate) last_opt_report: Option<OptimizeReport>,
    pub(crate) opt_history: Vec<OptimizeReport>,
    pub(crate) session_freed_bytes: i64,
    pub(crate) last_auto_opt_at: Option<Instant>,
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

        let network_ports = collect_network_ports(&process_name_map(&initial_snap.processes));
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

        cx.subscribe(
            &ports_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.ports_search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &services_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.services_search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &startup_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.startup_search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        )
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
            while let Ok((rate, paused)) =
                this.read_with(cx, |app, _| (app.refresh_rate, app.paused))
            {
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
                            app.network_ports = collect_network_ports(&app.process_name_map());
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
                .spawn(async { collect_services() })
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
            system_section: if crate::shared::platform::capabilities().memory_optimizer {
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

    pub(crate) fn capture_pinned_order(&mut self) {
        self.pinned_order.clear();
        for (idx, row) in self.cached_rows.iter().enumerate() {
            self.pinned_order.insert(row.entry.pid, idx);
        }
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected_pid = None;
        self.selected_priority = None;
        self.selected_affinity = None;
        self.pinned_order.clear();
        self.rebuild_process_rows();
    }

    pub(crate) fn resort_and_rebuild_rows(&mut self) {
        self.pinned_order.clear();
        self.rebuild_process_rows();
        if self.selected_pid.is_some() {
            self.capture_pinned_order();
        }
    }

    pub(crate) fn rebuild_process_rows(&mut self) {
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

    pub(crate) fn rebuild_snapshot_caches(&mut self) {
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

    /// Latest PID→name map used to label socket owners and service rows.
    pub(crate) fn process_name_map(&self) -> HashMap<u32, String> {
        process_name_map(&self.snapshot.processes)
    }
}

impl Focusable for OphanApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for OphanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::app::shell::render_shell(self, window, cx)
    }
}

fn process_name_map(processes: &[ProcessEntry]) -> HashMap<u32, String> {
    processes.iter().map(|p| (p.pid, p.name.clone())).collect()
}
