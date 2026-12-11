//! `OphanApp` root entity: workspace state, shared row caches, and construction.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, RenderImage,
    UniformListScrollHandle, Window,
    component::{
        ThemeMode,
        input::{InputEvent, InputState},
        slider::{SliderEvent, SliderState},
    },
};

use crate::shared::app_icon::{AppIconCache, apply_windows_window_icon, load_ophan_app_icon};
use crate::shared::process_control::{get_priority_class, get_process_affinity};
use crate::shared::sort::SortDir;
use crate::shared::styles::motion::RefreshRate;
use crate::shared::styles::theme::apply_ophan_theme;
use ophan_memory::{MemoryHost, MemoryLabTab, MemoryOptimizer, MemoryState, OptimizeTrigger};
use ophan_ports::{PortFilter, PortSortKey, PortsState, collect_network_ports};
use ophan_services::{ServiceFilter, ServiceSortKey, ServicesState, collect_services};
use ophan_settings::AppSettings;
use ophan_startup::{StartupFilter, StartupSortKey, StartupState, collect_startup_apps};
use ophan_system::SystemSection;
use ophan_tasks::{TasksHost, TasksState};
use ophan_telemetry::TelemetryChannel;
use ophan_telemetry::{
    FlightRecorder, ProcessEntry, SystemSnapshot, TelemetryCollector, TelemetryHistory,
    list_saved_traces,
};
use ophan_traces::TracesState;

mod footer_bar;
mod memory;
pub mod modals;
pub mod navigation;
mod ports;
mod services;
mod settings;
mod shell;
mod shortcuts;
mod startup;
mod system;
mod tasks;
mod telemetry;
mod title_nav;
mod traces;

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
    pub(crate) selected_gpu_idx: usize,
    pub(crate) is_dark: bool,
    pub(crate) refresh_rate: RefreshRate,
    pub(crate) show_footer_telemetry: bool,
    pub(crate) paused: bool,

    pub(crate) tasks: TasksState,

    pub(crate) ports: PortsState,

    pub(crate) services: ServicesState,

    pub(crate) traces: TracesState,

    pub(crate) startup: StartupState,

    pub(crate) memory: MemoryState,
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
                this.tasks.search_query = input.read(cx).value().to_string();
                this.resort_and_rebuild_rows();
                cx.notify();
            }
        })
        .detach();

        cx.subscribe(
            &ports_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.ports.search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &services_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.services.search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &startup_search_input,
            |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.startup.search_query = input.read(cx).value().to_string();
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
                    this.memory.auto_opt.free_ram_threshold_pct = val.start();
                    cx.notify();
                }
                SliderEvent::Release(val) => {
                    this.memory.auto_opt.free_ram_threshold_pct = val.start();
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

                        if let Some(pid) = app.tasks.selected_pid {
                            if app.snapshot.processes.iter().any(|p| p.pid == pid) {
                                app.tasks.selected_priority = get_priority_class(pid);
                                app.tasks.selected_affinity = get_process_affinity(pid);
                            } else {
                                app.clear_selection();
                            }
                        }

                        if app.active_workspace == Workspace::Ports {
                            app.ports.network_ports =
                                collect_network_ports(&app.process_name_map());
                        }

                        let secs_since = app.memory.last_auto_opt_at.map(|t| t.elapsed().as_secs());
                        let trigger_auto = !app.memory.is_optimizing
                            && MemoryOptimizer::should_auto_optimize(
                                &app.memory.auto_opt,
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
                app.services.services = initial_services;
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
            selected_gpu_idx: 0,
            is_dark: saved.is_dark,
            refresh_rate: saved.refresh_rate,
            show_footer_telemetry: saved.show_footer_telemetry,
            paused: false,
            tasks: TasksState::new(search_input, saved.default_view_mode, Vec::new()),
            ports: PortsState {
                network_ports,
                search_input: ports_search_input,
                search_query: String::new(),
                filter: PortFilter::All,
                sort_key: PortSortKey::Port,
                sort_dir: SortDir::Asc,
                selected_idx: None,
                scroll_handle: UniformListScrollHandle::new(),
            },
            services: ServicesState {
                services: Vec::new(),
                busy: false,
                search_input: services_search_input,
                search_query: String::new(),
                filter: ServiceFilter::All,
                sort_key: ServiceSortKey::DisplayName,
                sort_dir: SortDir::Asc,
                selected_name: None,
                scroll_handle: UniformListScrollHandle::new(),
            },
            traces: TracesState {
                saved_traces,
                loaded_trace: None,
            },
            startup: StartupState {
                apps: startup_apps,
                search_input: startup_search_input,
                search_query: String::new(),
                filter: StartupFilter::All,
                sort_key: StartupSortKey::Name,
                sort_dir: SortDir::Asc,
                selected_id: None,
                icon_cache: startup_icon_cache,
            },
            memory: MemoryState {
                opt_options: saved.opt_options,
                auto_opt: saved.auto_opt,
                threshold_slider,
                whitelist_input,
                memory_lab_tab: MemoryLabTab::Stages,
                is_optimizing: false,
                last_opt_report: None,
                opt_history: Vec::new(),
                session_freed_bytes: 0,
                last_auto_opt_at: None,
            },
        };
        app.rebuild_snapshot_caches();
        app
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
