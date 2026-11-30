use super::types::GateType;
use fixedbitset::FixedBitSet;
use std::collections::HashMap;
use std::sync::Arc;

/// Sentinel indicating no connection (equivalent to Option::None)
pub const NO_SOURCE: u32 = u32::MAX;

#[derive(Debug, Clone)]
pub struct LutBinding {
    pub inputs: [u32; 6],
    pub num_inputs: u8,
    pub table: Arc<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct SoAGateStorage {
    // Hot simulation data (evaluated in tight loops across cache lines)
    pub states: Vec<u8>, // 0b00 = Floating, 0b01 = Low, 0b10 = High, 0b11 = Contention
    pub in_queue: FixedBitSet, // 1 bit per gate: true if gate is currently in event_queue
    pub depths: Vec<u32>, // Topological depth (Tarjan SCC depth)

    // Cold topology data
    pub gate_types: Vec<GateType>, // Gate primitive type
    pub sources: Vec<[u32; 2]>, // Input A and Input B source gate indices (NO_SOURCE if unconnected)
    pub dependents: Vec<Vec<u32>>, // Dynamic forward adjacency lists (cleared on `freeze_csr`)

    // Compact Compressed Sparse Row (CSR) adjacency for frozen compiled circuits
    pub csr_offsets: Vec<u32>,
    pub csr_targets: Vec<u32>,
    pub csr_frozen_len: usize,
    pub extra_dependents: HashMap<u32, Vec<u32>>,

    // Sparse LUT-6 bindings (allocated only when GateType::Lut gates are present)
    pub lut_bindings: Vec<LutBinding>,
    pub gate_to_lut: Vec<u32>,

    // Allocation tracking
    pub allocated: FixedBitSet, // 1 bit per slot: true if active, false if freed
    pub free_list: Vec<u32>,    // Reusable slot indices
    len: usize,                 // Count of actively allocated gates
}

impl Default for SoAGateStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl SoAGateStorage {
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            states: Vec::with_capacity(capacity),
            in_queue: FixedBitSet::with_capacity(capacity),
            depths: Vec::with_capacity(capacity),
            gate_types: Vec::with_capacity(capacity),
            sources: Vec::with_capacity(capacity),
            dependents: Vec::with_capacity(capacity),
            csr_offsets: Vec::new(),
            csr_targets: Vec::new(),
            csr_frozen_len: 0,
            extra_dependents: HashMap::new(),
            lut_bindings: Vec::new(),
            gate_to_lut: Vec::new(),
            allocated: FixedBitSet::with_capacity(capacity),
            free_list: Vec::new(),
            len: 0,
        }
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub fn capacity(&self) -> usize {
        self.states.len()
    }

    #[inline(always)]
    pub fn contains(&self, idx: usize) -> bool {
        idx < self.states.len() && self.allocated.contains(idx)
    }

    #[inline(always)]
    pub fn is_csr_frozen(&self) -> bool {
        self.csr_frozen_len > 0 && self.dependents.is_empty()
    }

    #[inline]
    pub fn csr_targets_for(&self, idx: usize) -> &[u32] {
        if idx < self.csr_frozen_len && idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[idx] as usize;
            let end = self.csr_offsets[idx + 1] as usize;
            &self.csr_targets[start..end]
        } else {
            &[]
        }
    }

    #[inline]
    pub fn dependent_count(&self, idx: usize) -> usize {
        if idx < self.csr_frozen_len && idx + 1 < self.csr_offsets.len() {
            let csr_len = (self.csr_offsets[idx + 1] - self.csr_offsets[idx]) as usize;
            let extra_len = self
                .extra_dependents
                .get(&(idx as u32))
                .map(|v| v.len())
                .unwrap_or(0);
            csr_len + extra_len
        } else {
            let dyn_idx = idx.saturating_sub(self.csr_frozen_len);
            self.dependents.get(dyn_idx).map(|v| v.len()).unwrap_or(0)
        }
    }

    #[inline]
    pub fn dependent_at(&self, idx: usize, edge_idx: usize) -> Option<usize> {
        if idx < self.csr_frozen_len && idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[idx] as usize;
            let end = self.csr_offsets[idx + 1] as usize;
            let csr_len = end - start;
            if edge_idx < csr_len {
                let target = self.csr_targets[start + edge_idx];
                if target == NO_SOURCE {
                    None
                } else {
                    Some(target as usize)
                }
            } else {
                self.extra_dependents
                    .get(&(idx as u32))
                    .and_then(|v| v.get(edge_idx - csr_len))
                    .map(|&d| d as usize)
            }
        } else {
            let dyn_idx = idx.saturating_sub(self.csr_frozen_len);
            self.dependents
                .get(dyn_idx)
                .and_then(|v| v.get(edge_idx))
                .map(|&d| d as usize)
        }
    }

    #[inline]
    pub fn for_each_dependent<F: FnMut(usize)>(&self, idx: usize, mut f: F) {
        if idx < self.csr_frozen_len && idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[idx] as usize;
            let end = self.csr_offsets[idx + 1] as usize;
            for &dep in &self.csr_targets[start..end] {
                if dep != NO_SOURCE {
                    f(dep as usize);
                }
            }
            if let Some(extra) = self.extra_dependents.get(&(idx as u32)) {
                for &dep in extra {
                    f(dep as usize);
                }
            }
        } else {
            let dyn_idx = idx.saturating_sub(self.csr_frozen_len);
            if let Some(list) = self.dependents.get(dyn_idx) {
                for &dep in list {
                    f(dep as usize);
                }
            }
        }
    }

    /// Packs current `dependents` into flat CSR arrays and releases per-gate `Vec<u32>` heap buffers.
    pub fn freeze_csr(&mut self) {
        let cap = self.states.len();
        if cap == 0 {
            return;
        }

        let mut new_offsets = Vec::with_capacity(cap + 1);
        let mut total_edges = 0usize;
        for idx in 0..cap {
            new_offsets.push(total_edges as u32);
            self.for_each_dependent(idx, |_| {
                total_edges += 1;
            });
        }
        new_offsets.push(total_edges as u32);

        let mut new_targets = Vec::with_capacity(total_edges);
        for idx in 0..cap {
            self.for_each_dependent(idx, |dep| {
                new_targets.push(dep as u32);
            });
        }

        self.csr_offsets = new_offsets;
        self.csr_targets = new_targets;
        self.csr_frozen_len = cap;
        self.dependents = Vec::new();
        self.extra_dependents.clear();
    }

    #[inline]
    fn add_dependent_edge(&mut self, src_idx: usize, tgt_idx: usize) {
        let tgt_u32 = tgt_idx as u32;
        if src_idx < self.csr_frozen_len && src_idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[src_idx] as usize;
            let end = self.csr_offsets[src_idx + 1] as usize;
            if self.csr_targets[start..end].contains(&tgt_u32) {
                return;
            }
            let entry = self.extra_dependents.entry(src_idx as u32).or_default();
            if !entry.contains(&tgt_u32) {
                entry.push(tgt_u32);
            }
        } else {
            let dyn_idx = src_idx - self.csr_frozen_len;
            while self.dependents.len() <= dyn_idx {
                self.dependents.push(Vec::new());
            }
            if !self.dependents[dyn_idx].contains(&tgt_u32) {
                self.dependents[dyn_idx].push(tgt_u32);
            }
        }
    }

    #[inline]
    fn remove_dependent_edge(&mut self, src_idx: usize, tgt_idx: usize) {
        let tgt_u32 = tgt_idx as u32;
        if src_idx < self.csr_frozen_len && src_idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[src_idx] as usize;
            let end = self.csr_offsets[src_idx + 1] as usize;
            for slot in &mut self.csr_targets[start..end] {
                if *slot == tgt_u32 {
                    *slot = NO_SOURCE;
                }
            }
            if let Some(extra) = self.extra_dependents.get_mut(&(src_idx as u32)) {
                extra.retain(|&x| x != tgt_u32);
                if extra.is_empty() {
                    self.extra_dependents.remove(&(src_idx as u32));
                }
            }
        } else {
            let dyn_idx = src_idx - self.csr_frozen_len;
            if let Some(list) = self.dependents.get_mut(dyn_idx) {
                list.retain(|&x| x != tgt_u32);
            }
        }
    }

    #[inline]
    fn clear_dependents_of(&mut self, idx: usize) {
        if idx < self.csr_frozen_len && idx + 1 < self.csr_offsets.len() {
            let start = self.csr_offsets[idx] as usize;
            let end = self.csr_offsets[idx + 1] as usize;
            for slot in &mut self.csr_targets[start..end] {
                *slot = NO_SOURCE;
            }
            self.extra_dependents.remove(&(idx as u32));
        } else {
            let dyn_idx = idx - self.csr_frozen_len;
            if let Some(list) = self.dependents.get_mut(dyn_idx) {
                list.clear();
            }
        }
    }

    pub fn insert(&mut self, gate_type: GateType, initial_state: u8) -> usize {
        if let Some(recycled_idx) = self.free_list.pop() {
            let idx = recycled_idx as usize;
            self.states[idx] = initial_state;
            self.gate_types[idx] = gate_type;
            self.sources[idx] = [NO_SOURCE, NO_SOURCE];
            self.clear_dependents_of(idx);
            self.depths[idx] = 0;
            if idx < self.gate_to_lut.len() {
                self.gate_to_lut[idx] = NO_SOURCE;
            }
            self.in_queue.set(idx, false);
            self.allocated.insert(idx);
            self.len += 1;
            idx
        } else {
            let idx = self.states.len();
            self.states.push(initial_state);
            self.gate_types.push(gate_type);
            self.sources.push([NO_SOURCE, NO_SOURCE]);
            let dyn_idx = idx - self.csr_frozen_len;
            while self.dependents.len() <= dyn_idx {
                self.dependents.push(Vec::new());
            }
            self.depths.push(0);

            if idx >= self.in_queue.len() {
                self.in_queue.grow((idx + 64).max(self.in_queue.len() * 2));
            }
            if idx >= self.allocated.len() {
                self.allocated
                    .grow((idx + 64).max(self.allocated.len() * 2));
            }

            self.in_queue.set(idx, false);
            self.allocated.insert(idx);
            self.len += 1;
            idx
        }
    }

    pub fn insert_lut(&mut self, initial_state: u8, num_inputs: u8, table: Arc<Vec<u8>>) -> usize {
        let idx = self.insert(GateType::Lut, initial_state);
        if self.gate_to_lut.len() <= idx {
            self.gate_to_lut.resize(idx + 1, NO_SOURCE);
        }
        let binding_idx = self.lut_bindings.len();
        self.lut_bindings.push(LutBinding {
            inputs: [NO_SOURCE; 6],
            num_inputs: num_inputs.min(6),
            table,
        });
        self.gate_to_lut[idx] = binding_idx as u32;
        idx
    }

    #[inline]
    pub fn lut_binding(&self, gate_idx: usize) -> Option<&LutBinding> {
        let b_idx = *self.gate_to_lut.get(gate_idx)?;
        if b_idx == NO_SOURCE {
            None
        } else {
            self.lut_bindings.get(b_idx as usize)
        }
    }

    pub fn remove(&mut self, idx: usize) {
        if !self.contains(idx) {
            return;
        }

        self.allocated.set(idx, false);
        self.in_queue.set(idx, false);
        self.free_list.push(idx as u32);
        self.clear_dependents_of(idx);
        self.sources[idx] = [NO_SOURCE, NO_SOURCE];
        if idx < self.gate_to_lut.len() {
            let b = self.gate_to_lut[idx];
            if b != NO_SOURCE && (b as usize) < self.lut_bindings.len() {
                self.lut_bindings[b as usize].inputs = [NO_SOURCE; 6];
            }
            self.gate_to_lut[idx] = NO_SOURCE;
        }
        self.states[idx] = 0b00;
        self.len -= 1;
    }

    pub fn clear(&mut self) {
        self.states.clear();
        self.in_queue.clear();
        self.depths.clear();
        self.gate_types.clear();
        self.sources.clear();
        self.dependents.clear();
        self.csr_offsets.clear();
        self.csr_targets.clear();
        self.csr_frozen_len = 0;
        self.extra_dependents.clear();
        self.lut_bindings.clear();
        self.gate_to_lut.clear();
        self.allocated.clear();
        self.free_list.clear();
        self.len = 0;
    }

    #[inline]
    fn has_other_input_from(&self, tgt_idx: usize, skip_port: usize, src_u32: u32) -> bool {
        if self.gate_types[tgt_idx] == GateType::Lut
            && let Some(b_idx) = self.gate_to_lut.get(tgt_idx).copied()
            && b_idx != NO_SOURCE
            && let Some(binding) = self.lut_bindings.get(b_idx as usize)
        {
            for (p, &s) in binding.inputs[..binding.num_inputs as usize]
                .iter()
                .enumerate()
            {
                if p != skip_port && s == src_u32 {
                    return true;
                }
            }
            return false;
        }
        let other_p = 1 - skip_port;
        self.sources[tgt_idx][other_p] == src_u32
    }

    pub fn connect(&mut self, src_idx: usize, tgt_idx: usize, port: u8) {
        assert!(
            self.contains(src_idx),
            "Source gate index out of bounds: {}",
            src_idx
        );
        assert!(
            self.contains(tgt_idx),
            "Target gate index out of bounds: {}",
            tgt_idx
        );

        let p = if self.gate_types[tgt_idx] == GateType::Lut {
            usize::from(port).min(5)
        } else {
            usize::from(port != 0)
        };

        let prev_src = if self.gate_types[tgt_idx] == GateType::Lut
            && let Some(b_idx) = self.gate_to_lut.get(tgt_idx).copied()
            && b_idx != NO_SOURCE
        {
            self.lut_bindings[b_idx as usize].inputs[p]
        } else {
            self.sources[tgt_idx][p]
        };

        if prev_src == src_idx as u32 {
            return;
        }

        if prev_src != NO_SOURCE
            && !self.has_other_input_from(tgt_idx, p, prev_src)
            && self.contains(prev_src as usize)
        {
            self.remove_dependent_edge(prev_src as usize, tgt_idx);
        }

        if self.gate_types[tgt_idx] == GateType::Lut
            && let Some(b_idx) = self.gate_to_lut.get(tgt_idx).copied()
            && b_idx != NO_SOURCE
        {
            self.lut_bindings[b_idx as usize].inputs[p] = src_idx as u32;
            if p < 2 {
                self.sources[tgt_idx][p] = src_idx as u32;
            }
        } else {
            self.sources[tgt_idx][p] = src_idx as u32;
        }

        self.add_dependent_edge(src_idx, tgt_idx);
    }

    pub fn disconnect_input(&mut self, tgt_idx: usize, port: u8) -> bool {
        if !self.contains(tgt_idx) {
            return false;
        }

        let is_lut = self.gate_types[tgt_idx] == GateType::Lut;
        let p = if is_lut {
            usize::from(port).min(5)
        } else {
            usize::from(port != 0)
        };

        let prev_src = if is_lut
            && let Some(b_idx) = self.gate_to_lut.get(tgt_idx).copied()
            && b_idx != NO_SOURCE
        {
            self.lut_bindings[b_idx as usize].inputs[p]
        } else {
            self.sources[tgt_idx][p]
        };

        if prev_src == NO_SOURCE {
            return false;
        }

        if is_lut
            && let Some(b_idx) = self.gate_to_lut.get(tgt_idx).copied()
            && b_idx != NO_SOURCE
        {
            self.lut_bindings[b_idx as usize].inputs[p] = NO_SOURCE;
            if p < 2 {
                self.sources[tgt_idx][p] = NO_SOURCE;
            }
        } else {
            self.sources[tgt_idx][p] = NO_SOURCE;
        }

        if !self.has_other_input_from(tgt_idx, p, prev_src) && self.contains(prev_src as usize) {
            self.remove_dependent_edge(prev_src as usize, tgt_idx);
        }
        true
    }

    #[inline(always)]
    pub fn depth(&self, idx: usize) -> u32 {
        self.depths[idx]
    }

    #[inline(always)]
    pub fn set_depth(&mut self, idx: usize, depth: u32) {
        self.depths[idx] = depth;
    }
}
