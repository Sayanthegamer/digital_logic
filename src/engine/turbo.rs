use super::simulator::Simulator;
use super::storage::NO_SOURCE;
use super::types::{ChipBlueprint, GateType, OutputSource};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExecutionMode {
    /// Reference event-driven Pure-NAND simulator.
    #[default]
    Standard,
    /// Flat topologically scheduled combinational/sequential fast-path evaluator.
    TurboFastPath,
    /// Native machine-code JIT compiled via Cranelift (falls back cleanly if unavailable).
    TurboJit,
}

impl ExecutionMode {
    pub fn label(self) -> &'static str {
        match self {
            ExecutionMode::Standard => "Pure-NAND",
            ExecutionMode::TurboFastPath => "Turbo Fast-Path",
            ExecutionMode::TurboJit => "Turbo JIT",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurboStatus {
    pub requested_mode: ExecutionMode,
    pub active_mode: ExecutionMode,
    pub compiled_gates: usize,
    pub cyclic_gates: usize,
    pub parity_verified: bool,
    pub compile_time_us: u64,
    pub fallback_reason: Option<String>,
}

#[derive(Clone, Copy, Debug)]
enum TurboOpKind {
    Output,
    Nand,
    TriStateBuffer,
    BusResolver,
    Lut {
        num_inputs: u8,
        inputs: [u32; 6],
        table_idx: u32,
    },
}

#[derive(Clone, Copy, Debug)]
struct TurboOp {
    dst: u32,
    src_a: u32,
    src_b: u32,
    kind: TurboOpKind,
}

#[derive(Clone, Debug)]
struct TurboScc {
    ops: Vec<TurboOp>,
    is_cyclic: bool,
}

/// Verified exhaustive truth table for a purely combinational Pure-NAND `ChipBlueprint`.
#[derive(Clone, Debug)]
pub struct VerifiedSubchipLut {
    pub blueprint_name: String,
    pub num_inputs: usize,
    pub num_outputs: usize,
    /// Row-major `outputs` packed per 2-state input index (`0..(1 << num_inputs)`).
    pub table: Vec<u32>,
    pub verified_combinations: usize,
}

impl VerifiedSubchipLut {
    #[inline]
    pub fn eval(&self, input_mask: usize) -> u32 {
        self.table.get(input_mask).copied().unwrap_or(0)
    }
}

/// Exhaustively compiles and verifies a purely combinational `ChipBlueprint` (up to 10 inputs)
/// directly against the Pure-NAND `Simulator`.
pub fn compile_verified_subchip_lut(
    blueprint: &ChipBlueprint,
    library: &[ChipBlueprint],
) -> Result<VerifiedSubchipLut, String> {
    if blueprint.inputs == 0 || blueprint.inputs > 10 {
        return Err(format!(
            "LUT verification supports 1..=10 inputs (got {})",
            blueprint.inputs
        ));
    }
    if blueprint.outputs > 32 {
        return Err(format!(
            "LUT verification supports <= 32 outputs (got {})",
            blueprint.outputs
        ));
    }

    let mut temp_lib = library.to_vec();
    let bp_idx = temp_lib.len();
    temp_lib.push(blueprint.clone());

    let mut sim = Simulator::new();
    let interface = sim.instantiate_chip(bp_idx, &temp_lib)?;

    // Reject blueprints containing any feedback cycle (e.g., SR latches, flip-flops, oscillators)
    {
        let n = sim.nodes.states.len();
        let mut active = Vec::new();
        let mut is_active = vec![false; n];
        for (idx, flag) in is_active.iter_mut().enumerate() {
            if sim.nodes.contains(idx) && sim.nodes.gate_types[idx] != GateType::Input {
                active.push(idx);
                *flag = true;
            }
        }
        let mut in_deg = vec![0u32; n];
        for &g in &active {
            for s in sim.nodes.sources[g] {
                if s != NO_SOURCE {
                    let su = s as usize;
                    if su < n && is_active[su] {
                        in_deg[g] += 1;
                    }
                }
            }
        }
        let mut q = VecDeque::new();
        for &g in &active {
            if in_deg[g] == 0 {
                q.push_back(g);
            }
        }
        let mut visited_count = 0usize;
        while let Some(u) = q.pop_front() {
            visited_count += 1;
            sim.nodes.for_each_dependent(u, |dep| {
                if dep < n && is_active[dep] && in_deg[dep] > 0 {
                    in_deg[dep] -= 1;
                    if in_deg[dep] == 0 {
                        q.push_back(dep);
                    }
                }
            });
        }
        if visited_count < active.len() {
            return Err(format!(
                "Blueprint '{}' contains sequential feedback loops and cannot be collapsed into a combinational LUT",
                blueprint.name
            ));
        }
    }

    let mut in_gates = Vec::with_capacity(blueprint.inputs);
    for targets in &interface.inputs {
        let g = sim.add_gate(GateType::Input);
        for &(tgt, port) in targets {
            sim.connect(g, tgt, port);
        }
        in_gates.push(g);
    }

    let read_outputs = |sim: &Simulator, in_gates: &[usize]| -> u32 {
        let mut out_val = 0u32;
        for (bit, src) in interface.outputs.iter().enumerate() {
            let high = match *src {
                OutputSource::DrivenByGate(g) => sim.get_state(g),
                OutputSource::PassedThrough(in_idx) => {
                    in_gates.get(in_idx).is_some_and(|&g| sim.get_state(g))
                }
                OutputSource::Floating => false,
            };
            if high {
                out_val |= 1u32 << bit;
            }
        }
        out_val
    };

    let combos = 1usize << blueprint.inputs;
    let mut table = vec![0u32; combos];

    for (mask, slot) in table.iter_mut().enumerate() {
        for (bit, &in_g) in in_gates.iter().enumerate() {
            sim.set_input(in_g, ((mask >> bit) & 1) != 0);
        }
        sim.propagate_events(10_000).map_err(|e| {
            format!(
                "Blueprint '{}' oscillated during LUT build: {e}",
                blueprint.name
            )
        })?;
        *slot = read_outputs(&sim, &in_gates);
    }

    // Second pass in reverse order to verify no hidden sequential state / latch memory!
    for mask in (0..combos).rev() {
        for (bit, &in_g) in in_gates.iter().enumerate() {
            sim.set_input(in_g, ((mask >> bit) & 1) != 0);
        }
        sim.propagate_events(10_000).map_err(|e| {
            format!(
                "Blueprint '{}' oscillated during parity pass: {e}",
                blueprint.name
            )
        })?;
        let out_val = read_outputs(&sim, &in_gates);
        if out_val != table[mask] {
            return Err(format!(
                "Blueprint '{}' is stateful (output depended on prior state at mask 0x{:X})",
                blueprint.name, mask
            ));
        }
    }

    Ok(VerifiedSubchipLut {
        blueprint_name: blueprint.name.clone(),
        num_inputs: blueprint.inputs,
        num_outputs: blueprint.outputs,
        table,
        verified_combinations: combos,
    })
}

#[cfg(all(
    feature = "jit",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "s390x"
    )
))]
struct JitKernel {
    _module: cranelift_jit::JITModule,
    /// Runs up to `max_passes` full topological sweeps until `changed == 0`.
    /// Returns total state changes (>= 0) on settle, or -1 if `max_passes` was exceeded.
    func: extern "C" fn(*mut u8, u32) -> i32,
}

#[cfg(all(
    feature = "jit",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "s390x"
    )
))]
// SAFETY: The compiled Cranelift machine code is immutable and operates purely on the
// `*mut u8` state slice passed into each invocation without shared mutable globals.
unsafe impl Send for JitKernel {}

#[cfg(all(
    feature = "jit",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "s390x"
    )
))]
unsafe impl Sync for JitKernel {}

#[derive(Default)]
pub struct TurboEngine {
    sccs: Vec<TurboScc>,
    all_dst_gates: Vec<u32>,
    lut_tables: Vec<Arc<Vec<u8>>>,
    num_states: usize,
    has_peripherals: bool,
    status: TurboStatus,
    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    jit: Option<JitKernel>,
}

impl TurboEngine {
    pub fn status(&self) -> &TurboStatus {
        &self.status
    }

    /// Compiles the current `Simulator` gate graph into a Turbo Fast-Path or Cranelift JIT kernel
    /// and verifies parity against the Pure-NAND reference engine.
    pub fn compile_from_simulator(sim: &Simulator, requested: ExecutionMode) -> Self {
        let start = Instant::now();
        if requested == ExecutionMode::Standard {
            return Self {
                status: TurboStatus {
                    requested_mode: ExecutionMode::Standard,
                    active_mode: ExecutionMode::Standard,
                    parity_verified: true,
                    ..Default::default()
                },
                ..Default::default()
            };
        }

        let n = sim.nodes.states.len();
        let mut active_gates: Vec<usize> = Vec::new();
        for idx in 0..n {
            if !sim.nodes.contains(idx) {
                continue;
            }
            match sim.nodes.gate_types[idx] {
                GateType::Input => {}
                GateType::Output
                | GateType::Nand
                | GateType::TriStateBuffer
                | GateType::BusResolver
                | GateType::Lut => active_gates.push(idx),
            }
        }

        // Iterative Tarjan's SCC condensation topological sort over active non-input gates.
        // Unlike naive Kahn's sort, this schedules every combinational gate downstream of a
        // flip-flop / SR-latch cycle in exact topological order, cutting settle passes from ~6-8 to 1-2.
        let mut gate_to_local = vec![u32::MAX; n];
        for (local_idx, &g) in active_gates.iter().enumerate() {
            gate_to_local[g] = local_idx as u32;
        }
        let m = active_gates.len();
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); m];
        let mut has_self_loop = vec![false; m];
        for (u_local, &u_gate) in active_gates.iter().enumerate() {
            sim.nodes.for_each_dependent(u_gate, |dep| {
                if dep < n {
                    let v_local = gate_to_local[dep];
                    if v_local != u32::MAX {
                        let v = v_local as usize;
                        if v == u_local {
                            has_self_loop[u_local] = true;
                        } else {
                            adj[u_local].push(v);
                        }
                    }
                }
            });
        }

        let mut index_counter = 0u32;
        let mut indices = vec![u32::MAX; m];
        let mut lowlink = vec![0u32; m];
        let mut on_stack = vec![false; m];
        let mut tarjan_stack: Vec<usize> = Vec::with_capacity(m);
        let mut call_stack: Vec<(usize, usize)> = Vec::with_capacity(m);
        let mut sccs: Vec<Vec<usize>> = Vec::new();

        for start_v in 0..m {
            if indices[start_v] != u32::MAX {
                continue;
            }
            indices[start_v] = index_counter;
            lowlink[start_v] = index_counter;
            index_counter += 1;
            tarjan_stack.push(start_v);
            on_stack[start_v] = true;
            call_stack.push((start_v, 0));

            while let Some((v, next_edge)) = call_stack.last_mut() {
                let v_idx = *v;
                if *next_edge < adj[v_idx].len() {
                    let w = adj[v_idx][*next_edge];
                    *next_edge += 1;
                    if indices[w] == u32::MAX {
                        indices[w] = index_counter;
                        lowlink[w] = index_counter;
                        index_counter += 1;
                        tarjan_stack.push(w);
                        on_stack[w] = true;
                        call_stack.push((w, 0));
                    } else if on_stack[w] {
                        lowlink[v_idx] = lowlink[v_idx].min(indices[w]);
                    }
                } else {
                    if lowlink[v_idx] == indices[v_idx] {
                        let mut comp = Vec::new();
                        while let Some(w) = tarjan_stack.pop() {
                            on_stack[w] = false;
                            comp.push(w);
                            if w == v_idx {
                                break;
                            }
                        }
                        sccs.push(comp);
                    }
                    call_stack.pop();
                    if let Some(&(parent, _)) = call_stack.last() {
                        lowlink[parent] = lowlink[parent].min(lowlink[v_idx]);
                    }
                }
            }
        }

        // Tarjan emits SCCs in reverse topological order; reversing yields exact condensation topo order.
        // Because the condensation graph is a DAG, settling each SCC in topological order reaches the
        // exact global fixed-point in ONE single walk (and acyclic gates run once with zero diff checks).
        let mut turbo_sccs: Vec<TurboScc> = Vec::with_capacity(sccs.len());
        let mut all_dst_gates: Vec<u32> = Vec::with_capacity(m);
        let mut lut_tables: Vec<Arc<Vec<u8>>> = Vec::new();
        let mut cyclic_gates = 0usize;
        let mut in_comp = vec![false; m];

        let mut build_op = |g: usize| -> Option<TurboOp> {
            let srcs = sim.nodes.sources[g];
            let kind = match sim.nodes.gate_types[g] {
                GateType::Output => TurboOpKind::Output,
                GateType::Nand => TurboOpKind::Nand,
                GateType::TriStateBuffer => TurboOpKind::TriStateBuffer,
                GateType::BusResolver => TurboOpKind::BusResolver,
                GateType::Lut => {
                    let b_idx = sim.nodes.gate_to_lut[g] as usize;
                    let binding = &sim.nodes.lut_bindings[b_idx];
                    let table_idx = lut_tables.len() as u32;
                    lut_tables.push(Arc::clone(&binding.table));
                    TurboOpKind::Lut {
                        num_inputs: binding.num_inputs.min(6),
                        inputs: binding.inputs,
                        table_idx,
                    }
                }
                _ => return None,
            };
            Some(TurboOp {
                dst: g as u32,
                src_a: srcs[0],
                src_b: srcs[1],
                kind,
            })
        };

        for mut comp in sccs.into_iter().rev() {
            let is_cyclic = comp.len() > 1 || (comp.len() == 1 && has_self_loop[comp[0]]);
            if is_cyclic {
                cyclic_gates += comp.len();
                if comp.len() > 1 {
                    // Order gates inside a cyclic SCC by BFS from gates receiving external inputs
                    // so signals flow forward through flip-flop latches in minimal micro-passes.
                    comp.sort_unstable();
                    for &v in &comp {
                        in_comp[v] = true;
                    }
                    let mut bfs_order = Vec::with_capacity(comp.len());
                    let mut seen = vec![false; comp.len()];
                    let mut q = VecDeque::new();
                    for (ci, &v) in comp.iter().enumerate() {
                        let g = active_gates[v];
                        let has_ext = sim.nodes.sources[g].iter().any(|&s| {
                            s != NO_SOURCE
                                && (s as usize) < n
                                && (gate_to_local[s as usize] == u32::MAX
                                    || !in_comp[gate_to_local[s as usize] as usize])
                        });
                        if has_ext {
                            seen[ci] = true;
                            q.push_back(v);
                        }
                    }
                    while let Some(v) = q.pop_front() {
                        bfs_order.push(v);
                        for &w in &adj[v] {
                            if in_comp[w]
                                && let Ok(ci) = comp.binary_search(&w)
                                && !seen[ci]
                            {
                                seen[ci] = true;
                                q.push_back(w);
                            }
                        }
                    }
                    for (ci, &v) in comp.iter().enumerate() {
                        if !seen[ci] {
                            bfs_order.push(v);
                        }
                        in_comp[v] = false;
                    }
                    comp = bfs_order;
                }
            }

            let mut scc_ops = Vec::with_capacity(comp.len());
            for local_v in comp {
                let g = active_gates[local_v];
                if let Some(op) = build_op(g) {
                    all_dst_gates.push(op.dst);
                    scc_ops.push(op);
                }
            }
            if !scc_ops.is_empty() {
                turbo_sccs.push(TurboScc {
                    ops: scc_ops,
                    is_cyclic,
                });
            }
        }

        let mut engine = Self {
            sccs: turbo_sccs,
            all_dst_gates,
            lut_tables,
            num_states: n,
            has_peripherals: !sim.peripherals.is_empty(),
            status: TurboStatus {
                requested_mode: requested,
                active_mode: ExecutionMode::TurboFastPath,
                compiled_gates: active_gates.len(),
                cyclic_gates,
                parity_verified: false,
                compile_time_us: 0,
                fallback_reason: None,
            },
            #[cfg(all(
                feature = "jit",
                any(
                    target_arch = "x86_64",
                    target_arch = "aarch64",
                    target_arch = "riscv64",
                    target_arch = "s390x"
                )
            ))]
            jit: None,
        };

        if requested == ExecutionMode::TurboJit {
            #[cfg(all(
                feature = "jit",
                any(
                    target_arch = "x86_64",
                    target_arch = "aarch64",
                    target_arch = "riscv64",
                    target_arch = "s390x"
                )
            ))]
            {
                match Self::compile_cranelift_kernel(&engine.sccs, &engine.lut_tables, n) {
                    Ok(kernel) => {
                        engine.jit = Some(kernel);
                        engine.status.active_mode = ExecutionMode::TurboJit;
                    }
                    Err(reason) => {
                        engine.status.active_mode = ExecutionMode::TurboFastPath;
                        engine.status.fallback_reason = Some(reason);
                    }
                }
            }
            #[cfg(not(all(
                feature = "jit",
                any(
                    target_arch = "x86_64",
                    target_arch = "aarch64",
                    target_arch = "riscv64",
                    target_arch = "s390x"
                )
            )))]
            {
                engine.status.active_mode = ExecutionMode::TurboFastPath;
                engine.status.fallback_reason = Some(
                    "Cranelift JIT unavailable on this build/architecture; using Turbo Fast-Path"
                        .to_string(),
                );
            }
        }

        // Parity self-test against Pure-NAND reference simulator
        if engine.verify_parity_against(sim) {
            engine.status.parity_verified = true;
        } else {
            return Self::fallback(
                requested,
                "Parity self-test diverged from Pure-NAND; reverted to Standard",
                start,
            );
        }

        engine.status.compile_time_us = start.elapsed().as_micros() as u64;
        engine
    }

    fn fallback(requested: ExecutionMode, reason: &str, start: Instant) -> Self {
        Self {
            status: TurboStatus {
                requested_mode: requested,
                active_mode: ExecutionMode::Standard,
                parity_verified: true,
                compile_time_us: start.elapsed().as_micros() as u64,
                fallback_reason: Some(reason.to_string()),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn wake_all_domains(sim: &mut Simulator) {
        if !sim.sleep_domains.iter().any(|d| d.is_sleeping) {
            return;
        }
        let mut domains = std::mem::take(&mut sim.sleep_domains);
        for d in &mut domains {
            if d.is_sleeping {
                d.wake(sim);
            }
        }
        sim.sleep_domains = domains;
    }

    fn verify_parity_against(&self, sim: &Simulator) -> bool {
        let mut ref_sim = sim.clone();
        let mut turbo_sim = sim.clone();
        Self::wake_all_domains(&mut ref_sim);
        Self::wake_all_domains(&mut turbo_sim);

        // Enqueue all active gates in reference so both settle from the same snapshot
        for &dst in &self.all_dst_gates {
            ref_sim.enqueue_internal(dst as usize);
        }
        let ref_ok = ref_sim.propagate_events(10_000).is_ok();
        let turbo_ok = self.propagate(&mut turbo_sim, 256).is_ok();

        ref_ok && turbo_ok && ref_sim.nodes.states == turbo_sim.nodes.states
    }

    /// Evaluates until steady state (or oscillation error) using zero-queue peripheral updates
    /// and a fused native settle loop in Cranelift JIT.
    pub fn propagate(&self, sim: &mut Simulator, max_passes: usize) -> Result<usize, String> {
        if self.status.active_mode == ExecutionMode::Standard
            || sim.nodes.states.len() != self.num_states
        {
            return sim.propagate_events(max_passes.saturating_mul(1000).max(10_000));
        }

        Self::wake_all_domains(sim);
        if sim.has_pending_events() {
            for q in &mut sim.event_queue {
                q.clear();
            }
            sim.nodes.in_queue.clear();
        }

        let max_p = max_passes.max(1);
        let mut total_changes = 0usize;
        for _round in 0..max_p {
            let settled_changes = self.run_settle_loop(&mut sim.nodes.states, max_p)?;
            total_changes += settled_changes;

            if self.has_peripherals {
                let mut any_p_changed = false;
                let p_count = sim.peripherals.len();
                for p_idx in 0..p_count {
                    if sim.evaluate_peripheral_turbo(p_idx) {
                        any_p_changed = true;
                    }
                }
                if any_p_changed {
                    continue;
                }
            }

            return Ok(total_changes);
        }

        Err(format!(
            "Turbo oscillation detected: did not settle within {max_passes} passes"
        ))
    }

    #[inline]
    fn run_settle_loop(&self, states: &mut [u8], max_passes: usize) -> Result<usize, String> {
        #[cfg(all(
            feature = "jit",
            any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                target_arch = "riscv64",
                target_arch = "s390x"
            )
        ))]
        if self.status.active_mode == ExecutionMode::TurboJit
            && let Some(ref jit) = self.jit
        {
            let res = (jit.func)(
                states.as_mut_ptr(),
                max_passes.min(u32::MAX as usize) as u32,
            );
            return if res < 0 {
                Err(format!(
                    "Turbo oscillation detected: did not settle within {max_passes} passes"
                ))
            } else {
                Ok(res as usize)
            };
        }

        let len = states.len();
        let mut total = 0usize;
        for scc in &self.sccs {
            if !scc.is_cyclic {
                for op in &scc.ops {
                    let new_state = self.eval_op_interpreter(op, states, len);
                    states[op.dst as usize] = new_state;
                }
            } else {
                let mut settled = false;
                for _ in 0..max_passes {
                    let mut changed = 0u32;
                    for op in &scc.ops {
                        let dst = op.dst as usize;
                        let curr = states[dst];
                        let new_state = self.eval_op_interpreter(op, states, len);
                        if new_state != curr {
                            states[dst] = new_state;
                            changed += 1;
                        }
                    }
                    total += changed as usize;
                    if changed == 0 {
                        settled = true;
                        break;
                    }
                }
                if !settled {
                    return Err(format!(
                        "Turbo oscillation detected: did not settle within {max_passes} passes"
                    ));
                }
            }
        }
        Ok(total)
    }

    #[inline(always)]
    fn eval_op_interpreter(&self, op: &TurboOp, states: &[u8], len: usize) -> u8 {
        let val_a = if op.src_a != NO_SOURCE && (op.src_a as usize) < len {
            states[op.src_a as usize]
        } else {
            0b00
        };
        match op.kind {
            TurboOpKind::Output => val_a,
            TurboOpKind::Nand => {
                let val_b = if op.src_b != NO_SOURCE && (op.src_b as usize) < len {
                    states[op.src_b as usize]
                } else {
                    0b00
                };
                let shift = (((val_a & 0b11) as u32) << 3) | (((val_b & 0b11) as u32) << 1);
                ((0xFADAAAAA_u32 >> shift) & 0b11) as u8
            }
            TurboOpKind::TriStateBuffer => {
                let val_b = if op.src_b != NO_SOURCE && (op.src_b as usize) < len {
                    states[op.src_b as usize]
                } else {
                    0b00
                };
                if val_b == 0b11 {
                    0b11
                } else if val_b == 0b10 {
                    if val_a == 0b11 {
                        0b11
                    } else if (val_a & 0b10) != 0 {
                        0b10
                    } else {
                        0b01
                    }
                } else {
                    0b00
                }
            }
            TurboOpKind::BusResolver => {
                let val_b = if op.src_b != NO_SOURCE && (op.src_b as usize) < len {
                    states[op.src_b as usize]
                } else {
                    0b00
                };
                val_a | val_b
            }
            TurboOpKind::Lut {
                num_inputs,
                inputs,
                table_idx,
            } => {
                let mut key = 0usize;
                for &src in &inputs[..num_inputs as usize] {
                    let v = if src != NO_SOURCE && (src as usize) < len {
                        states[src as usize]
                    } else {
                        0b00
                    };
                    key = (key << 2) | ((v & 0b11) as usize);
                }
                self.lut_tables[table_idx as usize]
                    .get(key)
                    .copied()
                    .unwrap_or(0b00)
            }
        }
    }

    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    fn compile_cranelift_kernel(
        sccs: &[TurboScc],
        lut_tables: &[Arc<Vec<u8>>],
        num_states: usize,
    ) -> Result<JitKernel, String> {
        use cranelift_codegen::ir::condcodes::IntCC;
        use cranelift_codegen::ir::{AbiParam, InstBuilder, MemFlags, types};
        use cranelift_codegen::settings::{self, Configurable};
        use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
        use cranelift_jit::{JITBuilder, JITModule};
        use cranelift_module::{Linkage, Module};

        let mut flag_builder = settings::builder();
        flag_builder
            .set("opt_level", "speed")
            .map_err(|e| format!("Cranelift opt_level error: {e}"))?;
        let isa_builder =
            cranelift_native::builder().map_err(|e| format!("Host ISA unsupported: {e}"))?;
        let isa = isa_builder
            .finish(settings::Flags::new(flag_builder))
            .map_err(|e| format!("Cranelift ISA build error: {e}"))?;

        let jit_builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        let mut module = JITModule::new(jit_builder);
        let ptr_type = module.target_config().pointer_type();

        let mut ctx = module.make_context();
        ctx.func.signature.params.push(AbiParam::new(ptr_type));
        ctx.func.signature.params.push(AbiParam::new(types::I32));
        ctx.func.signature.returns.push(AbiParam::new(types::I32));

        let func_id = module
            .declare_function("turbo_settle", Linkage::Export, &ctx.func.signature)
            .map_err(|e| format!("Cranelift declare error: {e}"))?;

        let mut fb_ctx = FunctionBuilderContext::new();
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let entry = builder.create_block();
            let fail_block = builder.create_block();

            builder.append_block_params_for_function_params(entry);
            builder.switch_to_block(entry);
            builder.seal_block(entry);

            let base_ptr = builder.block_params(entry)[0];
            let max_passes = builder.block_params(entry)[1];
            let mem = MemFlags::trusted();
            let c0 = builder.ins().iconst(types::I8, 0b00);
            let c1 = builder.ins().iconst(types::I8, 0b01);
            let c2 = builder.ins().iconst(types::I8, 0b10);
            let c3 = builder.ins().iconst(types::I8, 0b11);
            let zero32 = builder.ins().iconst(types::I32, 0);
            let one32 = builder.ins().iconst(types::I32, 1);
            let three32 = builder.ins().iconst(types::I32, 3);
            // Packed 16x2-bit 4-state NAND truth table: idx = (a << 2) | b, shift = idx * 2
            let nand_lut32 = builder.ins().iconst(types::I32, 0xFADAAAAA_u32 as i64);

            let emit_op = |builder: &mut FunctionBuilder, op: &TurboOp| {
                let load_src = |b: &mut FunctionBuilder, src: u32| {
                    if src != NO_SOURCE && (src as usize) < num_states {
                        b.ins().load(types::I8, mem, base_ptr, src as i32)
                    } else {
                        c0
                    }
                };
                let val_a = load_src(builder, op.src_a);
                match op.kind {
                    TurboOpKind::Output => val_a,
                    TurboOpKind::Nand => {
                        let val_b = load_src(builder, op.src_b);
                        let a32 = builder.ins().uextend(types::I32, val_a);
                        let b32 = builder.ins().uextend(types::I32, val_b);
                        let a_sh = builder.ins().ishl_imm(a32, 3);
                        let b_sh = builder.ins().ishl_imm(b32, 1);
                        let shift = builder.ins().bor(a_sh, b_sh);
                        let shifted = builder.ins().ushr(nand_lut32, shift);
                        let masked = builder.ins().band(shifted, three32);
                        builder.ins().ireduce(types::I8, masked)
                    }
                    TurboOpKind::TriStateBuffer => {
                        let val_b = load_src(builder, op.src_b);
                        let en_err = builder.ins().icmp(IntCC::Equal, val_b, c3);
                        let en_hi = builder.ins().icmp(IntCC::Equal, val_b, c2);

                        let a_err = builder.ins().icmp(IntCC::Equal, val_a, c3);
                        let a_bit1 = builder.ins().band(val_a, c2);
                        let a_hi = builder.ins().icmp(IntCC::NotEqual, a_bit1, c0);
                        let driven_clean = builder.ins().select(a_hi, c2, c1);
                        let driven = builder.ins().select(a_err, c3, driven_clean);

                        let active = builder.ins().select(en_hi, driven, c0);
                        builder.ins().select(en_err, c3, active)
                    }
                    TurboOpKind::BusResolver => {
                        let val_b = load_src(builder, op.src_b);
                        builder.ins().bor(val_a, val_b)
                    }
                    TurboOpKind::Lut {
                        num_inputs,
                        inputs,
                        table_idx,
                    } => {
                        let table = &lut_tables[table_idx as usize];
                        let needed_len = 1usize << ((num_inputs as usize) * 2);
                        if table.len() < needed_len {
                            c0
                        } else {
                            let mut key = builder.ins().iconst(ptr_type, 0);
                            for &src in &inputs[..num_inputs as usize] {
                                let v = load_src(builder, src);
                                let masked = builder.ins().band(v, c3);
                                let ext = builder.ins().uextend(ptr_type, masked);
                                let shifted = builder.ins().ishl_imm(key, 2);
                                key = builder.ins().bor(shifted, ext);
                            }
                            // SAFETY: `lut_tables` owns `Arc<Vec<u8>>` for the full lifetime of `TurboEngine`.
                            let tbl_ptr = builder.ins().iconst(ptr_type, table.as_ptr() as i64);
                            let addr = builder.ins().iadd(tbl_ptr, key);
                            builder.ins().load(types::I8, mem, addr, 0)
                        }
                    }
                }
            };

            let mut any_cyclic = false;
            for scc in sccs {
                if !scc.is_cyclic {
                    // Acyclic SCC in condensation DAG: evaluate ONCE with zero loop/diff overhead!
                    for op in &scc.ops {
                        let new_state = emit_op(&mut builder, op);
                        builder.ins().store(mem, new_state, base_ptr, op.dst as i32);
                    }
                } else {
                    any_cyclic = true;
                    // Cyclic SCC (e.g. a single flip-flop latch): tight local settle micro-loop.
                    let scc_header = builder.create_block();
                    let scc_body = builder.create_block();
                    let scc_done = builder.create_block();
                    builder.append_block_param(scc_header, types::I32); // pass_idx

                    builder.ins().jump(scc_header, &[zero32]);

                    builder.switch_to_block(scc_header);
                    let pass_idx = builder.block_params(scc_header)[0];
                    let exceeded =
                        builder
                            .ins()
                            .icmp(IntCC::UnsignedGreaterThanOrEqual, pass_idx, max_passes);
                    builder.ins().brif(exceeded, fail_block, &[], scc_body, &[]);

                    builder.switch_to_block(scc_body);
                    builder.seal_block(scc_body);

                    let mut changed_any = builder.ins().iconst(types::I8, 0);
                    for op in &scc.ops {
                        let dst_off = op.dst as i32;
                        let curr = builder.ins().load(types::I8, mem, base_ptr, dst_off);
                        let new_state = emit_op(&mut builder, op);
                        let diff = builder.ins().bxor(new_state, curr);
                        builder.ins().store(mem, new_state, base_ptr, dst_off);
                        changed_any = builder.ins().bor(changed_any, diff);
                    }

                    let settled = builder.ins().icmp(IntCC::Equal, changed_any, c0);
                    let next_pass = builder.ins().iadd(pass_idx, one32);
                    builder
                        .ins()
                        .brif(settled, scc_done, &[], scc_header, &[next_pass]);
                    builder.seal_block(scc_header);

                    builder.switch_to_block(scc_done);
                    builder.seal_block(scc_done);
                }
            }

            builder.ins().return_(&[zero32]);

            builder.switch_to_block(fail_block);
            builder.seal_block(fail_block);
            if any_cyclic {
                let neg_one = builder.ins().iconst(types::I32, -1);
                builder.ins().return_(&[neg_one]);
            } else {
                builder.ins().return_(&[zero32]);
            }

            builder.finalize();
        }

        module
            .define_function(func_id, &mut ctx)
            .map_err(|e| format!("Cranelift define error: {e}"))?;
        module.clear_context(&mut ctx);
        module
            .finalize_definitions()
            .map_err(|e| format!("Cranelift finalize error: {e}"))?;

        let code_ptr = module.get_finalized_function(func_id);
        // SAFETY: Signature matches `extern "C" fn(*mut u8, u32) -> i32`.
        let func: extern "C" fn(*mut u8, u32) -> i32 = unsafe { std::mem::transmute(code_ptr) };

        Ok(JitKernel {
            _module: module,
            func,
        })
    }
}
