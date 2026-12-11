//! Global keyboard bindings for workspace navigation and list selection.

use gpui_kit::{Context, KeyDownEvent, Window};

use crate::app::OphanApp;
use crate::app::navigation::Workspace;
use crate::shared::platform::capabilities;
use crate::shared::process_control::is_protected_pid;
use ophan_memory::{MemoryHost, OptimizeTrigger};
use ophan_ports::PortsHost;
use ophan_services::ServicesHost;
use ophan_startup::StartupHost;
use ophan_system::SystemSection;
use ophan_tasks::TasksHost;
use ophan_traces::TracesHost;

pub fn handle_key_down(
    app: &mut OphanApp,
    ev: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) {
    let mods = &ev.keystroke.modifiers;
    let key = ev.keystroke.key.as_str();
    let caps = capabilities();
    if mods.secondary(cx) && !mods.alt && !mods.shift && !mods.function {
        match key {
            "1" => {
                app.active_workspace = Workspace::Tasks;
                cx.notify();
            }
            "2" => {
                app.active_workspace = Workspace::Telemetry;
                cx.notify();
            }
            "3" => {
                if caps.ports {
                    app.active_workspace = Workspace::Ports;
                    app.refresh_ports(cx);
                }
            }
            "4" => {
                if caps.services {
                    app.active_workspace = Workspace::Services;
                    cx.notify();
                }
            }
            "5" => {
                if caps.startup {
                    app.active_workspace = Workspace::Startup;
                    cx.notify();
                }
            }
            "6" | "," => {
                app.active_workspace = Workspace::System;
                if app.system_section == SystemSection::Traces {
                    app.refresh_saved_traces(cx);
                } else {
                    cx.notify();
                }
            }
            "f" => {
                match app.active_workspace {
                    Workspace::Ports => {
                        app.ports
                            .search_input
                            .update(cx, |state, cx| state.focus(window, cx));
                    }
                    Workspace::Services => {
                        app.services
                            .search_input
                            .update(cx, |state, cx| state.focus(window, cx));
                    }
                    Workspace::Startup => {
                        app.startup
                            .search_input
                            .update(cx, |state, cx| state.focus(window, cx));
                    }
                    _ => {
                        app.active_workspace = Workspace::Tasks;
                        app.tasks
                            .search_input
                            .update(cx, |state, cx| state.focus(window, cx));
                    }
                }
                cx.notify();
            }
            "m" => {
                app.trigger_optimize(OptimizeTrigger::QuickBar, window, cx);
            }
            _ => {}
        }
    } else if !mods.control && !mods.alt && !mods.shift {
        match key {
            "escape" => {
                if app.tasks.selected_pid.is_some() {
                    app.clear_selection();
                    cx.notify();
                } else if app.ports.selected_idx.is_some() {
                    app.ports.selected_idx = None;
                    cx.notify();
                } else if app.services.selected_name.is_some() {
                    app.services.selected_name = None;
                    cx.notify();
                } else if app.startup.selected_id.is_some() {
                    app.startup.selected_id = None;
                    cx.notify();
                }
            }
            "up" => match app.active_workspace {
                Workspace::Tasks => app.move_process_selection(-1, window, cx),
                Workspace::Ports => app.move_port_selection(-1, cx),
                Workspace::Services => app.move_service_selection(-1, cx),
                Workspace::Startup => app.move_startup_selection(-1, cx),
                _ => {}
            },
            "down" => match app.active_workspace {
                Workspace::Tasks => app.move_process_selection(1, window, cx),
                Workspace::Ports => app.move_port_selection(1, cx),
                Workspace::Services => app.move_service_selection(1, cx),
                Workspace::Startup => app.move_startup_selection(1, cx),
                _ => {}
            },
            "delete" => {
                if app.active_workspace == Workspace::Tasks
                    && let Some(pid) = app.tasks.selected_pid
                    && !is_protected_pid(pid)
                    && let Some(proc) = app
                        .snapshot
                        .processes
                        .iter()
                        .find(|p| p.pid == pid)
                        .cloned()
                {
                    app.open_kill_modal(pid, proc.name, proc.memory_bytes, false, window, cx);
                }
            }
            _ => {}
        }
    }
}
