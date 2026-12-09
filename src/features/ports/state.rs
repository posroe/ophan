//! Ports workspace: socket refresh, filtering, and selection.

use gpui_kit::{Context, ScrollStrategy, Window};

use crate::features::ports::{PortFilter, collect_network_ports, filtered_and_sorted_port_indices};

use crate::app::OphanApp;

impl OphanApp {
    pub(crate) fn refresh_ports(&mut self, cx: &mut Context<Self>) {
        self.network_ports = collect_network_ports(&self.process_name_map());
        if let Some(idx) = self.selected_port_idx
            && idx >= self.network_ports.len()
        {
            self.selected_port_idx = None;
        }
        cx.notify();
    }

    pub(crate) fn clear_ports_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ports_search_query.clear();
        self.ports_filter = PortFilter::All;
        self.ports_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn move_port_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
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
}
