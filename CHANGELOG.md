# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.5.0] - 2026-12-15

### Added
- **Cranelift Turbo JIT & Fast-Path Engine (`src/engine/turbo.rs`)**:
  - Added `TurboEngine` supporting `ExecutionMode::Standard`, `ExecutionMode::TurboFastPath`, and `ExecutionMode::TurboJit` (native machine code via Cranelift with automatic Pure-NAND parity self-verification and safe fallback).
  - Added `compile_verified_subchip_lut` for exhaustive 6-input LUT supergate collapsing (`VerifiedSubchipLut`) and CSR SoA compaction.
- **Memory & I/O Peripherals (`src/engine/peripherals.rs`)**:
  - Added hardware peripherals (`PeripheralKind`: ROM, RAM, 2D Pixel Display, UART terminal, and Keyboard) with `.bin`/`.hex` image loading (`parse_memory_file`), memory window inspection, and arc-backed state preservation across incremental edits.
- **Built-in Assembler & Debugger (`src/engine/assembler.rs`, `src/engine/debugger.rs`, `src/editor/ui_assembler.rs`, `src/editor/ui_debugger.rs`)**:
  - Added multi-ISA assembler (`Simple-8`, `MiniRISC-16`, and custom JSON ISA definitions) with labels, `.org`, disassembly, and one-click ROM flashing.
  - Added interactive debugger with breakpoints, watchpoints (remapped cleanly across recompiles), and worker single-stepping.
- **Dedicated Simulation Worker & Snapshot Bridge (`src/engine/worker.rs`)**:
  - Moved simulation ticks onto a background `SimulationWorker` thread communicating via `SimCommand` / `SimSnapshot` with edge-skipping and live clock/probe capture.
- **Pure-NAND Bad Apple 64x64 & 128x128 Showcase & Tooling**:
  - Added `examples/bad_apple_pure_nand.json`, `examples/bad_apple_128x128_pure_nand.json`, demo/full `.bin` ROM images (`bad_apple_demo.bin`, `bad_apple_demo_128x128.bin`, `bad_apple_full.bin`, `bad_apple_128x128.bin`), and `tools/video_to_rom.py`.
- **Editor UI, Layout & Workflow Overhaul**:
  - Added translucent EDA workspace chrome, `Inter` + `Hack` bundled fonts, command palette with fuzzy matching, logic analyzer probe capture, spring camera, blueprint document tabs with isolated undo/redo stacks, command-based undo/redo, shift-bundle wiring (up to 64-bit buses), header-band IC layout, corridor wire routing, dynamic I/O capsules, vector SVG parity, Global Chip Vault & Main Menu navigation, unsaved-work guards, and expanded Settings.

### Fixed
- **Android `armeabi-v7a` Cross-Compilation (`Cargo.toml`, `src/engine/turbo.rs`)**:
  - Gated optional `cranelift-*` dependencies and `TurboJit` compilation to Cranelift-supported 64-bit architectures (`x86_64`, `aarch64`, `riscv64`, `s390x`) so `armv7-linux-androideabi` builds cleanly with default features and falls back to `TurboFastPath`.
  - Updated `android/app/build.gradle` to `versionCode 12` and `versionName "3.5.0"`.
- **UI & Engine Stability Fixes**:
  - Fixed Global Chip Vault rendering above canvas background, active-low sleep-domain polarity, incremental depth updates above 8,192 gates, and inspection camera centering.

## [3.4.0] - 2026-10-28

### Added
- **Native `eframe` + `egui` (0.31) Architecture**:
  - Migrated the entire desktop and mobile frontend off `macroquad`, `egui-macroquad`, and `miniquad` onto native `eframe` and `egui 0.31`.
  - Unified 2D schematic canvas rendering directly onto `egui::Painter` with sub-pixel vector accuracy, antialiasing, and native typography.
  - Native windowing, clipboard, and DPI scaling backed by `winit` on Windows, Linux, and macOS.
  - Android host migrated to `android.app.NativeActivity` (`MainActivity.java` with immersive fullscreen insets) and `android-activity`.
- **$O(\Delta)$ Incremental Delta-Compilation (`Editor::compile_incremental`)**:
  - Implemented surgical in-place delta compilation for interactive canvas edits: adding/deleting wires, placing/removing primitive gates, or instantiating new `SubChip` instances.
  - Preserves existing `SubChip` allocations, internal gate indices, and memory latch states in `SoAGateStorage` across edits, reducing recompile latency on 1,000,000+ gate circuits to under 1 millisecond.
  - Added `SoAGateStorage::disconnect_input()` for in-place pin unwiring and dependent list pruning without graph reconstruction.
- **Zero-Allocation Simulation Hot Loop (`0 mallocs / tick`)**:
  - Removed all per-event `.clone()` heap allocations in `Simulator::propagate_events`, `Simulator::set_input`, and `Simulator::remove_gate`, replacing them with zero-allocation indexed iteration.
  - Replaced `std::mem::take` buffer churn with persistent, reusable scratch buffers (`scratch_queue`, `scratch_updates`, `scratch_next_enqueues`).
- **$O(1)$ Sleep-Domain Control Bitset**:
  - Introduced `sleep_control_gates: FixedBitSet` in `Simulator`, maintained across `register_sleep_domain` and `defragment_and_sort_by_depth`.
  - Non-control gate transitions skip scanning `sleep_domains` via a single $O(1)$ bit test, eliminating sleep-domain overhead during normal simulation.
- **Obstacle-Aware Orthogonal Wire Detours**:
  - Added automatic 5-segment Manhattan detour routing in `recompute_wire_offsets`: when a forward wire would slice through an intermediate component's bounding box, the router automatically calculates a clear horizontal bypass channel above or below the obstacle.
- **Monotonic Ribbon Routing & Clean Crossing Arcs**:
  - Corridor-based routing groups vertical wire trunks by net origin and Y-overlap, ordering upward and downward branches monotonically to eliminate crossover braids on multi-bit buses.
  - Eliminated 45-degree chamfers in favor of crisp orthogonal Manhattan crossings, restricting bridge arcs strictly to interior horizontal-over-vertical intersections and drawing solder dots at T-junctions.
- **Batched `egui::Shape::line` Polylines & Multi-Tier Zoom LOD**:
  - Uninterrupted Manhattan wire paths are drawn via contiguous `egui::Shape::line` polylines, eliminating 16-triangle circle fan tessellations at corners.
  - Introduced zoom-out Level-of-Detail: when zoomed out (`zoom < 0.38`) or viewing dense schematics (>2,500 visible wires), expensive crossing-arc intersection checks are bypassed.
- **Static $O(V + E)$ Blueprint Validation**:
  - Added `Simulator::validate_library()` using a 3-color DFS cycle detector and static port/component bounds verification on project load without allocating throwaway gates.
- **Integration Test Expansion**:
  - Expanded test coverage to 51 unit tests and 7 integration test suites (67 total tests running in <0.5s), including new tests for incremental delta-compilation, SoA storage disconnects, obstacle detour routing, and folder-safe library imports.

### Fixed
- **Folder-Safe Global Library Imports**:
  - Fixed an index-shift bug in `GlobalLibrary::import_from_project` where importing new chips into ungrouped while folders existed shifted flat indices without updating internal `SubChip` references.
- **Deduplicated Undo History**:
  - Updated `Editor::push_history_snapshot()` to deduplicate consecutive identical circuit states, preventing no-op clicks from filling the undo stack.
- **Oscillation Queue Drainage**:
  - When the linear oscillation step budget is exceeded, pending queues and `in_queue` bitsets are cleanly drained so subsequent user interactions recover immediately.
- **Wire Click & Context Menu Hit-Testing**:
  - Hit-testing now accounts for obstacle detours and uses `get_connection_ports()`, ensuring wires attached to `Junction` nodes select reliably.
- **Android Compilation & NativeActivity Features**:
  - Configured `android-activity` with `native-activity` feature and `eframe` with `android-native-activity` for Android targets, and updated `build.rs` to gate Windows resource compilation on `CARGO_CFG_TARGET_OS`.

## [3.3.1] - 2026-10-09

### Added
- **Interactive Pure-NAND 4-Bit RAM & ALU Demo (`pure_nand_4bit_ram.logic` / `.json`)**:
  - Implemented an end-to-end 7-tier computer architecture constructed purely from ground-up primitive NAND gates:
    - *Level 1: Basic Logic* — NOT, AND, OR, NOR, XOR, XNOR.
    - *Level 2: Arithmetic Adders* — Half Adder, Full Adder, 4-Bit Ripple Carry Adder.
    - *Level 3: Multiplexers & Decoders* — 2:1 MUX, 4:1 MUX, 4-Bit Bus MUX, 2-to-4 Address Decoder.
    - *Level 4: Sequential Latches* — 4-NAND Gated D-Latch, Gated BitCell with Write Enable.
    - *Level 5: Word Registers* — 4-Bit Word Register ($4 \times$ BitCell).
    - *Level 6: Addressable RAM* — 4-Word $\times$ 4-Bit (16-bit) RAM with Chip-Select, Write-Enable, and non-destructive 4-way multiplexed read.
    - *Level 7: Integrated System* — 4-Bit RAM + ALU Accumulator Unit executing simultaneous read, write, and real-time operand addition.
  - Shipped with interactive canvas switches, output LEDs, and comprehensive documentation annotations.
  - Fully supports recursive "Look Inside" inspection down all 7 abstraction levels to raw NAND gates.
  - Added full test suite `tests/test_pure_nand_4bit_ram_project.rs` verifying 100% truth tables, memory retention across all addresses, ALU operations, and project serialization/deserialization.

### Fixed
- **Sleep Domain Downstream Latch Notification (`src/engine/sleep.rs`)**:
  - Enqueued external dependents of latches during `SleepDomain::hibernate` and `SleepDomain::wake`, ensuring downstream combinational logic (such as multiplexers reading from latches) immediately re-evaluates upon latch state restoration.
- **Headless & Integration Test Font Loading Crash (`src/editor/mod.rs`)**:
  - Wrapped font loading in `std::panic::catch_unwind`, preventing Macroquad `THREAD_ID.is_some()` panics when instantiating `Editor` in windowless test harnesses or CLI tools.
- **Project Persistence API Visibility (`src/editor/persistence.rs`)**:
  - Promoted `Editor::save_to_path` and `Editor::load_from_path` to `pub`, allowing external integration tests and automation tools to load and save `.logic` projects programmatically.

## [3.3.0] - 2026-10-09

### Added
- **Compact Struct-of-Arrays (SoA) Storage Engine**: Replaced pointer-heavy `Slab<GateNode>` allocations with cache-aligned, contiguous SoA vectors (`states: Vec<u8>`, `gate_types: Vec<GateType>`, `sources: Vec<[u32; 2]>`, `dependents: Vec<Vec<u32>>`, and bit-packed `in_queue: FixedBitSet`). Reduces gate memory footprint from ~150 bytes down to 14.16 bytes per gate, fitting 100,000 gates in 1.38 MB.
- **Automatic Topological Sleep-Gating Detection (Lazy-Mode Gating)**: Implemented graph analysis to automatically identify Chip-Select and Write-Enable control lines without requiring manual pin naming (`find_gating_input`). Uses Tarjan's Strongly Connected Components (SCC) to discover bistable feedback latch cores and scores inputs by latch control fan-out asymmetry ($2N$ vs $1$). Guarantees zero false positives on combinational circuits (Adders, Multiplexers, Decoders).
- **Activity-Gated Hibernation (Sleep Domains)**: Dormant subchip banks pack internal latch states into dense bit-arrays and skip gate evaluations during live simulation ticks, eliminating cache pollution on dormant RAM banks.
- **Subchip Template Caching**: Introduced `SubchipTemplate` and `compile_subchip_template` to pre-compile and clone nested chip blueprints, eliminating multi-second freezing during canvas component placement.
- **Depth Defragmentation Mapping**: Upgraded `Simulator::defragment_and_sort_by_depth` to remap dynamic `SleepDomain` gate sets, control lines, and latches across longest-path topological depth reordering.
- **Mega-Scale Pure-NAND Verification Suite**: Added comprehensive integration test suites verifying 32-bit ripple-carry adders, 32-word pure-NAND register files, multi-bank activity-gated RAM, and automatic topological gating detection on unnamed components.

## [3.2.4] - 2026-10-09

### Documentation
- **Repository Documentation Modernization**: Synchronized `SPEC.md`, `ARCHITECTURE.md`, `SCALE_BREAKING_POINTS.md`, `DESIGN.md`, `SYSTEM.md`, and `README.md` to document the linear oscillation budget ($100 \times N$), upfront compiler connection bounds checking, persistence validation barrier, profiler fallback (`usize::MAX`), and updated test performance metrics (39 tests in <0.3s).

### Fixed
- **Oscillation Budget Scaling**: Changed the oscillation budget to scale linearly with circuit size (100 * N) instead of quadratically, preventing false stalls on extremely large circuits.
- **Parallel Profiler Fallback**: Fixed the `detect_parallel_crossover_threshold` fallback to return `usize::MAX` (disabling parallel) if it never beats sequential execution during testing, rather than a fixed 10000 that would incorrectly force parallel mode.
- **Safe Compilation**: Added upfront index bounds checking to `instantiate_chip_with_mapping` so malformed project file blueprints return an `Err` rather than panicking.
- **Safe Loading**: `load_project()` now validates the parsed project components using a scratch simulator before writing to the global library or overwriting the current state.
- **Documentation Accuracy**: Corrected the architectural description of feedback evaluation depth rewinding to accurately state that events enqueued at an earlier depth are picked up once the loop runs past the last non-empty layer.

## [3.2.3] - 2026-10-09

### Documentation
- **Docs synced with the engine**: `ARCHITECTURE.md`, `DESIGN.md`, `SPEC.md`, `SCALE_BREAKING_POINTS.md` and `README.md` now describe Tarjan SCC depth layering, the `Slab<GateNode>` / `u8` 4-state storage, the five primitive gates (including `TriStateBuffer` and `BusResolver`), clocks compiling to Input gates, the cumulative oscillation budget, and Rayon layer parallelism. Corrected the release binary name to `logic_simulator_bin` in `README.md` and `DEPLOYMENT.md`.

### Fixed
- **Rayon Concurrency Defeat (SCC Topological Depth Layering)**: Replaced sequential iteration over strongly connected components in `calculate_depths()` with true longest-path topological depth layering on the condensation DAG ($\text{depth}(v) = \max_{u \in \text{preds}}(\text{depth}(u) + 1)$). This eliminates serialization and allows parallel gates to evaluate concurrently across all CPU threads with Rayon.
- **Sub-Chip Multi-Driver Bus Resolution**: Fixed bus overwriting when custom chips are instantiated. Rather than overwriting existing connection mappings, the compiler now detects multiple drivers to the same internal port and automatically synthesizes a `BusResolver` tree to resolve high-impedance (`0b00`) and contention (`0b11`) states.
- **Upstream Feedback Loop Settling**: Fixed `propagate_events()` to rewind the depth pointer to the earliest non-empty queue slice whenever feedback loops trigger upstream gates, preventing event stalls and false oscillations.
- **Negative Wire Bounding Box Clipping**: Fixed coordinate normalization in `SpatialHashGrid::get_cells_for_rect` using `min(x, x+w)` and `max(x, x+w)`, preventing wires with negative extents from vanishing during canvas panning and zooming.
- **Undo/Redo & Sub-Chip State Preservation**: Added `wire_nudges` and `wire_offsets` to `CanvasSnapshot`. Undo, Redo, and returning from sub-chip inspection now accurately preserve manual wire routing offsets and nudges without visual resetting.

### Optimized
- **Zero-Allocation Wire Drawing Scratch Buffer**: Added `WireRenderScratch` with `RefCell` to `CanvasState`, eliminating intermediate heap vector allocations in `draw_manhattan_wire` and dropping ~150,000 allocations/second at 60 FPS.
- **Viewport Wire Culling**: Upgraded `draw_wires` to iterate directly over visible wires returned by the spatial hash grid rather than performing an $O(N)$ linear scan over all circuit connections, and scoped temporary state map capacity strictly to the visible set.
- **Incremental Wire Updates on Component Drag**: Tracked `item_cells` inside `SpatialHashGrid` for $O(1)$ removal and updated `update_wires_for_components` to selectively re-index only connections attached to moved components instead of rebuilding the entire project's wire grid on every mouse frame.
- **Zero-Copy Cache Defragmentation**: Replaced full vector cloning in `defragment_and_sort_by_depth` with zero-allocation `std::mem::take` and early exit if nodes are already topologically sorted.

### Changed
- **Static Analysis & Formatting**: Resolved all Clippy warnings across the codebase and formatted code with `cargo fmt`.
- **Pre-Commit Verification Hook**: Installed a robust pre-commit hook enforcing code formatting, zero Clippy warnings, and clean test execution before commits.

## [3.2.2] - 2026-07-21

### Changed
- **Asset Directory Centralization**: Re-organized embedded font assets into `assets/`. Moved `Inter-Regular.ttf` and `MaterialIcons-Regular.ttf` to `assets/` and updated `include_bytes!` relative compilation paths in `src/editor/mod.rs` and `gui.rs`.
- **Canvas Tool State Machine**: Added `CanvasToolMode` enum and state abstraction methods (`tool_mode()`, `clear_interaction_modes()`) to `CanvasState` in `state.rs`, providing clean modal state management for input handlers.

### Removed
- **Repository Hygiene Cleanup**: Removed leftover `scratch.rs` scratch file from the workspace root.

## [3.2.1] - 2026-07-20

### Fixed
- **Android Storage Crash**: Fixed a fatal runtime crash on Android when importing or saving projects. The crash was caused by accessing the uninitialized global `ndk-context` handle which returned null pointers. We refactored `persistence.rs` and `svg_exporter.rs` to safely retrieve the JNI environment and `jobject` context directly from Miniquad's public `attach_jni_env()` and `ACTIVITY` statics, ensuring robust storage operations.
- **Android File Browser**: Replaced direct, silent file actions on Android with an interactive, in-app `egui::Window` file dialog. This window scans the Android app documents directory, lists existing `.logic` and `.json` projects, accepts custom user filenames, and displays instant status updates (like "Saved as <name>" or "Loaded <name>"), transforming the static background buttons into a functional file management system.

## [3.2.0] - 2026-07-20

### Fixed
- **Oscillation-Budget Evaluation Scope**: Fixed the oscillation-budget check in `propagate_events` to reset `depth_steps` per topological depth layer rather than accumulating it across the entire event loop call. This prevents false positive "Oscillation detected" errors when simulating wide independent parallel structures (like clock lines triggering multiple registers simultaneously).
- **Dynamic Stress Test Scaling**: Replaced the hardcoded `16k` label on the generated stress test sub-chip with a dynamic label (e.g. `Massive 262.1k Gate Chip`) matching the actual target depth and gate counts.
- **SR Latch Test Initialization**: Updated `test_sr_latch` in `tests.rs` to start with a complementary Set pulse (S_bar = false, R_bar = true) instead of setting both inputs to High simultaneously on uninitialized logic, ensuring clean latching in parallel/lockstep event propagation.
- **egui Deprecation Fix**: Replaced the deprecated `egui::DragValue::clamp_range` with `range` to clean up compile warnings.
- **Stress Test Range Limits**: Clamped the recursion depth slider in `gui.rs` to a maximum of `8` (262,144 gates) and changed the default starting depth to `6` in `state.rs`. This prevents the editor from freezing/hanging due to exponential allocations when trying to recursively instantiate over 4 million gates in unoptimized debug mode.

### Optimized
- **Hardware Calibration Caching**: Cached the parallel crossover threshold using `std::sync::OnceLock` in `profiler.rs`. Previously, the simulator calibration benchmark was re-executed on every `compile()` call (whenever a component was added, wired, or moved). Caching this value guarantees a one-time startup benchmark cost, eliminating repeated micro-benchmarking overhead during edits.

## [3.2.0-alpha.4] - 2026-07-15 (Pre-release)

### Fixed
- **Gate Unresponsiveness (in_queue invariant broken)**: Fixed a fatal issue where adding, removing, or wiring components would permanently freeze gates (like NANDs). The simulator was improperly clearing the event queue without resetting the `in_queue` flags, trapping pending gates in a permanently "queued" but un-evaluable state.
- **Rayon Execution Determinism**: Fixed a critical release-build bug where the Rayon `par_iter().filter_map()` pipeline evaluated gates out of order under heavy optimization chunking. Rewrote the parallel reduction to use an `IndexedParallelIterator` (`map().collect().flatten()`) to strictly preserve chronological topological evaluation.
- **Removed Culling Debug Text**: Cleaned up the development culling debug counter that was hardcoded to draw at the top of the canvas during rendering optimizations.

## [3.2.0-alpha.2] - 2026-07-14 (Pre-release)

### Added
- **Intelligent Hardware Profiler**: Introduced a runtime calibration module (`src/engine/profiler.rs`) that micro-benchmarks the host CPU on startup to dynamically determine the exact Rayon parallelization crossover threshold. This completely eliminates magic numbers and adapts scaling to any hardware profile.

### Optimized
- **Multi-Threaded Event Loop**: Upgraded the core simulator loop (`propagate_events`) to utilize a two-pass Map-Reduce pattern with `rayon::par_iter()`. Safe concurrent evaluation is guaranteed by isolating nodes into strict topological depth layers via Tarjan's SCC.
- **L1/L2 Cache Defragmentation**: Implemented a topological sorting pass on the simulation `Slab` immediately after hierarchy flattening (`calculate_depths`). This guarantees that independent gates executing in parallel on the same clock phase are situated contiguously in memory, eliminating cache misses and maximizing hardware pre-fetcher efficiency.
- **Viewport Culling (Spatial Hash)**: Purged the $O(N)$ AABB drawing loop for components and wires. The editor now queries independent `SpatialHashGrid`s for components and wires bounded by the `viewport_rect`, isolating only the visible on-screen elements. This completely drops the rendering workload from $O(V + E)$ down to purely the on-screen element count, restoring blazing fast framerates on massive circuits.

### Fixed
- **Slab ABA Component Poisoning**: Fixed a critical memory safety/logic flaw where deleting a gate mid-tick and immediately placing a new component could cause the fresh component to inherit stale simulation events. The event queue is now safely purged on all topological circuit modifications.

## [3.1.0-alpha.4] - 2026-07-14 (Pre-release)

### Fixed
- **Wire Crossing Visual Artifacts**: Eliminated massive visual artifacts at wire crossings caused by the previous alpha blending technique. Replaced overlapping `draw_circle` segments with continuous parametric lines (`draw_line`) in bridge arcs to eliminate fuzzy dotted overdraw.
- **Dynamic Arc Radii**: Updated `gap_radius` calculations to dynamically match the thickness of the lowest wire it is crossing, eliminating the issue of active "glow" blooming through the gaps in the upper wire.
- **Diagonal Crossing Alignment**: Fixed floating arc issues where 45-degree chamfer crossings resulted in misaligned bridge arcs. Arcs are now drawn parametrically along the true vector direction (`dir`) of the wire and bulged exactly perpendicular to the local segment rather than strictly up/down/left/right.
- **Wire "Clipping" and Clutter**: Added 1D interval hole merging (`O(K log K)`) so that multiple adjacent gaps from tightly packed vertical wire bundles smoothly merge into a single extended gap. Replaced rigid multi-bump rendering with a single unified dynamic bridge arc across the entire bundle, removing ugly overlapping wavy artifacts.
- **Zero-Allocation Rendering**: Resolved rendering stutter ("not performative") from `Vec::new()` calls inside the massive inner wire loop. Pre-hoisted and `clear()`ed Vectors significantly drops dynamic allocations per frame to zero.

## [3.1.0-alpha.1] - 2026-07-13 (Pre-release)

### Fixed
- **History Snapshot Regression**: Restored undo snapshot creation on component drag starts, fixing a critical regression where component movements could not be undone.
- **Documentation Accuracy**: Updated `SCALE_BREAKING_POINTS.md` to accurately reflect that wire routing and crossing detection have been mitigated (with hard limits) rather than fully achieving O(1)/resolved status.

### Optimized (Phase 8: Performance & Scaling Overhaul)
- **Topological Simulation (S-01, S-02)**: Completely rebuilt the simulator's depth calculator using Tarjan's Strongly Connected Components (SCC) algorithm. This replaces Kahn's algorithm, natively isolating concurrent independent feedback loops into their own deterministic depth layers. This eliminates non-deterministic data races, false-positive oscillations on SR latches, and the O(N³) Bellman-Ford bottleneck.
- **O(N) Spatial Hashing for Rendering (S-04)**: Wire intersection/crossing deduplication was completely rewritten using a 2D spatial hash grid for the *primary intersection search*, dropping the $O(N^2)$ sweep-and-prune worst-case entirely.
- **O(N) Spatial Hash Lane Allocation (S-05)**: Modified `recompute_wire_offsets` to replace $O(N^2)$ interval coloring with an $O(N)$ Spatial Hash algorithm. This eliminated the 5,000 connection hard-limit, and correctly checks dynamically dragged wires against static wire bounds to prevent visual collisions.
- **Linear Scan Removal (SC-01)**: Fully replaced all `self.components.iter().find()` usage with O(1) component HashMaps across all files in `src/editor/` and `src/engine/`.
- **Compiler Optimizations (SC-03, SC-05, SC-06)**: Eliminated heavy $O(E)$ nested linear scans in `instantiate_chip_with_mapping` with pre-built Maps, reused allocation buffers, and transitioned component hierarchy paths to `u64` hashes.
- **History Memory Limits (S-06)**: Capped the undo/redo stack to 30 elements and restricted deep cloning to action-release points rather than every drag frame to prevent RAM leaking.

## [3.0.0-alpha.1] - 2026-07-10

### Added
- **Auto Arrange:** Added an automatic layout engine based on the Sugiyama framework. This feature automatically sorts components left-to-right, reserves routing space (dummy nodes) for long wires, minimizes crossings via multi-sweep barycenter heuristics, aligns components on the Y-axis to straighten wires, and snaps everything to the grid. Available via the new "Auto Arrange" button in the toolbar.
- **Smart Perpendicular Junction Tap Routing**: Wires now dynamically attach/tap perpendicularly along the nearest point of a stretched Junction component body relative to the target/source coordinates. This completely eliminates wire-endpoint clutter and overlaps around stretched Junction blocks.
- **Connection Deduplication**: Added connection filtering to prevent identical wire connection duplicates from stacking on top of each other.

### Optimized
- **Global Channel-Based Wire Routing**: Replaced the local, quadratic $O(n \cdot m)$ dynamic routing offset solver with a global lane allocation pass. Using greedy interval coloring and spatial sorting, the editor resolves and caches non-overlapping alternating offsets (0, +12, -12, +24, -24, ...) on compile and layout changes, reducing the per-frame lookup to a clean $O(1)$ HashMap fetch.
- **Decomposed Input Management**: Decomposed the massive, monolithic `input.rs` and `input_interactions.rs` files into 10 highly cohesive submodules (navigation, keyboard, hover, interactions, press, down, release, delete, context_menu, and simulation) to improve maintainability and decouple state orchestration.

## [2.3.0-alpha.1] - 2026-07-09

### Added
- **Manual Wire Nudging:** You can now manually click and drag any wire to adjust its routing offset, allowing precise control to detour around large components. Custom routing offsets are seamlessly integrated with the global lane solver and are saved within your `.logic` project file.

### Fixed
- **Jump Arc Consistency:** Fixed a bug where intersecting wire jump arcs would draw horizontally or vertically depending on arbitrary processing order, often using the wrong color. Arcs are now strictly bound to the horizontal wire.
- **Backward Routing Overlap:** Fixed an issue where multiple wires routing backwards (right-to-left) into the same component would draw overlapping vertical segments that caused visual tearing and color swapping. Backward routes now intelligently stagger like bus splitters to guarantee they never overlap.
- **Zoom Clamping Limits:** Drastically lowered the minimum zoom clamp down to `0.01` to allow smooth recentering and viewing of massive circuits without artificial cutoffs.
- **Recenter Annotations:** The Recenter button now includes floating text annotations when framing the circuit bounding box, mirroring the SVG export logic.

## [2.2.0-alpha.5] - 2026-07-09
### Fixed
- **DPI-Aware Camera Centering:** Fixed `apply_camera_bounds` to use the cached canvas viewport area in physical pixels (`self.ui.canvas_viewport`) instead of the raw window boundaries. This ensures that camera recentering and fit-to-screen functions calculate zoom and pan accurately on high DPI screens and respect egui side panels without clipping/hiding components.

## [2.2.0-alpha.4] - 2026-07-09

### Added
- **SVG Vector Picture Export:** Added a toolbar option to export a high-fidelity vector diagram of the entire circuit bounds to `.svg` format. Wires, component labels, body shapes, accent colors, ports, custom sub-chip port names, and annotations are fully structured, translated, styled, and rendered.
- **SVG Export Test Coverage:** Added unit test `test_svg_export` to verify generated SVG file integrity.

## [2.2.0-alpha.3] - 2026-07-09

### Added
- **High DPI Resolution Support:** Configured Macroquad `Conf` with `high_dpi: true` to enable sharp, high-resolution rendering on modern Retina and high-DPI displays, resolving blurry/pixelated viewport issues.
- **Multisample Anti-Aliasing (MSAA):** Added `sample_count: 4` to window configuration to smoothly render diagonal wire lines, circles, and borders.
- **Dynamic Text Decluttering on Zoom Out:** Automatically hide component labels and sub-chip port names when zooming out below 35% (`zoom < 0.35`) to avoid illegible microscopic text and screen pixelation.

## [2.2.0-alpha.2] - 2026-07-08

### Added
- **Scale-Breaking Points Documentation:** Added `SCALE_BREAKING_POINTS.md` documenting known performance bottlenecks, quadratic complexities ($O(n^2)$ routing offset and junction detection), and port count metadata mismatches.

### Fixed
- **Seven-Segment Display Port Allocation:** Fixed top-level `SevenSegment` component allocation to correctly allocate all 8 input gates (A-G and minus segment), correcting an off-by-one error where the 8th port (minus segment) silently dropped its connection.

## [2.2.0-alpha.1] - 2026-07-07

### Added
- **True Multi-Bit Buses:** Implemented high-level Bus routing capabilities using Joiner and Splitter components.
- **Bus Joiner & Splitter Components:** Added dynamic Joiner and Splitter parts under the "Bus & Routing" catalog to group/split 2-16 single-bit signals.
- **Thick Bus Line Rendering:** Bus connections are drawn at 2.2x thickness with glowing bloom overlays for distinct visual representation on the canvas.
- **Sorted Fan-Out Routing:** Overhauled Manhattan connection routing to dynamically sort and lane fan-out lines, entirely avoiding overlapping overlaps on shared source/target nodes.
- **Continuous Wire Crossing Arcs:** Improved bridge arc visual quality by showing the underlying continuous wire passing through crossings.
- **Dynamic Port Scaling:** Visual port pins, selection boxes, and click hit-testing now automatically resize and align in real-time as bus widths change.

## [2.1.0-alpha.2] - 2026-07-02

### Added
- **Coordinate Transformation Tests:** Added new unit tests verifying the correctness of screen-to-world and world-to-screen coordinate mapping.
- **Port Count Estimation Tests:** Implemented unit tests checking input/output port counts for standard components and custom subchips.
- **Compilation Error Handling Tests:** Added testing for invalid nested Input/Output components during blueprint compilation.
- **Project Persistence Tests:** Added integration tests verifying standard save and load flows via a temporary file path.
- **Blueprint Recursion Cycle Test:** Added a test verifying cycle detection during custom chip compilation.

### Fixed
- **Insecure storage on Android:** Replaced fixed project save location with standard internal sandbox folder query via JNI `getFilesDir`.
- **Malicious File Size cap:** Introduced a 50MB maximum load cap to protect memory exhaustion.
- **Blueprint Instantiation Cycles:** Implemented a compiler stack-based cycle detector to prevent stack overflow crashes on cyclic subchips.
- **Bounds-Safe Library Lookups:** Avoided index out-of-bounds panics by using `.get()` / `.get_mut()` instead of direct index operators on the blueprint library.
- **Junction Stretch Coordinate Overflow:** Clamped stretchable Junction sizes to `2000.0` pixels to avoid coordinates overflowing to infinity.
- **UI Scale Sanitization:** Added range clamping (`0.5..=3.0`) for target interface scaling settings to prevent divide-by-zero crashes.

### Optimized
- **TraceNode & CanvasNode Allocations:** Avoided redundant allocations by deriving `Copy` on these data nodes and removing `.clone()` calls.
- **HashMap Entry Collision Allocation:** Prevented key clones inside mapping resolution by using `get_mut` checks.
- **Monolithic UI and Input controller:** Extracted drawing layouts and update handling routines into distinct sub-helpers.

## [2.1.0-alpha.1] - 2026-07-01

### Added
- **Look Inside Camera Preservation:** Implemented a new camera stack system. When zooming into nested sub-chips via "Look Inside", your previous pan and zoom states are saved. Exiting the inspection view now perfectly restores your original view.
- **Dynamic Text Fitting:** Chip bodies now calculate their minimum width dynamically based on their pin names and titles, entirely eliminating text overlap and collision bugs for custom chips.
- **Undo/Redo Camera Snapshots:** The `CanvasSnapshot` system now saves and restores the camera's pan and zoom offsets, ensuring `Ctrl+Z` undoes camera framing as well.

## [2.0.0-alpha.1] - 2026-07-01

### Added
- **Main Menu UI Overhaul:** Introduced a structured AppMode routing system, converting the simulator from a single-screen canvas to a full application.
- **Application Modes:** Added dedicated screens for New Project, Open Project, Settings, Credits, and Manage Chips.
- **Library Management:** Users can now safely delete saved sub-chips from the "Manage Chips" menu, which properly clears corresponding placed components on the canvas.
- **Settings Overlay:** Modified the graphics settings panel to be accessible directly from the Main Menu.

## [1.2.0-alpha.1] - 2026-07-01

### Added
- **UI Component Catalog Search:** Added a search bar to dynamically filter components in the catalog.
- **Stretchable Bus Junction:** Bus Junction components can now be stretched horizontally or vertically.

### Fixed
- **Canvas & Viewport:** Centering logic refactored to use measured canvas viewport rectangle.
- **Undo/Redo & Snapping:** Integrated stretchable junctions properly with grid snapping and history tracking.
- **Compilation & Build:** Resolved a double mutable borrow (E0499) in input handling and fixed binary/library output filename collisions in Cargo.toml.

## [0.2.0-alpha.4] - 2026-06-30

### Added
- **Text Annotation Editing & Deletion:**
  - Added double-click/double-tap detection on text annotations to automatically focus and edit text.
  - Added keyboard shortcut deletion support (via `Delete` or `Backspace` keys) for selected annotations.
  - Added a "Delete Selected" button to the properties panel when an annotation is selected.

## [0.2.0-alpha.3] - 2026-06-30

### Fixed
- **Android Gradle Build Pipelines:**
  - Removed deprecated package attribute in `AndroidManifest.xml` in favor of configuration in `build.gradle`.
  - Added native NDK stripping suppression to silence redundant `.so` warnings.
  - Added `@SuppressWarnings("deprecation")` to deprecated UI APIs in `MainActivity.java` that are necessary for back-compatibility with older Android versions.

## [0.2.0-alpha.2] - 2026-06-30

### Added
- **UI Menu Scrolling & Navigation:**
  - Added flanking scroll buttons (◀ and ▶) to the top Controls panel and the bottom Parts Catalog.
  - Implemented vertical mouse wheel redirection to horizontal scrolling for improved menu navigation on desktop.

### Changed
- **Editor Architecture:**
  - Decomposed massive monolithic files (`gui.rs`, `drawing.rs`, `inspection.rs`) into smaller, modular, maintainable, and highly cohesive domain-specific files (`drawing_shapes.rs`, `ui_properties.rs`, `inspection_logic.rs`, etc.).

## [0.2.0-alpha.1] - 2026-06-30
### Changed
- **Android Build Pipeline:**
  - Transitioned from `cargo-quad-apk` to native Gradle-based build system using `cargo-ndk`.
  - Upgraded project target SDK, build tools, and Android support structures.
  - Manually injected JNI `quad_main` entry point to prevent runtime loading issues.
- **Rust Toolchain:**
  - Upgraded codebase to Rust 2024 Edition.
  - Re-enabled modern features (e.g. `let_chains`) across the project.

## [0.1.0-alpha.1] - Initial Baseline

### Added
- **Core Engine:**
  - Event-driven propagation simulator (`Simulator`).
  - Primitives: Nand, Input, Output, and Clock.
  - Multi-domain clock tick resolution.
  - Oscillation detection mechanism to prevent infinite loops.
  - Flat array compiler for turning deeply nested `ComponentType::SubChip` graphs into contiguous primitive arrays.

- **Editor UI:**
  - Macroquad integration for high-performance 2D logic canvas rendering.
  - Egui integration for inspection panels, toolbars, and library menus.
  - Pan/Zoom controls and grid snapping.
  - Wire routing and connection mechanics.
  - Persistence layer allowing saving and loading of `.logic` project files using `serde`.

- **Android Support:**
  - Configured `cargo-apk` integration for compiling to native Android APKs.
  - Implemented target-gated platform features (e.g., file dialogs are target-gated on desktop, falling back to a fixed directory on Android).
  - Created automated build and code-signing pipelines in GitHub Actions.

- **CI/CD & Release Automation:**
  - Integrated automated GitHub Release creation and asset deployment triggered by version tags (`v*`).
  - Added cryptographic build attestation (provenance verification) for both Windows and Android builds.
  - Integrated automated VirusTotal scanning for release binaries.


- **Documentation:**
  - Added ARCHITECTURE.md, DESIGN.md, SPEC.md, SYSTEM.md, DEPLOYMENT.md, and README.md detailing the core philosophy.


