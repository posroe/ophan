//! Process list view model: filtering, stable sorting, and tree flattening.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::snapshot::ProcessEntry;
use crate::shared::sort::SortDir;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSortKey {
    Name,
    Pid,
    Status,
    Priority,
    Cpu,
    Gpu,
    Memory,
    Disk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessFilterMode {
    All,
    HighCpu,
    HighGpu,
    HighMemory,
    ActiveDisk,
}

impl ProcessFilterMode {
    pub const ALL: [ProcessFilterMode; 5] = [
        Self::All,
        Self::HighCpu,
        Self::HighGpu,
        Self::HighMemory,
        Self::ActiveDisk,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::HighCpu => "High CPU",
            Self::HighGpu => "High GPU",
            Self::HighMemory => "High RAM",
            Self::ActiveDisk => "Disk I/O",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProcessViewMode {
    #[default]
    #[serde(alias = "App")]
    Tree,
    Flat,
}

impl ProcessViewMode {
    pub const ALL: [ProcessViewMode; 2] = [Self::Tree, Self::Flat];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Flat => "Flat",
        }
    }

    pub fn is_hierarchical(self) -> bool {
        matches!(self, Self::Tree)
    }
}

#[derive(Debug, Clone)]
pub struct DisplayProcessRow {
    pub entry: ProcessEntry,
    pub depth: usize,
    pub has_children: bool,
    pub child_count: usize,
    pub is_expanded: bool,
}
fn matches_filter(p: &ProcessEntry, query_lower: &str, filter: ProcessFilterMode) -> bool {
    let filter_ok = match filter {
        ProcessFilterMode::All => true,
        ProcessFilterMode::HighCpu => p.cpu_pct >= 1.0,
        ProcessFilterMode::HighGpu => p.gpu_pct >= 0.5 || p.gpu_memory_bytes >= 64 * 1024 * 1024,
        ProcessFilterMode::HighMemory => p.memory_bytes >= 150 * 1024 * 1024,
        ProcessFilterMode::ActiveDisk => p.total_disk_rate() >= 1024.0,
    };
    if !filter_ok {
        return false;
    }
    if query_lower.is_empty() {
        return true;
    }
    p.name.to_ascii_lowercase().contains(query_lower)
        || p.pid.to_string().contains(query_lower)
        || p.exe_path.to_ascii_lowercase().contains(query_lower)
}

fn compare_procs(
    a: &ProcessEntry,
    b: &ProcessEntry,
    key: ProcessSortKey,
    dir: SortDir,
) -> std::cmp::Ordering {
    let ord = match key {
        ProcessSortKey::Name => a
            .name
            .bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.name.bytes().map(|c| c.to_ascii_lowercase())),
        ProcessSortKey::Pid => a.pid.cmp(&b.pid),
        ProcessSortKey::Status => a.status.cmp(&b.status),
        ProcessSortKey::Priority => a
            .priority
            .map(|p| p.rank() as i8)
            .unwrap_or(-1)
            .cmp(&b.priority.map(|p| p.rank() as i8).unwrap_or(-1)),
        ProcessSortKey::Cpu => a
            .cpu_pct
            .partial_cmp(&b.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal),
        ProcessSortKey::Gpu => a
            .gpu_pct
            .partial_cmp(&b.gpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.gpu_memory_bytes.cmp(&b.gpu_memory_bytes)),
        ProcessSortKey::Memory => a.memory_bytes.cmp(&b.memory_bytes),
        ProcessSortKey::Disk => a
            .total_disk_rate()
            .partial_cmp(&b.total_disk_rate())
            .unwrap_or(std::cmp::Ordering::Equal),
    };
    let ord = ord.then_with(|| a.pid.cmp(&b.pid));
    match dir {
        SortDir::Asc => ord,
        SortDir::Desc => ord.reverse(),
    }
}

fn compare_with_pin(
    a: &ProcessEntry,
    b: &ProcessEntry,
    key: ProcessSortKey,
    dir: SortDir,
    pinned_order: Option<&HashMap<u32, usize>>,
) -> std::cmp::Ordering {
    if let Some(order) = pinned_order {
        let ra = order.get(&a.pid).copied().unwrap_or(usize::MAX);
        let rb = order.get(&b.pid).copied().unwrap_or(usize::MAX);
        if ra != rb {
            return ra.cmp(&rb);
        }
    }
    compare_procs(a, b, key, dir)
}

/// Builds either a flat sorted process list or a unified parent-child process tree.
/// Tree mode defaults to collapsed unless a PID is in `expanded_pids` or an active filter expands matches.
/// When `pinned_order` is provided, existing rows preserve their display order across refreshes.
pub fn build_display_rows(
    processes: &[ProcessEntry],
    search: &str,
    filter: ProcessFilterMode,
    sort_key: ProcessSortKey,
    sort_dir: SortDir,
    view_mode: ProcessViewMode,
    expanded_pids: &HashSet<u32>,
    pinned_order: Option<&HashMap<u32, usize>>,
) -> Vec<DisplayProcessRow> {
    let query_lower = search.trim().to_ascii_lowercase();
    let has_active_filter = !query_lower.is_empty() || filter != ProcessFilterMode::All;

    if view_mode == ProcessViewMode::Flat {
        let mut filtered: Vec<ProcessEntry> = processes
            .iter()
            .filter(|p| matches_filter(p, &query_lower, filter))
            .cloned()
            .collect();
        filtered.sort_by(|a, b| compare_with_pin(a, b, sort_key, sort_dir, pinned_order));
        return filtered
            .into_iter()
            .map(|entry| DisplayProcessRow {
                entry,
                depth: 0,
                has_children: false,
                child_count: 0,
                is_expanded: false,
            })
            .collect();
    }

    let mut by_pid: HashMap<u32, &ProcessEntry> = HashMap::with_capacity(processes.len());
    for p in processes {
        by_pid.insert(p.pid, p);
    }

    let valid_parent_pid = |pid: u32, check_pool: Option<&HashSet<u32>>| -> Option<u32> {
        let node = by_pid.get(&pid)?;
        let ppid = node.parent_pid?;
        if ppid == pid {
            return None;
        }
        if let Some(pool) = check_pool
            && !pool.contains(&ppid)
        {
            return None;
        }
        let parent = by_pid.get(&ppid)?;
        // Windows reuses exited session-0 launcher PIDs; a younger process cannot be a true parent.
        if node.run_time_secs > 0
            && parent.run_time_secs > 0
            && parent.run_time_secs + 2 < node.run_time_secs
        {
            return None;
        }
        // Detach windowed GUI apps launched by a different executable (e.g. explorer.exe) as roots.
        if node.has_window && !node.name.eq_ignore_ascii_case(&parent.name) {
            return None;
        }
        Some(ppid)
    };

    let visible_pids: HashSet<u32> = if !has_active_filter {
        by_pid.keys().copied().collect()
    } else {
        let mut keep = HashSet::new();
        for p in processes {
            if matches_filter(p, &query_lower, filter) {
                let mut curr = Some(p.pid);
                let mut hops = 0usize;
                while let Some(pid) = curr {
                    if !keep.insert(pid) || hops > 256 {
                        break;
                    }
                    hops += 1;
                    curr = valid_parent_pid(pid, None);
                }
            }
        }
        keep
    };

    let mut parent_of: HashMap<u32, u32> = HashMap::with_capacity(visible_pids.len());
    for &pid in &visible_pids {
        if let Some(ppid) = valid_parent_pid(pid, Some(&visible_pids)) {
            parent_of.insert(pid, ppid);
        }
    }

    // Break any remaining parent_pid cycle deterministically (e.g. when run_time_secs is 0
    // on both processes or timestamps coincide) so zero processes can ever become unreachable.
    let mut ordered_pids: Vec<u32> = visible_pids.iter().copied().collect();
    ordered_pids.sort_unstable();
    let mut visit_state: HashMap<u32, u8> = HashMap::with_capacity(ordered_pids.len());
    let mut path: Vec<u32> = Vec::new();
    for start in ordered_pids {
        if visit_state.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        path.clear();
        let mut curr = Some(start);
        while let Some(pid) = curr {
            let st = visit_state.get(&pid).copied().unwrap_or(0);
            if st == 2 {
                break;
            }
            if st == 1 {
                if let Some(cycle_pos) = path.iter().position(|&p| p == pid) {
                    let break_pid = path[cycle_pos..]
                        .iter()
                        .copied()
                        .min_by_key(|p| (std::cmp::Reverse(by_pid[p].run_time_secs), *p))
                        .unwrap_or(pid);
                    parent_of.remove(&break_pid);
                }
                break;
            }
            visit_state.insert(pid, 1);
            path.push(pid);
            curr = parent_of.get(&pid).copied();
        }
        for &p in &path {
            visit_state.insert(p, 2);
        }
    }

    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut roots: Vec<u32> = Vec::new();

    for &pid in &visible_pids {
        if let Some(parent) = parent_of.get(&pid).copied() {
            children.entry(parent).or_default().push(pid);
        } else {
            roots.push(pid);
        }
    }

    struct SubtreeSummary {
        descendant_count: usize,
        aggregated: ProcessEntry,
    }

    fn compute_summary(
        pid: u32,
        depth: usize,
        by_pid: &HashMap<u32, &ProcessEntry>,
        children: &HashMap<u32, Vec<u32>>,
        visiting: &mut HashSet<u32>,
        out: &mut HashMap<u32, SubtreeSummary>,
    ) {
        if out.contains_key(&pid) || !visiting.insert(pid) || depth > 256 {
            return;
        }
        let base = by_pid[&pid];
        let mut descendant_count = 0usize;
        let mut cpu_sum = base.cpu_pct;
        let mut gpu_sum = base.gpu_pct;
        let mut gpu_mem = base.gpu_memory_bytes;
        let mut mem = base.memory_bytes;
        let mut virt = base.virtual_bytes;
        let mut disk_r = base.disk_read_bytes;
        let mut disk_w = base.disk_write_bytes;
        let mut disk_r_rate = base.disk_read_rate;
        let mut disk_w_rate = base.disk_write_rate;

        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                compute_summary(kid, depth + 1, by_pid, children, visiting, out);
                if let Some(sub) = out.get(&kid) {
                    descendant_count += 1 + sub.descendant_count;
                    cpu_sum += sub.aggregated.cpu_pct;
                    gpu_sum += sub.aggregated.gpu_pct;
                    gpu_mem = gpu_mem.saturating_add(sub.aggregated.gpu_memory_bytes);
                    mem = mem.saturating_add(sub.aggregated.memory_bytes);
                    virt = virt.saturating_add(sub.aggregated.virtual_bytes);
                    disk_r = disk_r.saturating_add(sub.aggregated.disk_read_bytes);
                    disk_w = disk_w.saturating_add(sub.aggregated.disk_write_bytes);
                    disk_r_rate += sub.aggregated.disk_read_rate;
                    disk_w_rate += sub.aggregated.disk_write_rate;
                }
            }
        }

        visiting.remove(&pid);
        let mut aggregated = base.clone();
        aggregated.cpu_pct = cpu_sum.clamp(0.0, 100.0);
        aggregated.gpu_pct = gpu_sum.clamp(0.0, 100.0);
        aggregated.gpu_memory_bytes = gpu_mem;
        aggregated.memory_bytes = mem;
        aggregated.virtual_bytes = virt;
        aggregated.disk_read_bytes = disk_r;
        aggregated.disk_write_bytes = disk_w;
        aggregated.disk_read_rate = disk_r_rate;
        aggregated.disk_write_rate = disk_w_rate;

        out.insert(
            pid,
            SubtreeSummary {
                descendant_count,
                aggregated,
            },
        );
    }

    let mut summaries: HashMap<u32, SubtreeSummary> = HashMap::with_capacity(visible_pids.len());
    let mut visiting = HashSet::new();
    for &root in &roots {
        compute_summary(root, 0, &by_pid, &children, &mut visiting, &mut summaries);
    }

    let display_entry = |pid: u32| -> &ProcessEntry {
        let has_kids = children.get(&pid).is_some_and(|k| !k.is_empty());
        let is_exp = has_kids && (has_active_filter || expanded_pids.contains(&pid));
        if has_kids && !is_exp {
            summaries
                .get(&pid)
                .map(|s| &s.aggregated)
                .unwrap_or_else(|| by_pid[&pid])
        } else {
            by_pid[&pid]
        }
    };

    roots.sort_by(|a, b| {
        compare_with_pin(
            display_entry(*a),
            display_entry(*b),
            sort_key,
            sort_dir,
            pinned_order,
        )
    });
    for list in children.values_mut() {
        list.sort_by(|a, b| {
            compare_with_pin(by_pid[a], by_pid[b], sort_key, sort_dir, pinned_order)
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        pid: u32,
        depth: usize,
        by_pid: &HashMap<u32, &ProcessEntry>,
        children: &HashMap<u32, Vec<u32>>,
        summaries: &HashMap<u32, SubtreeSummary>,
        expanded_pids: &HashSet<u32>,
        force_expand: bool,
        visited: &mut HashSet<u32>,
        rows: &mut Vec<DisplayProcessRow>,
    ) {
        if !visited.insert(pid) || depth > 256 {
            return;
        }
        let Some(&base_entry) = by_pid.get(&pid) else {
            return;
        };
        let kids = children.get(&pid);
        let direct_count = kids.map_or(0, Vec::len);
        let has_children = direct_count > 0;
        let is_expanded = has_children && (force_expand || expanded_pids.contains(&pid));

        let (entry, child_count) = if has_children && !is_expanded {
            if let Some(sub) = summaries.get(&pid) {
                (sub.aggregated.clone(), sub.descendant_count)
            } else {
                (base_entry.clone(), direct_count)
            }
        } else {
            (base_entry.clone(), direct_count)
        };

        rows.push(DisplayProcessRow {
            entry,
            depth,
            has_children,
            child_count,
            is_expanded,
        });

        if is_expanded && let Some(kids) = kids {
            for &kid in kids {
                walk(
                    kid,
                    depth + 1,
                    by_pid,
                    children,
                    summaries,
                    expanded_pids,
                    force_expand,
                    visited,
                    rows,
                );
            }
        }
    }

    let mut rows = Vec::with_capacity(visible_pids.len());
    let mut visited = HashSet::with_capacity(visible_pids.len());

    for root in roots {
        walk(
            root,
            0,
            &by_pid,
            &children,
            &summaries,
            expanded_pids,
            has_active_filter,
            &mut visited,
            &mut rows,
        );
    }

    rows
}
