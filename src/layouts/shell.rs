use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Styled as _, Window, div,
};

use crate::app::OphanApp;
use crate::infra::memory_optimizer::OptimizeTrigger;
use crate::infra::platform::capabilities;
use crate::infra::win_proc::is_protected_pid;
use crate::layouts::{footer_bar::render_footer_bar, title_nav::render_title_nav};
use crate::pages::{
    SystemSection, Workspace, ports::render_ports, services::render_services,
    startup::render_startup, system::render_system, tasks::render_tasks,
    telemetry::render_telemetry,
};
use crate::styles::motion::LayoutTier;
use crate::styles::theme::OphanColors;

/// Root window layout combining unified TitleBar navigation, active workspace view,
/// keyboard shortcuts, and bottom interactive status bar.
pub fn render_shell(
    app: &OphanApp,
    window: &mut Window,
    cx: &mut Context<OphanApp>,
) -> AnyElement {
    let colors = OphanColors::current(cx);
    let viewport_w = window.viewport_size().width.as_f32();
    let tier = LayoutTier::from_width(viewport_w.max(400.0));

    let title_nav = render_title_nav(app, &colors, cx);
    let workspace_view = match app.active_workspace {
        Workspace::Tasks => render_tasks(app, tier, cx),
        Workspace::Telemetry => render_telemetry(app, tier, cx),
        Workspace::Ports => render_ports(app, tier, cx),
        Workspace::Services => render_services(app, tier, cx),
        Workspace::Startup => render_startup(app, tier, cx),
        Workspace::System => render_system(app, tier, cx),
    };
    let footer_bar = render_footer_bar(app, &colors, cx);

    div()
        .track_focus(&app.focus_handle)
        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
            let mods = &ev.keystroke.modifiers;
            let key = ev.keystroke.key.as_str();
            let caps = capabilities();
            if mods.secondary(cx) && !mods.alt && !mods.shift && !mods.function {
                match key {
                    "1" => {
                        this.active_workspace = Workspace::Tasks;
                        cx.notify();
                    }
                    "2" => {
                        this.active_workspace = Workspace::Telemetry;
                        cx.notify();
                    }
                    "3" => {
                        if caps.ports {
                            this.active_workspace = Workspace::Ports;
                            this.refresh_ports(cx);
                        }
                    }
                    "4" => {
                        if caps.services {
                            this.active_workspace = Workspace::Services;
                            cx.notify();
                        }
                    }
                    "5" => {
                        if caps.startup {
                            this.active_workspace = Workspace::Startup;
                            cx.notify();
                        }
                    }
                    "6" | "," => {
                        this.active_workspace = Workspace::System;
                        if this.system_section == SystemSection::Traces {
                            this.refresh_saved_traces(cx);
                        } else {
                            cx.notify();
                        }
                    }
                    "f" => {
                        match this.active_workspace {
                            Workspace::Ports => {
                                this.ports_search_input
                                    .update(cx, |state, cx| state.focus(window, cx));
                            }
                            Workspace::Services => {
                                this.services_search_input
                                    .update(cx, |state, cx| state.focus(window, cx));
                            }
                            Workspace::Startup => {
                                this.startup_search_input
                                    .update(cx, |state, cx| state.focus(window, cx));
                            }
                            _ => {
                                this.active_workspace = Workspace::Tasks;
                                this.search_input
                                    .update(cx, |state, cx| state.focus(window, cx));
                            }
                        }
                        cx.notify();
                    }
                    "m" => {
                        this.trigger_optimize(OptimizeTrigger::QuickBar, window, cx);
                    }
                    _ => {}
                }
            } else if !mods.control && !mods.alt && !mods.shift {
                match key {
                    "escape" => {
                        if this.selected_pid.is_some() {
                            this.clear_selection();
                            cx.notify();
                        } else if this.selected_port_idx.is_some() {
                            this.selected_port_idx = None;
                            cx.notify();
                        } else if this.selected_service_name.is_some() {
                            this.selected_service_name = None;
                            cx.notify();
                        } else if this.selected_startup_id.is_some() {
                            this.selected_startup_id = None;
                            cx.notify();
                        }
                    }
                    "up" => match this.active_workspace {
                        Workspace::Tasks => this.move_process_selection(-1, window, cx),
                        Workspace::Ports => this.move_port_selection(-1, cx),
                        Workspace::Services => this.move_service_selection(-1, cx),
                        Workspace::Startup => this.move_startup_selection(-1, cx),
                        _ => {}
                    },
                    "down" => match this.active_workspace {
                        Workspace::Tasks => this.move_process_selection(1, window, cx),
                        Workspace::Ports => this.move_port_selection(1, cx),
                        Workspace::Services => this.move_service_selection(1, cx),
                        Workspace::Startup => this.move_startup_selection(1, cx),
                        _ => {}
                    },
                    "delete" => {
                        if this.active_workspace == Workspace::Tasks
                            && let Some(pid) = this.selected_pid
                            && !is_protected_pid(pid)
                            && let Some(proc) = this
                                .snapshot
                                .processes
                                .iter()
                                .find(|p| p.pid == pid)
                                .cloned()
                        {
                            this.open_kill_modal(
                                pid,
                                proc.name,
                                proc.memory_bytes,
                                false,
                                window,
                                cx,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }))
        .size_full()
        .flex()
        .flex_col()
        .bg(colors.background)
        .text_color(colors.foreground)
        .child(title_nav)
        .child(div().flex_1().min_h_0().w_full().child(workspace_view))
        .child(footer_bar)
        .into_any_element()
}
