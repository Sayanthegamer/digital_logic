# Design Philosophy

The primary objective of the Digital Logic Simulator is to exceed the performance of traditional, object-oriented simulators by orders of magnitude—allowing real-time simulation of deeply nested computer architectures (such as 8/16/32-bit CPUs, memory-mapped displays, and multi-million-gate Pure-NAND designs) at 60+ FPS on desktop and mobile devices without sacrificing interactive circuit editing or signal inspection.

## The Problem with OOP in Logic Simulators
Many logic simulators use an Object-Oriented approach where every gate and wire is an instance of a class:
- State passes between objects via virtual method calls or interface implementations (e.g., `gate.Update(signal)`).
- When chips are packaged as "Sub-Chips" and nested (e.g., an Adder inside an ALU inside a CPU), the simulator traverses a tree of objects at runtime, mapping inputs and outputs dynamically.
- Coupling simulation stepping directly to the UI render thread stalls frame pacing whenever a single tick exceeds the 16 ms frame budget.

## Our Solution: Data-Oriented Design & Tiered Execution

### 1. The NAND Core & Dominant-Low 4-State Logic
At the mathematical base of the simulator, combinational logic resolves down to the NAND gate. `Input` and `Output` act as injection and observation points (`Clock` compiles to an `Input` toggled by the scheduler), `TriStateBuffer` and `BusResolver` model shared buses, and `GateType::Lut` accelerates verified closed combinational subchips:
- **IEEE-Style 4-State Logic**: Signal values use 2-bit encodings: `0b00` Floating, `0b01` Low, `0b10` High, and `0b11` Contention.
- **Dominant-Low NAND Semantics**: Any `0b01` Low input forces a NAND gate's output to `0b10` High, even if the other input carries `0b11` Contention. Pairing `0b11` Contention with `0b10` High propagates `0b11` Contention; unconnected inputs (`0b00`) yield to active signals.
- **Synthesized Bus Resolvers**: Multi-driver nets automatically synthesize balanced `BusResolver` trees merging signals via bitwise OR (`val_a | val_b`), so Floating yields transparently while simultaneous High (`0b10`) and Low (`0b01`) drivers produce Contention (`0b11`).
- **Zero-Allocation Hot Loops**: `Simulator::propagate_events()` swaps persistent scratch buffers (`scratch_queue`, `scratch_updates`, `scratch_next_enqueues`, `scratch_par_updates`) rather than allocating per depth layer.

### 2. Compact SoA Storage, CSR Compaction & Sparse LUT Bindings (`src/engine/storage.rs`)
Rather than heap-allocated gate objects or per-gate `Vec<Vec<u32>>` pointer chasing, `SoAGateStorage` stores gates in contiguous Struct-of-Arrays vectors:
- **Hot & Cold Separation**: `states: Vec<u8>`, `in_queue: FixedBitSet`, and `depths: Vec<u32>` sit in dense arrays separate from `gate_types: Vec<GateType>` and `sources: Vec<[u32; 2]>` (`NO_SOURCE = u32::MAX`).
- **CSR Adjacency Compaction (`freeze_csr`)**: Once compiled (`>= 1,024` gates) or depth-defragmented, dynamic `dependents: Vec<Vec<u32>>` lists are packed into flat Compressed Sparse Row buffers (`csr_offsets`, `csr_targets`), dropping per-gate `Vec` heap overhead. Subsequent incremental canvas edits after freezing append to a small `extra_dependents` overflow map and tombstone disconnected CSR slots with `NO_SOURCE` without invalidating the packed array.
- **Sparse `LutBinding` Table**: Only `GateType::Lut` gates allocate an entry in `lut_bindings` (mapping up to 6 `inputs: [u32; 6]` into a shared `Arc<Vec<u8>>` 4-state truth table), keeping non-LUT gates free of extra memory cost.

### 3. Hybrid LUT-6 Supergate Collapsing & Arithmetic Subchip Offsets (`src/engine/compiler.rs`, `src/engine/turbo.rs`)
Per [ADR-0003](.agents/decisions/ADR-0003-hybrid-lut6-supergate-and-csr-soa-compaction.md), abstraction boundaries have **zero runtime cost**—and closed combinational subchips collapse even further:
- **Flattening & Template Caching**: `SubchipTemplate` pre-compiles reusable subchip topologies with relative gate indices and contiguous `base_gate` offsets (`InstanceTree`), avoiding per-gate `HashMap` tree bloat on large circuits.
- **4-State LUT-6 Supergates**: Closed, cycle-free combinational blueprints (`1..=6` inputs, no peripherals or sleep domains) are exhaustively evaluated across all $4^n$ 4-state input combinations and collapsed into one `GateType::Lut` node per output. This collapses multi-level NAND cascades into single table lookups while preserving 100% 4-state (`0b00`/`0b01`/`0b10`/`0b11`) equivalence.
- **On-Demand Raw Expansion**: Opening a `SubChip` in "Look Inside" (`enter_inspection_for`) lazily compiles its uncollapsed raw-NAND topology from `raw_template_cache`, guaranteeing cycle-accurate gate-level probing inside any IC without slowing down closed execution.
- **$O(\Delta)$ Incremental Delta-Compilation**: Interactive edits run `compile_incremental()`, preserving surviving `SubChip` gate slices, internal latch memory, and compatible `PeripheralDevice` state (`preserve_runtime_state_from`) via `disconnect_input()` and `update_depths_incremental()`.

### 4. Tiered Execution: Standard, Turbo Fast-Path & Cranelift JIT (`src/engine/turbo.rs`)
To scale beyond event-queue overhead while keeping Pure-NAND as the source of truth:
- **Tarjan SCC Condensation Ordering**: `TurboEngine` sorts all active non-`Input` gates into a topological condensation DAG of strongly connected components. Acyclic gates run once per settle pass with zero diff checks; cyclic latches run tight BFS-ordered local settle loops.
- **Cranelift Native Codegen with Automatic Parity Guard**: `ExecutionMode::TurboJit` emits native `turbo_settle` machine code via Cranelift (on supported 64-bit targets with the `jit` feature) and falls back cleanly to `ExecutionMode::TurboFastPath` on unsupported targets (e.g., 32-bit Android `armv7`) or `--no-default-features` builds. Every compiled kernel runs an automatic parity self-test (`verify_parity_against`) against a cloned Pure-NAND `Simulator`, reverting to `ExecutionMode::Standard` if states ever diverge.
- **Activity-Gated Subchip Hibernation (`src/engine/sleep.rs`)**: In `Standard` mode, topologically detected Chip-Select / Write-Enable lines (`find_gating_input_with_polarity`) hibernate dormant memory banks into bit-packed `dormant_bits: FixedBitSet` slices and skip inactive events in $O(1)$ via `sleep_control_gates`.

### 5. Asynchronous Simulation Worker & Double-Buffered Snapshots (`src/engine/worker.rs`)
Per [ADR-0002](.agents/decisions/ADR-0002-dedicated-simulation-worker-and-snapshot-bridge.md), simulation ticks never block the UI render loop:
- **Decoupled Threading**: `SimulationWorker` owns the live `Simulator`, `TurboEngine`, `DebuggerState`, and `CompiledClock` array, receiving `SimCommand` messages and publishing immutable `Arc<SimSnapshot>` frames at ~60 Hz (16 ms) or on breakpoints/edits.
- **Edge-Skipping & Deterministic Test Path**: When idle between clock edges without tick breakpoints, the worker skips directly to the next clock transition. Headless unit and integration tests bypass the thread and invoke `Simulator` synchronously for deterministic assertions.

### 6. Native Translucent EDA Chrome & Topology-Cached Rendering (`src/editor/`)
Per [ADR-0004](.agents/decisions/ADR-0004-custom-translucent-eda-workspace-chrome.md), the editor uses zero-dependency custom `egui` workspace chrome paired with high-throughput vector rendering:
- **Render Cache Separation (`topology_epoch`)**: `CachedRenderGeometry` caches `SpatialHashGrid` viewport queries, sorted visible wires, crossing intersections, and text galleys keyed by `topology_epoch`. Simulation ticks never mutate `topology_epoch`, eliminating spatial re-queries and intersection searches during playback.
- **Crisp Visual & Vector Parity**: Batched `egui::Shape::line` polylines, monotonic bus ribbon routing, 5-segment obstacle detours, zoom LOD (`zoom < 0.38` or `> 2,500` wires), header-band IC packaging (`SUBCHIP_HEADER_H = 24.0`, `SUBCHIP_PIN_LEAD = 7.0`), dynamic I/O capsules, and bundled `Inter` + `Hack` fonts unify live canvas rendering with `.svg` export (`svg_exporter.rs`).
- **Command-Based Undo/Redo & Tab Isolation**: Granular `UndoCommand` deltas avoid full-canvas clones on routine edits, while document tabs isolate main-workspace and blueprint-editing undo stacks and dirty-revision tracking.

### 7. Integrated Hardware Peripherals, Multi-ISA Assembler & Debugger
- **Peripherals (`src/engine/peripherals.rs`)**: `Rom`, `Ram`, `Display` (`Mono1Bit`/`Rgb332`/`Rgb565`), `Keyboard` (16-bit mask), and `UartTx` (8,192-byte ring) bridge raw NAND/LUT logic to real-time software demos—such as the Pure-NAND 64×64 and 128×128 Bad Apple ROM showcases—without building giant discrete gate arrays for megabit storage.
- **Built-In Software Tooling (`src/engine/assembler.rs`, `src/engine/debugger.rs`)**: Two-pass assembly (`Simple8`, `MiniRisc16`, or custom JSON ISAs), one-click ROM/RAM flashing, live PC disassembly mapping, watchpoints, and peripheral/bus/tick breakpoints turn the simulator into a closed-loop hardware/software workbench.

### 8. Error-Resilient Compilation Boundaries
While inner evaluation loops rely on direct indexing for raw throughput, compilation and deserialization boundaries remain strictly defensive:
- **Static $O(V + E)$ Blueprint Validation**: `Simulator::validate_library()` catches blueprint cycles via 3-color DFS and checks pin bounds before allocating gates.
- **Bounded Oscillation Recovery**: Both `Simulator::propagate_events()` and `TurboEngine::run_settle_loop()` enforce finite iteration limits and cleanly flush state or report diagnostic `Err(String)` messages without panicking.
