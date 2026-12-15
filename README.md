# ⚡ Digital Logic Simulator

[![Publish Release](https://github.com/Sayanthegamer/digital_logic/actions/workflows/release.yml/badge.svg)](https://github.com/Sayanthegamer/digital_logic/actions/workflows/release.yml)
[![VirusTotal Scan](https://img.shields.io/badge/VirusTotal-Scanned-brightgreen?logo=virustotal)](https://www.virustotal.com/)
[![Rust](https://img.shields.io/badge/rust-edition%202024-blue.svg)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-lightgrey.svg)]()
[![Frontend](https://img.shields.io/badge/UI-native%20eframe%20%2F%20egui%200.31-blue.svg)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/license-see%20repo-lightgrey.svg)]()

> **Build a computer. From NAND gates. In real time. On a laptop.**

A high-performance, Rust-powered digital logic sandbox where you wire up NAND gates, snap them together into reusable chips, and stack those chips into bigger chips — all the way up to a working CPU, if you're stubborn enough.

<p align="center">
  <img src="docs/media/hero.png" alt="Digital Logic Simulator — main editor view" width="850">
</p>

---

## Table of Contents

- [What is this?](#-what-is-this)
- [Why it exists](#-why-it-exists)
- [Interactive Demo: Pure NAND 4-Bit RAM & ALU](#-interactive-demo-pure-nand-4-bit-ram--alu)
- [Showcase: Pure-NAND Bad Apple (64×64 & 128×128)](#-showcase-pure-nand-bad-apple-64x64--128x128)
- [Feature Tour](#-feature-tour)
- [Architecture, Visually](#-architecture-visually)
- [How the Simulation Actually Works](#-how-the-simulation-actually-works)
- [Quick Start](#-quick-start)
  - [Option A — Just Run the Binary](#option-a--just-run-the-binary-fastest)
  - [Option B — Build From Source](#option-b--build-from-source)
- [Controls Cheat Sheet](#-controls-cheat-sheet)
- [Project Layout](#-project-layout)
- [Platform Support](#-platform-support)
- [Screenshots & Proof of Work](#-screenshots--proof-of-work)
- [Roadmap & Known Limitations](#-roadmap--known-limitations)
- [Documentation Index](#-documentation-index)
- [Contributing](#-contributing)

---

## 🧠 What is this?

The Digital Logic Simulator is a **visual, node-based circuit editor and real-time simulator**. You place primitive components — Inputs, NAND gates, Outputs, Clocks — on an infinite canvas, wire them together, and watch the logic states propagate live as glowing pulses along the wires.

The twist: any circuit you build can be **packaged into a reusable custom chip**. That chip then behaves exactly like a primitive component — you can drop it onto a new canvas, wire it up, and combine it with other chips. Nest chips inside chips inside chips. An `AND` gate becomes part of a `Full Adder`, which becomes part of an `ALU`, which becomes part of a `CPU`. The editor lets you "Look Inside" any chip at any depth to watch the live signal states of the primitives buried deep within it.

It's the same idea popularized by Sebastian Lague's *Digital Logic Sim* and games like *Turing Complete* / *NandGame* — but built from scratch in Rust with a hard focus on **raw simulation throughput**, because nothing kills the fun of building a CPU faster than a simulator chugging at 4 FPS once you cross a few hundred gates.

## 🎯 Why it exists

Most visual logic simulators hit a wall once circuits get big. The usual culprits:

- **Object-Oriented gate graphs** — every gate is a heap-allocated object, every "tick" walks a scattered graph of pointers, and nested sub-chips mean recursive tree-walks or virtual dispatch at runtime.
- **Naive tick-based evaluation** — re-evaluating *every single gate*, *every single frame*, whether or not anything about it changed.
- **Nesting overhead that compounds** — a chip inside a chip inside a chip pays a traversal cost at *every level*, every tick.

This project takes the opposite bet: **Data-Oriented Design**. Struct-of-arrays memory layout, an event-driven propagation queue (gates only evaluate when an input actually changes), and — most importantly — a **compiler pass that flattens the entire nested-chip hierarchy down to raw NAND gates** before simulation ever begins. By the time the simulator runs, it has no concept of "sub-chips" at all — just one big contiguous array of primitives. Nesting depth costs **zero** at runtime.

The goal, stated plainly: **run a real 8-bit (eventually 16-bit) CPU, built entirely out of user-placed NAND gates, in real time, on modest consumer hardware** — no server, no cloud compute, just a laptop CPU core doing what it does best.

## 🎛️ Interactive Demo: Pure NAND 4-Bit RAM & ALU

A complete, live interactive showcase is shipped directly with the codebase: [`pure_nand_4bit_ram.logic`](pure_nand_4bit_ram.logic) (also available in JSON as [`pure_nand_4bit_ram.json`](pure_nand_4bit_ram.json)).

It demonstrates the full power of the simulator by constructing a complete 4-word $\times$ 4-bit RAM and ALU accumulator strictly from the ground up across **7 distinct abstraction levels**, starting with single NAND gates:

```mermaid
flowchart TD
    NAND["Level 0: Raw NAND Gate Primitives"]
    L1["Level 1: Basic Logic (NOT, AND, OR, NOR, XOR, XNOR)"]
    L2["Level 2: Arithmetic Adders (Half Adder, Full Adder, 4-Bit Adder)"]
    L3["Level 3: Routing & Selection (2:1 MUX, 4:1 MUX, 4-Bit Bus MUX, 2-to-4 Address Decoder)"]
    L4["Level 4: Sequential Latches (4-NAND Gated D-Latch, Gated BitCell with WE)"]
    L5["Level 5: Word Registers (4-Bit Word Register = 4x BitCell)"]
    L6["Level 6: Addressable RAM (4 Words x 4-Bit = 16-Bit RAM with CS & WE)"]
    L7["Level 7: Integrated System (4-Bit RAM + ALU Accumulator Unit)"]

    NAND --> L1
    L1 --> L2
    L1 --> L3
    NAND --> L4
    L4 --> L5
    L3 --> L6
    L5 --> L6
    L6 --> L7
    L2 --> L7
```

### Quick Run:
1. Launch the simulator: `cargo run --release`
2. Open the project: Click **File → Open...** (`Ctrl+O`) and choose `pure_nand_4bit_ram.logic`.
3. Interact with the 3 pre-wired canvas modules:
   - **Module 1: 4-Word $\times$ 4-Bit Addressable RAM** — Choose an address (`Addr0`, `Addr1`), turn `CS` ON, set data on `D0..D3`, and pulse `WE` ON then OFF to store words. Read back any address live onto `Q0..Q3`.
   - **Module 2: 4-Bit Ripple Carry Adder** — Live pure-NAND arithmetic computing $[A] + [B] + Cin = [Cout, Sum]$.
   - **Module 3: Integrated RAM + ALU Accumulator** — CPU data-path that reads the addressed RAM word and adds it to an incoming operand in real time.
   - **Recursive Inspection:** Right-click any chip (`RAM_4x4Bit`, `Adder4Bit`, `Register4Bit`, etc.) and click **"Look Inside"** to drill down layer by layer all the way to raw NAND gates!

## 🍎 Showcase: Pure-NAND Bad Apple (64×64 & 128×128)

The [`examples/`](examples/) directory ships two complete **Pure-NAND Bad Apple video player** circuits that decode packed 1-bit monochrome frames from ROM onto a hardware **2D Pixel Display** using pure-NAND counters, timing, and shift logic:

- **64×64 Player (`16-bit` ROM)** — [`examples/bad_apple_pure_nand.json`](examples/bad_apple_pure_nand.json) paired with [`examples/bad_apple_demo.bin`](examples/bad_apple_demo.bin) (32-frame animated demo) or [`examples/bad_apple_full.bin`](examples/bad_apple_full.bin).
- **128×128 Player (`32-bit` ROM)** — [`examples/bad_apple_128x128_pure_nand.json`](examples/bad_apple_128x128_pure_nand.json) paired with [`examples/bad_apple_demo_128x128.bin`](examples/bad_apple_demo_128x128.bin) or [`examples/bad_apple_128x128.bin`](examples/bad_apple_128x128.bin).

To play any `.bin` ROM, open one of the circuits, select the ROM component, and click **Load .bin / .hex** (or generate your own ROM from any `.mp4`, `.mkv`, `.webm`, or `.gif` using [`tools/video_to_rom.py`](tools/video_to_rom.py)):

```bash
# Convert a video with ffmpeg (64x64 @ 16-bit ROM, or --preset 128x128 @ 32-bit ROM)
python tools/video_to_rom.py bad_apple.mp4 -o bad_apple.bin --fps 15
python tools/video_to_rom.py bad_apple.mp4 --preset 128x128 -o bad_apple_128x128.bin --fps 9

# Or generate a standalone 32-frame demo ROM without ffmpeg
python tools/video_to_rom.py --demo --preset 128x128 -o examples/bad_apple_demo_128x128.bin
```

## ✨ Feature Tour

| | |
|---|---|
| 🚀 **Massive Scale Engine** | Uses a compact Struct-of-Arrays (SoA) Bit-Slab with CSR adjacency compaction (`freeze_csr`) and Tarjan's Strongly Connected Components (SCC) algorithm for $O(V+E)$ zero-clone depth scheduling. Easily crunches 100,000+ to 1,000,000+ gate circuits in real time. |
| 🔥 **Cranelift Turbo JIT & Fast-Path (`TurboEngine`)** | Switch between `Standard` (reference event-driven Pure-NAND), `TurboFastPath` (topologically scheduled SCC sweep), and `TurboJit` (native machine code via Cranelift on `x86_64`, `aarch64`, `riscv64`, and `s390x`) — complete with automatic Pure-NAND parity self-verification, safe fallback, and verified 6-input LUT supergate collapsing (`VerifiedSubchipLut`). |
| 🧵 **Dedicated `SimulationWorker`** | Runs simulation ticks on a dedicated background worker thread communicating with the UI via `SimCommand` / `SimSnapshot` with edge-skipping and live clock/probe capture, keeping the editor responsive under heavy load. |
| 🖧 **Hardware Peripherals** | Wire real motherboard peripherals directly to your Pure-NAND circuits: **ROM** & **RAM** (`4–20` address bits, `4`/`8`/`16`/`32`-bit data, `.bin`/`.hex` loading & live memory window), **2D Pixel Display** (`16×16` to `320×240`, `Mono1Bit` / `Rgb332` / `Rgb565`), **16-Key Keyboard** matrix, and **UART TX** serial console (`8,192`-byte ring buffer). |
| 🛠️ **Multi-ISA Assembler & Interactive Debugger** | Built-in **Assembler Studio** (`Simple8`, `MiniRISC-16`, and custom JSON ISA definitions with labels, `.org`, disassembly, and one-click ROM/RAM flashing) plus a **Hardware Debugger** with breakpoints (`PeripheralAddress`, `GateBusEquals`, `TickCount`), live watchpoints, and single-tick / clock-edge / run-to-breakpoint stepping. |
| ⚡ **$O(\Delta)$ Incremental Delta-Compilation** | Editing wires or placing primitive components executes an incremental in-place delta compilation pass, leaving existing SubChip instances and their internal gate indices completely untouched in memory (<1 ms canvas edits on million-gate chips). |
| 🔁 **Zero-Allocation Hot Loop** | Evaluation hot loops in `Simulator::propagate_events` operate with zero heap allocations per tick using reusable scratch buffers, eliminating malloc/free churn during rapid clock cycles. |
| 💤 **Activity-Gated Sleep Domains** | Dormant RAM banks and subchips automatically hibernate into dense bit-arrays with $O(1)$ control gate bitset testing (`sleep_control_gates`), skipping gate evaluations on inactive memory banks and eliminating CPU cache thrashing. |
| 🧠 **Topological Auto-Gating** | Discovers Chip-Select and Write-Enable lines topologically via Tarjan SCC feedback analysis and fan-out asymmetry ($2N$ vs $1$), providing automatic sleep-gating even with arbitrary or default pin names. |
| ⚡ **Subchip Template Caching** | Prototypes are pre-compiled and cloned during canvas instantiation, eliminating UI freeze when placing large ALUs or memory blocks. |
| 🔌 **Event-Driven Simulation** | Gates only re-evaluate when their inputs actually change — not every frame. Oscillation detection stops runaway feedback loops (e.g. an inverter wired to itself) and cleanly drains queues on timeout. |
| 🛣️ **Crossing-Free Ribbon Routing** | Corridor-based monotonic wire routing prevents parallel multi-bit buses from braiding across each other, while 5-segment obstacle detours automatically bypass intermediate chips. |
| 🎨 **Batched Polylines & Zoom LOD** | Uninterrupted wires render as single contiguous `egui::Shape::line` polylines, and zoom-out Level-of-Detail gates bypass expensive intersection searches when viewing massive circuits. |
| ⌘ **Command Palette, Logic Analyzer & Document Tabs** | Fuzzy-searchable **Command Palette** (`Ctrl+K`), **Logic Analyzer** bottom drawer (`Waves` waveform capture, `Console` UART terminal, and `Debug` view), **Debug Suite** (`F6`), and **Blueprint Document Tabs** for editing multiple custom chips alongside the Main Canvas with isolated command-based undo/redo stacks. |
| 🎮 **App Mode Routing & Global Vault** | Navigate seamlessly through a dedicated Main Menu, Global Chip Vault, Settings Overlay, and Editor workspace with unsaved-work guards. |
| 🧩 **Custom Chips (Sub-Chips)** | Package any circuit into a named, reusable chip with custom input/output labels. Drop it into future circuits like any primitive, or hold `Alt` for X-Ray Peek inside its silicon cavity. |
| 🔍 **Look-Inside Inspection** | Step *into* any chip — even ones nested many layers deep — and watch the live 4-state (Floating / Low / High / Contention) signal on every internal wire, read-only. |
| ⏱️ **Multi-Domain Clocks** | Every clock component has its own independent period. Run a fast CPU clock alongside a slow peripheral clock, both ticking correctly in the same simulation. |
| 🧵 **4-State Logic** | Wires aren't just true/false — they track Floating, Low, High, and Contention states, so you can actually debug bus conflicts and unconnected pins. |
| 🚌 **True Multi-Bit Buses** | Group 2–64 single-bit signals into thick physical Bus lines using dynamic Bus Joiner and Bus Splitter components to keep your layouts clean and uncluttered. |
| 🪢 **Wire Nudging** | Click and drag any wire segment to manually customize its routing and detour around tight spaces. |
| 🪄 **Auto Arrange** | Click a button to magically untangle your circuit. Uses a Sugiyama-based DAG layout engine with crossing minimization, dummy nodes for wire routing, and smart Y-alignment for beautiful, straight wires. |
| 🔎 **Component Search** | Dynamically filter the parts catalog to find exactly the primitive or custom chip you need without scrolling. |
| ↩️ **Command-Based Undo / Redo** | Isolated per-tab history stack for canvas edits — place, wire, delete, drag — all reversible. |
| 💾 **Save / Load & SVG Export** | Serializes your entire chip library, canvas, wiring, peripherals, and annotations to `.logic` / `.json`, or exports clean vector diagrams to `.svg`. |
| ✍️ **Text Annotations** | Drop sticky notes on the canvas to document what a section of your circuit actually does (you'll thank yourself later). |
| 📱 **Touch & Mobile Ready** | Pinch-to-zoom, two-finger pan, and a dedicated mobile UI layout — this isn't just a desktop demo bolted onto a phone. |
| 🖥️ **Cross-Platform** | Native builds for Windows, Linux, macOS, and Android (`arm64-v8a` & `armeabi-v7a`) — same Rust codebase, no Electron in sight. |

## 🏗 Architecture, Visually

The project is split cleanly into two halves that don't know much about each other: a **Core Engine** that only cares about boolean algebra and memory layout, and an **Editor** that only cares about pixels, mouse clicks, and calling into the engine.

```mermaid
%%{init: {'theme': 'base', 'themeVariables': { 'lineColor': '#c9d1d9', 'textColor': '#e6edf3', 'primaryTextColor': '#e6edf3', 'secondaryTextColor': '#e6edf3', 'tertiaryTextColor': '#e6edf3', 'edgeLabelBackground': '#161b22' }}}%%
flowchart TB
    classDef frontendNode fill:#4a4a4a,stroke:#f9f9f9,stroke-width:1.5px,color:#ffffff;
    classDef backendNode fill:#2a5078,stroke:#eef2f5,stroke-width:1.5px,color:#ffffff;
    classDef coreNode fill:#1a365d,stroke:#d4e1f9,stroke-width:2px,color:#ffffff,font-weight:bold;
    classDef userNode fill:#3a3a3a,stroke:#f9f9f9,stroke-width:1.5px,color:#ffffff;

    subgraph Frontend["🎨 Editor / IDE  (src/editor)"]
        direction TB
        Input["Input Handler<br/><code>input.rs · input_*.rs</code>"]
        Canvas["Visual Canvas & Compile Step<br/><code>canvas.rs</code>"]
        Draw["Rendering Engine<br/><code>drawing.rs · drawing_wires.rs · drawing_shapes.rs</code>"]
        UI["Immediate-Mode UI<br/><code>gui.rs · ui_catalog.rs · ui_properties.rs</code>"]
        ToolsUI["Assembler & Debugger UI<br/><code>ui_assembler.rs · ui_debugger.rs</code>"]
        Inspect["Inspection Logic<br/><code>inspection_ui.rs · inspection_logic.rs</code>"]
        History["Command Undo / Redo<br/><code>history.rs</code>"]
        Persist["Save / Load<br/><code>persistence.rs · svg_exporter.rs</code>"]
    end

    subgraph Backend["⚙️ Core Engine  (src/engine)"]
        direction TB
        Compiler["Flattening Compiler<br/><code>compiler.rs</code>"]
        Simulator["Event-Driven Simulator & Peripherals<br/><code>simulator.rs · storage.rs · peripherals.rs</code>"]
        Turbo["Turbo Fast-Path & Cranelift JIT<br/><code>turbo.rs</code>"]
        Worker["Background Worker & Snapshots<br/><code>worker.rs · debugger.rs</code>"]
        Asm["Multi-ISA Assembler<br/><code>assembler.rs</code>"]
        Types["Blueprints & Data Types<br/><code>types.rs</code>"]
    end

    User((🧑 You)) -->|Mouse / Touch / Keys| Input
    Input -->|Mutates| Canvas
    Input -->|Records command| History
    History -->|Restores state| Canvas
    UI -->|Tool selection & props| Input
    ToolsUI -->|Flash ROM / Step / Breakpoints| Worker
    ToolsUI -->|Assemble ISA| Asm
    Persist -.->|Reads / writes .logic / .json| Types

    Canvas ==>|"Triggers compile"| Compiler
    Types -->|Reads blueprints| Compiler
    Compiler ==>|"Flattens hierarchy → SoA gates & LUTs"| Simulator
    Simulator -->|"SimCommand"| Worker
    Worker -->|"Accelerated settle"| Turbo

    Worker -->|"SimSnapshot (states, frames, probes)"| Draw
    Canvas -->|Viewport / pan / zoom| Draw
    Draw -->|Renders frame| User

    Inspect -.->|Deep trace, read-only| Types
    Inspect -.->|Live probes| Worker
    Inspect -->|Overlay| Draw

    class Input,Canvas,Draw,UI,ToolsUI,Inspect,History,Persist frontendNode;
    class Types,Asm backendNode;
    class Simulator,Compiler,Turbo,Worker coreNode;
    class User userNode;
    style Frontend fill:#161b22,stroke:#8b949e,stroke-width:2px,color:#f0f6fc;
    style Backend fill:#0d1117,stroke:#58a6ff,stroke-width:2px,color:#f0f6fc;
    linkStyle default stroke:#c9d1d9,stroke-width:1.5px;
```

### The flattening compiler, in one picture

This is the part that makes deep nesting free. When a chip contains sub-chips, the compiler doesn't keep that hierarchy around at runtime — it recursively resolves every wire back to its ultimate primitive driver *at compile time*, so the simulator only ever sees flat NAND gates.

```mermaid
%%{init: {'theme': 'base', 'themeVariables': { 'lineColor': '#c9d1d9', 'textColor': '#e6edf3', 'primaryTextColor': '#e6edf3', 'secondaryTextColor': '#e6edf3', 'tertiaryTextColor': '#e6edf3', 'edgeLabelBackground': '#161b22' }}}%%
flowchart LR
    classDef nestedNode fill:#2a5078,stroke:#eef2f5,stroke-width:1.5px,color:#ffffff;
    classDef flatNode fill:#1a365d,stroke:#d4e1f9,stroke-width:1.5px,color:#ffffff;

    subgraph Nested["What you build (nested view)"]
        direction TB
        CPU["CPU"] --> ALU["ALU"]
        ALU --> ADD["Adder"]
        ADD --> XOR1["XOR"]
        XOR1 --> NAND1["NAND"]
    end

    Nested -.->|"Compiler flattens hierarchy"| Flat

    subgraph Flat["What the Simulator actually runs (flat array)"]
        direction LR
        G1["NAND #0"] --- G2["NAND #1"] --- G3["NAND #2"] --- G4["NAND #3"] --- Gdots["... thousands more"]
    end

    class CPU,ALU,ADD,XOR1,NAND1 nestedNode;
    class G1,G2,G3,G4,Gdots flatNode;
    style Nested fill:#161b22,stroke:#8b949e,stroke-width:2px,color:#f0f6fc;
    style Flat fill:#0d1117,stroke:#58a6ff,stroke-width:2px,color:#f0f6fc;
    linkStyle default stroke:#c9d1d9,stroke-width:1.5px;
```

Nesting depth becomes purely a *user organization* concept. A CPU built from 10,000 nested chip instances runs exactly as fast as 10,000 raw NAND gates laid out flat — because that's literally what it becomes.

## 🔬 How the Simulation Actually Works

The engine models everything as one of **six** primitive gate types (`GateType`):

| Primitive | Behavior |
|---|---|
| **NAND** | `!(A && B)`. The single universal gate — every other gate you place (AND, OR, XOR, NOT, latches...) compiles down to a network of these. |
| **Input** | A user- or outer-chip-driven source of logic level. |
| **Output** | A sink that reflects whatever drives it (including boundary pins on attached peripherals). |
| **TriStateBuffer** | Data on input A, enable on input B. Drives High/Low when enabled, Floating when not — the building block for shared buses. |
| **BusResolver** | Merges multiple drivers on one net: Floating yields to the other driver, a High meeting a Low becomes Contention. Inserted automatically by the compiler. |
| **Lut** | A verified up-to-6-input 4-state lookup table (`LutBinding`) produced by collapsing purely combinational sub-chips (`VerifiedSubchipLut`) for $O(1)$ supergate evaluation. |

The **Clock** you place in the editor isn't a separate primitive: it compiles to an Input gate, and the simulation loop flips it every `period / 2` ticks — independently of every other clock in the circuit.

Simulation runs on a dedicated background **`SimulationWorker`** thread (`src/engine/worker.rs`) receiving `SimCommand` messages and publishing immutable `SimSnapshot` frames (gate states, probe waveforms, display pixels, UART logs, and debug stop events) to the UI. Depending on the selected `ExecutionMode`, ticks are driven in one of three ways:

1. **Standard (`Simulator::propagate_events`)** — Instead of a brute-force loop that re-checks every gate every frame, the reference simulator keeps an **event queue** split into one queue per topological depth. When an input changes, only its *direct dependents* get queued for re-evaluation — and their state change (if any) cascades to *their* dependents, and so on. Wide layers evaluate in parallel across CPU cores with Rayon, while narrow layers stay single-threaded.
2. **Turbo Fast-Path (`TurboEngine` / `ExecutionMode::TurboFastPath`)** — Compacts the gate graph via Tarjan SCC condensation into topologically ordered acyclic and cyclic blocks, evaluating combinational stages in a single pass with zero queue overhead.
3. **Turbo JIT (`TurboEngine` / `ExecutionMode::TurboJit`)** — Compiles the Tarjan-ordered settle loop into native machine code using **Cranelift** (`x86_64`, `aarch64`, `riscv64`, `s390x`) and automatically runs a **Pure-NAND parity self-test** against the reference `Simulator` before enabling, falling back safely to `TurboFastPath` or `Standard` if unavailable or divergent.

```mermaid
sequenceDiagram
    participant U as You (toggle a switch)
    participant S as Simulator
    participant Q as Event Queue
    participant G as Dependent Gates

    U->>S: set_input(gate, true)
    S->>S: state changed?
    alt state actually changed
        S->>Q: enqueue direct dependents
        loop until queue empty
            Q->>G: pop & evaluate gate
            G->>G: new_state = f(inputs)
            alt output changed
                G->>Q: enqueue its own dependents
            end
        end
    else no change
        S-->>U: nothing to do, skip entirely
    end
```

Wires carry a **4-state signal** rather than a plain boolean — `Floating (00)`, `Low (01)`, `High (10)`, and `Contention (11)` — which is what makes bus junctions, tri-state buffers, and "why is this pin doing nothing" debugging actually possible.

To stop a zero-delay feedback loop (e.g. an inverter wired directly back to itself) from freezing the app in an infinite evaluation loop, `propagate_events` enforces a linear evaluation budget ($100 \times \text{capacity}$) for each propagation pass. Blow past it and the engine reports an `Oscillation detected` error instead of hanging your session.

## 🚀 Quick Start

You have two paths in. Pick whichever matches your patience level.

### Option A — Just Run the Binary (fastest)

No Rust, no compiling, no dependencies. Just download and double-click.

1. Head to the **[Releases page](../../releases)**.
2. Grab the build for your platform:
   - 🪟 **Windows** → `logic_simulator_bin.exe`
   - 🤖 **Android** → `logic_simulator.apk` *(you may need to allow "install from unknown sources" the first time)*
3. Run it. That's it — you're placing gates in seconds.

> Every release binary is code-signed with a build attestation and scanned by VirusTotal before publishing (see the badges up top) — you can verify provenance yourself via the GitHub Actions run for that release tag.

### Option B — Build From Source

For when you want to hack on the engine itself, or your platform isn't covered by a pre-built binary (Linux / macOS).

#### 1. Install prerequisites

**Rust toolchain** (all platforms):
```bash
# via rustup — https://rustup.rs
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Linux only** — graphics & audio dependencies for eframe/egui:
```bash
sudo apt-get update
sudo apt-get install -y pkg-config libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
```

**Windows / macOS** — no extra system packages needed beyond a working Rust toolchain.

#### 2. Clone & run

```bash
git clone https://github.com/Sayanthegamer/digital_logic.git
cd digital_logic

# Debug build — fast to compile, noticeably slower simulation
cargo run

# Release build — REQUIRED for anything beyond toy circuits.
# Compiler optimizations make a massive difference once you're
# simulating hundreds or thousands of gates.
cargo run --release

# Optional: build without Cranelift JIT (falls back to TurboFastPath / Standard)
cargo run --release --no-default-features
```

Run the test suite (51 unit tests and 20 integration suites, 138 total tests — covering NAND truth tables, SR latches, multi-domain clocks, nested-chip compilation, 32-bit CPU pure-NAND arithmetic, multi-bank activity-gated RAM, topological sleep-gating detection, SoA/CSR storage, peripherals, multi-ISA assembler, debugger breakpoints/watchpoints, Turbo Fast-Path & Cranelift JIT parity, LUT verification, simulation worker, and pure-NAND 4-bit RAM & ALU verification):

```bash
cargo test
```

#### 3. (Optional) Build for Android

<details>
<summary>Click to expand Android build steps</summary>

```bash
# Install Android targets
rustup target add aarch64-linux-android armv7-linux-androideabi

# Install cargo-ndk
cargo install cargo-ndk

# Set NDK_HOME to point at your installed NDK, then:
cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release

cd android
./gradlew assembleRelease
```

Full details, including keystore generation for signed release APKs, live in [`DEPLOYMENT.md`](DEPLOYMENT.md).

</details>

The resulting executable lands at:
- **Linux / macOS:** `./target/release/logic_simulator_bin`
- **Windows:** `.\target\release\logic_simulator_bin.exe`
- **Android:** `.\android\app\build\outputs\apk\release\app-release.apk` (local build) or via the Gradle pipeline above

## ⌨️ Controls Cheat Sheet

| Action | Input |
|---|---|
| Place / Connect / Toggle Input | Left Click |
| Move component | Left Click + Drag |
| Delete selection | Right Click, or `Delete` / `Backspace` |
| Zoom | Scroll wheel / pinch |
| Pan | Right-click drag / two-finger drag |
| Open Command Palette | `Ctrl` + `K` |
| Toggle Debug Suite | `F6` |
| Fit circuit to screen | `F` |
| X-Ray Peek inside custom chips | Hold `Alt` |
| Cycle keyboard focus (components & ports) | `Tab` / `Shift` + `Tab` |
| Wire focused port / toggle focused Input | `Enter` |
| Select Input tool | `1` or `I` |
| Select Output tool | `2` or `O` |
| Select NAND tool | `3` or `N` |
| Select Clock tool | `4` or `K` *(without `Ctrl`)* |
| Select Text Annotation tool | `5` or `T` |
| Play / Pause simulation | `Space` |
| Recompile canvas | `C` |
| Verify spatial grid | `G` |
| Save project | `Ctrl` + `S` |
| Load project | `Ctrl` + `L` |
| Deselect / cancel tool / close palette | `Esc` |
| Generate Oscillation / Stress test circuit | `F11` / `F12` |
| Undo / Redo | Toolbar buttons |

## 📁 Project Layout

```
digital_logic/
├── src/
│   ├── engine/               # Pure simulation core — no rendering, no UI
│   │   ├── simulator.rs      # Event-driven propagation, SCC depth layering, defragmentation
│   │   ├── storage.rs        # Compact Struct-of-Arrays (SoA) Bit-Slab, CSR compaction, LUT bindings
│   │   ├── turbo.rs          # TurboEngine (TurboFastPath & Cranelift TurboJit) + LUT-6 verifier
│   │   ├── worker.rs         # Dedicated SimulationWorker thread & SimCommand/SimSnapshot bridge
│   │   ├── peripherals.rs    # ROM, RAM, 2D Pixel Display, 16-Key Keyboard, and UART TX
│   │   ├── assembler.rs      # Multi-ISA assembler/disassembler (Simple8, MiniRISC-16, custom JSON)
│   │   ├── debugger.rs       # Breakpoints, watchpoints, and debug stop events
│   │   ├── sleep.rs          # Activity-gated sleep domains & bit-packed latch arrays
│   │   ├── compiler.rs       # Flattens nested chips, template caching, topological gating
│   │   ├── types.rs          # GateType (incl. Lut), ComponentType, ChipBlueprint, Connection
│   │   ├── profiler.rs       # Calibrates the parallel-vs-sequential crossover threshold
│   │   └── tests.rs          # Engine unit tests
│   │
│   ├── editor/               # Native eframe + egui 0.31 frontend
│   │   ├── canvas.rs         # Visual → simulator compilation bridge & document tabs
│   │   ├── drawing*.rs       # Wire/component rendering, X-ray peek, Manhattan routing
│   │   ├── input*.rs         # Input coordinator, keyboard shortcuts, mouse/touch handlers
│   │   ├── inspection_*.rs   # "Look Inside" deep-trace overlay
│   │   ├── ui_assembler.rs   # Assembler Studio window & ROM/RAM flashing
│   │   ├── ui_debugger.rs    # Interactive debugger drawer (breakpoints, watchpoints, stepping)
│   │   ├── ui_catalog.rs     # Categorized Parts Toolbox & search
│   │   ├── ui_properties.rs  # Component, bus, and peripheral configuration inspector
│   │   ├── ui_global_library.rs # Global Chip Vault browser
│   │   ├── ui_main_menu.rs   # Main Menu & project launcher
│   │   ├── gui.rs            # Top/bottom workspace chrome, Command Palette, Logic Analyzer
│   │   ├── history.rs        # Command-based per-tab undo / redo stack
│   │   ├── persistence.rs    # .logic / .json project save/load
│   │   ├── svg_exporter.rs   # Vector .svg schematic export
│   │   ├── spatial_hash.rs   # 2D spatial hash grid & render cache
│   │   ├── theme.rs          # Dark EDA theme, Inter/Hack/MaterialIcons typography
│   │   └── state.rs          # EngineState / CanvasState / UiState
│   │
│   ├── lib.rs                # eframe::App native entry point and update loop
│   └── main.rs
│
├── examples/                 # Pure-NAND Bad Apple 64x64 & 128x128 circuits + .bin ROM images
├── tools/                    # Video-to-ROM converter & demo generator (video_to_rom.py)
├── assets/                   # Embedded Inter, Hack, and MaterialIcons fonts
├── android/                  # Gradle project + NativeActivity host for eframe/winit
├── .github/workflows/        # CI: Windows EXE, Android APK, tagged releases
├── ARCHITECTURE.md           # Deep dive on engine/editor separation
├── DESIGN.md                 # Data-oriented design philosophy & rationale
├── SPEC.md                   # Formal spec of primitives, peripherals & propagation rules
├── SYSTEM.md                 # System requirements & dependency list
├── DEPLOYMENT.md             # Full build & release instructions
└── CHANGELOG.md
```

## 🖥️ Platform Support

| Platform | Status | Notes |
|---|---|---|
| Windows (x86_64) | ✅ Prebuilt binary in Releases | CI-built, attested, VirusTotal-scanned every push to `main`; supports Cranelift `TurboJit` |
| Android (`arm64-v8a` & `armeabi-v7a`) | ✅ Prebuilt APK in Releases | Touch-native UI; `arm64-v8a` supports `TurboJit`, while 32-bit `armeabi-v7a` builds cleanly with `TurboFastPath` fallback |
| Linux (X11 / Wayland) | ✅ Build from source | Requires the packages listed above; supports `TurboJit` on 64-bit targets (`x86_64`, `aarch64`, `riscv64`, `s390x`) |
| macOS (Intel / Apple Silicon) | ✅ Build from source | No extra system deps beyond Rust; supports `TurboJit` on `x86_64` and `aarch64` |

Minimum system requirements: a modern x86_64/ARM64 CPU, ~2 GB RAM, and any GPU capable of OpenGL 3.3 / Metal / DirectX 11 (i.e. basically anything from the last decade). Simulation speed for large circuits is bottlenecked by **CPU performance**, not the GPU — the graphics side is deliberately lightweight so it never becomes the limiting factor.

## 📸 Screenshots & Proof of Work

| | |
|---|---|
| ![Chip inspection view](docs/media/inspection.png) | ![Custom chip catalog](docs/media/catalog.png) |
| *"Look Inside" mode — tracing live 4-state signals through the internal NAND network of an XNOR chip* | *Your growing library of reusable custom chips (AND, OR, XOR, NOT, NOR, XNOR) ready to drop onto the canvas* |

| |
|---|
| ![Mobile / Android UI](docs/media/mobile.jpg) |
| *Wiring up inputs, an AND gate, and a 7-segment display with live signal propagation* |

## 🗺 Roadmap & Known Limitations

In the interest of not oversetting expectations: this is an active, evolving project, and being honest about where it currently stands is more useful than pretending it's a finished product.

- **Works great today** for circuits up to a full CPU (100k+ primitive gates). The engine is capable of compiling and running incredibly deep nested hierarchies in low milliseconds, even on modest laptop hardware.
- **Parallelism depends on circuit shape.** Wide depth layers are evaluated across cores with Rayon, but long narrow dependency chains (a ripple-carry adder, for example) are inherently sequential, so multi-core speedup varies from circuit to circuit.
- Contributions, bug reports, and "this froze at N gates" reports are genuinely useful data points for prioritizing the next round of engine work.

## 📚 Documentation Index

Each of these goes deeper into one specific slice of the project than this README has room for:

- **[ARCHITECTURE.md](ARCHITECTURE.md)** — the engine/editor split, event-driven simulation, flat compilation, and how the editor UI is modularized.
- **[DESIGN.md](DESIGN.md)** — the data-oriented design philosophy: why NAND-only, flat index-based node storage, and flat compilation beat an OOP object graph.
- **[SPEC.md](SPEC.md)** — the formal specification of primitives, event propagation, oscillation detection, and multi-domain clock timing.
- **[SYSTEM.md](SYSTEM.md)** — supported platforms, minimum requirements, and the full dependency list.
- **[DEPLOYMENT.md](DEPLOYMENT.md)** — step-by-step build & release instructions for desktop and Android, including keystore setup.
- **[SCALE_BREAKING_POINTS.md](SCALE_BREAKING_POINTS.md)** — known performance bottlenecks and quadratic complexity limits in the simulation engine and editor/rendering layers.
- **[CHANGELOG.md](CHANGELOG.md)** — version history, following [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) and [SemVer](https://semver.org/).

## 🤝 Contributing

Issues and pull requests are welcome — whether that's a bug report, a UI polish pass, a new primitive component, or engine-level performance work. If you're planning something substantial (a new gate type, a change to the compiler's tracing logic, etc.), opening an issue first to talk through the approach will save everyone time.

If you build something interesting with this — a working ALU, a tiny CPU, a game of life implementation, anything — open an issue or a discussion with a screenshot. Seeing what people actually build is the best kind of motivation to keep pushing on the performance work described in the roadmap above.

---

<p align="center">
  Built with 🦀 Rust, <a href="https://github.com/emilk/egui">egui</a>, and <a href="https://docs.rs/eframe">eframe</a>.
</p>
