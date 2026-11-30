# ADR-0003: Hybrid LUT-6 Supergate Collapsing and CSR SoA Compaction

- **Date:** 2026-11-30
- **Status:** 🟢 Accepted
- **Decider(s):** Human Engineer & Lead Architect
- **Governance Tier:** Tier 1 (Impacted Vectors: Vector 1: Numerical/Logical Correctness, Vector 4: Performance & Scaling, Vector 5: Memory Layout, Vector 8: Algorithmic Compilation)

---

## 1. Context & Problem Statement

Even with `SoAGateStorage`, per-gate `dependents: Vec<Vec<u32>>` (~48 B/gate) and per-gate `InstanceTree` `HashMap` nodes (~100+ B/gate) inflate million-gate memory footprints, while evaluating every raw NAND inside closed combinational blocks multiplies event-queue passes.

## 2. The Decision: Why This Option Won

- **Chosen:** Hybrid LUT-6 / Supergate Collapsing for closed combinational subchips (`<= 6` inputs, zero feedback, not open in Look Inside / X-Ray) layered over flat Compressed Sparse Row (`CSR`) adjacency and arithmetic contiguous subchip offsets.
- **The Decisive Factor:** Delivers maximum simulation throughput and dramatically lower memory density while guaranteeing 100% 4-state (`0b00/0b01/0b10/0b11`) truth-table equivalence and on-demand raw-NAND expansion whenever inspecting inside a chip.

## 3. Rejected Alternatives ("Why Not That?")

* **Pure Gate-Level SoA + CSR Only**
  - *Why Considered:* Single uniform gate evaluation model with no supergate pass.
  - *Why Rejected:* Leaves multi-depth combinational propagation cascades uncollapsed, yielding lower peak CPU clock throughput on large arithmetic/MUX datapaths.

## 4. Conscious Trade-offs (What We Sacrificed)

- Adds a 4-state LUT compilation pass (`<= 4^6` entries per output) and requires expanding uncollapsed gates when the user inspects inside a collapsed subchip.

## 5. Revisit Trigger (When to Change Your Mind)

Revisit if circuit scale demands native Cranelift/LLVM JIT compilation or GPU compute kernels.
