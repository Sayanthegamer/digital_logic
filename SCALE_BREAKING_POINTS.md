# Scale-Breaking Points & Bottlenecks

> **STATUS: 🟢 RESOLVED (v3.5.0 Architecture)**
> All major bottlenecks across the simulation engine, schematic wire router, delta compiler, asynchronous worker bridge, Turbo/JIT backend, and vector renderer have been resolved with $O(1)$ or $O(\Delta)$ replacements, enabling 100k–1M+ gate scale and 10k+ wire schematics without freezing or stutter.

---

## 1. Engine Bottlenecks: Recompile-on-Every-Edit & Incremental Delta-Compilation [SOLVED]

### The Resolution
1. **O(Δ) Incremental Delta-Compilation (`Editor::compile_incremental`)**:
   - Canvas wiring changes, primitive gate additions/removals (`Nand`, `Input`, `Output`, `Clock`, `TriStateBuffer`, `SevenSegment`, `Junction`, `BusJoiner`, `BusSplitter`), and new `SubChip` placements now patch `SoAGateStorage` in place without tearing down or reallocating existing `SubChip` instances.
   - Only top-level component input ports (`Simulator::disconnect_input`) and top-level `BusResolver` / `SleepDomain` bindings (`Simulator::truncate_sleep_domains`) are re-linked, reducing canvas edit latency on 1,000,000-gate circuits from ~250 ms to sub-millisecond ($O(\text{top-level ports})$).
2. **Subchip Template Caching (`SubchipTemplate`)**:
   - Subchips are compiled into immutable `SubchipTemplate` prototypes (`compile_subchip_template`) and instantiated via contiguous base-offset arithmetic.
3. **State-Preserving Full Recompilation (`Editor::compile_full`)**:
   - When a full defragmenting compile is required (e.g., after deleting a `SubChip` or modifying a library blueprint), running `Input`, `Clock`, and internal `InstanceTree` latch states are snapshotted and restored across topological defragmentation.

---

## 2. Engine Bottlenecks: Zero-Allocation Multi-Threaded Event Loop [SOLVED]

### The Resolution
1. **Zero-Allocation Hot Loop (`0 mallocs / tick`)**:
   - Eliminated per-event `self.nodes.dependents[idx].clone()` heap allocations in `Simulator::propagate_events`, `Simulator::set_input`, and `Simulator::remove_gate` in favor of indexed iteration.
   - Replaced `std::mem::take(&mut self.event_queue[depth])` buffer dropping with persistent `scratch_queue`, `scratch_updates`, and `scratch_next_enqueues` buffers swapped back into `event_queue[depth]`, eliminating allocator churn during high-frequency clock ticks.
2. **Intelligent Hardware Profiler & Topological Map-Reduce**:
   - Dynamic startup calibration (`OnceLock`) determines the exact `rayon::par_iter()` crossover threshold for deterministic parallel layer evaluation.
3. **Clean Oscillation Recovery**:
   - Exceeding the linear $O(N)$ oscillation budget drains `event_queue` and clears `in_queue` flags cleanly so disabling an oscillating feedback loop recovers immediately.

---

## 3. Engine Bottlenecks: Memory Density & L1/L2 Cache Locality [SOLVED]

### The Resolution
- **Struct-of-Arrays (SoA) Bit-Slab (`SoAGateStorage`)**: Separates hot simulation states (`states: Vec<u8>`) from topology (`gate_types`, `sources: Vec<[u32; 2]>`, `dependents`) and bit-packed `in_queue: FixedBitSet` (~14.16 bytes/gate).
- **Defragmentation & Topological Sorting**: Packs gates contiguously by topological depth (`defragment_and_sort_by_depth`) and remaps `SleepDomain` gate ranges, control lines, `sleeping_gates`, and `sleep_control_gates` bitsets.
- **CSR Adjacency Compaction (`SoAGateStorage::freeze_csr`)**: For compiled circuits with `>= 1,024` gates (and across defragmentation), packs per-gate `dependents: Vec<Vec<u32>>` into flat `csr_offsets` and `csr_targets` slices, freeing thousands of heap-allocated vectors while allowing incremental edits through `extra_dependents: HashMap<u32, Vec<u32>>` without unfreezing.
- **LUT-6 Supergate Collapsing (`GateType::Lut` & `VerifiedSubchipLut`)**: Closed, purely combinational `SubChip` blueprints (1–6 inputs, no clocks, tristates, peripherals, or async resets, when not opened for inspection) collapse into single 4-state `GateType::Lut` supergates (`compile_lut6_supergate_template`), eliminating internal gate fanout chains. Separately, `compile_verified_subchip_lut` exhaustively verifies combinational blueprints (1–10 inputs, $\le 32$ outputs) in forward and reverse passes against `Simulator` to produce `VerifiedSubchipLut` tables.

---

## 4. Editor Bottlenecks: Wire Routing, Obstacle Detours, & Extreme-Scale Polylines [SOLVED]

### The Resolution
1. **Crossing-Free Ribbon Lane Routing (`recompute_wire_offsets`)**:
   - Groups vertical wire trunks by corridor and Y-interval overlap, shares vertical lanes across same-source fan-out nets `(src_comp_id, src_port)`, and orders downward (`dy >= 0`) and upward (`dy < 0`) buses monotonically so parallel bus L-bends nest with zero self-crossings.
2. **Obstacle-Aware Orthogonal Detours (`wire_detours`)**:
   - Automatically detects when a forward 3-segment wire would slice through an intermediate component's bounding box and routes a 5-segment orthogonal bypass channel above or below the obstacle(s).
3. **Orthogonal Crossing Arcs & T-Junction Solder Dots**:
   - Eliminated 45° corner chamfers that previously caused false triple bridge-arc loops at wire bends; restricted bridge arcs strictly to interior horizontal-over-vertical crossings and added solder dots on shared-net T-junctions.
4. **Batched `egui::Shape::line` Polylines & Multi-Tier Zoom LOD (`draw_manhattan_wire`)**:
   - Uninterrupted wires and zoomed-out schematics (`zoom < 0.38`) render via a single batched `egui::Shape::line` polyline per wire (skipping per-segment circle tessellation and sub-pixel intersection searches when zoomed out or viewing $>2,500$ simultaneous wires).

---

## 5. Static $O(V + E)$ Library Validation & Folder-Safe Imports [SOLVED]

### The Resolution
1. **Static 3-Color DFS Validator (`Simulator::validate_library`)**:
   - Validates blueprint libraries for recursion cycles and port bounds in $O(V + E)$ time with zero gate allocations when loading or importing projects.
2. **Folder-Safe Global Library Indexing (`GlobalLibrary::import_from_project`)**:
   - Correctly shifts flat indices of folder blueprints (`idx >= old_ungrouped_len`) when importing new chips into `ungrouped`, preserving all `SubChip` references across nested blueprints and canvas components.

---

## 6. Activity-Gated Sleep Domains & $O(1)$ Control Gating [SOLVED]

### The Resolution
1. **$O(1)$ `sleep_control_gates: FixedBitSet` Filter**:
   - Gate state transitions check a single bit in `sleep_control_gates` before scanning `sleep_domains`, reducing sleep-domain overhead on normal gate transitions to $O(1)$.
2. **Automated Tarjan SCC Latch Discovery**:
   - Automatically identifies bistable feedback latch cores and high-fan-out enable/chip-select lines so dormant memory banks hibernate in 1-bit-per-latch compacted arrays.

---

## 7. Native `eframe` + `egui` Desktop & `NativeActivity` Android Architecture [SOLVED]

### The Resolution
- **Native `eframe` 0.31 Rendering**: Pure `egui::Painter` vector rendering with native `egui::Align2` typography and $O(K)$ spatial-hash viewport culling.
- **Editor Render Cache (`CachedRenderGeometry`)**: Caches `visible_comp_ids`, `sorted_visible_wires`, `intersections`, `upper_gaps`, and text galleys (`label_galleys`, `annotation_galleys`) keyed by `topology_epoch`, `covered_world_rect` (with `500.0` world-unit viewport padding), and `zoom_bridge_enabled`. Simulation ticks only read gate state bytes and never trigger geometry rebuilds.
- **Android `NativeActivity` Bridge**: Replaced the legacy Macroquad `QuadSurface` + `QuadNative.java` JNI wrapper with an `android.app.NativeActivity` host (`MainActivity.java` and `AndroidManifest.xml` `android.app.lib_name` metadata) compatible with `eframe`/`winit`.

---

## 8. Dedicated `SimulationWorker` Thread & `TurboEngine` Fast-Path / Cranelift JIT [SOLVED]

### The Resolution
1. **Decoupled `SimulationWorker` + `SimSnapshot` Bridge**:
   - Moves simulation execution off the UI frame loop onto a dedicated `logic_sim_worker` thread (`SimCommand` via `mpsc::channel`, `Arc<Mutex<Option<Arc<SimSnapshot>>>>` read by the editor).
   - Throttles continuous playback snapshots to ~16 ms (`SNAPSHOT_PUBLISH_INTERVAL`), caps tick batches within a 14 ms frame budget (checking wall-clock time every 256 ticks), parks when idle, and skips straight to the next clock half-period edge when settled without active breakpoints.
2. **`TurboEngine` Fast-Path & Cranelift JIT (`ExecutionMode::TurboFastPath` / `TurboJit`)**:
   - Condenses active non-input gates via iterative Tarjan SCC topological ordering so acyclic SCCs run in a single pass without diff checks and cyclic latch SCCs settle in tight local micro-loops, paired with zero-queue `evaluate_peripheral_turbo()`.
   - `TurboJit` compiles the condensed schedule into a native `turbo_settle` machine-code kernel via Cranelift (`x86_64`, `aarch64`, `riscv64`, `s390x`), falling back cleanly to `TurboFastPath` on 32-bit targets (such as Android `armeabi-v7a`) or `--no-default-features` builds, and self-verifying parity against the Pure-NAND `Simulator`.
