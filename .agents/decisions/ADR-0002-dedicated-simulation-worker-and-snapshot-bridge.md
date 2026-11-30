# ADR-0002: Dedicated Simulation Worker Thread and Double-Buffered Snapshot Bridge

- **Date:** 2026-11-30
- **Status:** 🟢 Accepted
- **Decider(s):** Human Engineer & Lead Architect
- **Governance Tier:** Tier 1 (Impacted Vectors: Vector 4: Performance & Scaling, Vector 6: Execution Model, Vector 7: Public / Module Interfaces)

---

## 1. Context & Problem Statement

Previously, `Editor::run_simulation_ticks()` executed inside the `eframe` render loop on the UI thread, capping throughput by frame budget and causing UI frame drops on heavy circuits across low-core laptops and mobile devices.

## 2. The Decision: Why This Option Won

- **Chosen:** Dedicated Simulation Worker Thread (`SimulationWorker`) with a bounded command channel, double-buffered `Arc<SimSnapshot>` state publication, waveform probe ring buffer, and next-clock-edge skipping.
- **The Decisive Factor:** Decouples simulation clock rate from UI FPS across any laptop, desktop, or Android device, keeping UI responsive at 60–120 FPS while idling at near-zero CPU when paused or settled.

## 3. Rejected Alternatives ("Why Not That?")

* **Time-Budgeted Main-Thread Ticks**
  - *Why Considered:* Zero cross-thread synchronization complexity.
  - *Why Rejected:* Couples UI frame pacing directly to simulation step latency, causing visible stutter under multi-hundred-thousand gate circuits on constrained devices.

## 4. Conscious Trade-offs (What We Sacrificed)

- Requires explicit command/snapshot synchronization between interactive editor mutations (`compile`, `set_input`) and the worker loop, plus preserving a synchronous direct-mode path for deterministic headless unit tests.

## 5. Revisit Trigger (When to Change Your Mind)

Revisit if moving to a WebAssembly single-threaded target without Web Workers or if GPU compute shaders replace CPU worker execution.
