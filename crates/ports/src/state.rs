//! Ports workspace state and actions: socket refresh, filtering, and selection.

use std::collections::HashMap;

use gpui_kit::{
    Context, Entity, ScrollStrategy, UniformListScrollHandle, Window, component::input::InputState,
};

use ophan_core::sort::SortDir;

use crate::{PortFilter, PortSortKey, collect_network_ports, filtered_and_sorted_port_indices};

/// Everything the ports workspace owns, grouped so it can leave the app entity.
pub struct PortsState {
    pub network_ports: Vec<crate::NetworkPortEntry>,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub filter: PortFilter,
    pub sort_key: PortSortKey,
    pub sort_dir: SortDir,
    pub selected_idx: Option<usize>,
    pub scroll_handle: UniformListScrollHandle,
}

/// What the ports workspace needs from the app that hosts it.
pub trait PortsHost: 'static + Sized {
    fn ports(&self) -> &PortsState;
    fn ports_mut(&mut self) -> &mut PortsState;

    /// Latest PID→name map, so socket rows show owners.
    fn process_name_map(&self) -> HashMap<u32, String>;
    fn process_memory_bytes(&self, pid: u32) -> u64;
    /// Select the owning process in Tasks and switch workspace.
    fn open_task(&mut self, pid: u32, window: &mut Window, cx: &mut Context<Self>);
    fn open_kill(
        &self,
        pid: u32,
        name: String,
        memory: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    fn refresh_ports(&mut self, cx: &mut Context<Self>) {
        let names = self.process_name_map();
        let ports = collect_network_ports(&names);
        let state = self.ports_mut();
        state.network_ports = ports;
        if state
            .selected_idx
            .is_some_and(|idx| idx >= state.network_ports.len())
        {
            state.selected_idx = None;
        }
        cx.notify();
    }

    fn clear_ports_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.ports_mut();
        state.search_query.clear();
        state.filter = PortFilter::All;
        state
            .search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn move_port_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let state = self.ports_mut();
        let indices = filtered_and_sorted_port_indices(
            &state.network_ports,
            &state.search_query,
            state.filter,
            state.sort_key,
            state.sort_dir,
        );
        if indices.is_empty() {
            return;
        }
        let next_pos = match state
            .selected_idx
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
        state.selected_idx = Some(indices[next_pos]);
        state
            .scroll_handle
            .scroll_to_item(next_pos, ScrollStrategy::Nearest);
        cx.notify();
    }
}
