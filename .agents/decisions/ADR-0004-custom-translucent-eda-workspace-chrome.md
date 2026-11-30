# ADR-0004: Zero-Dependency Custom Translucent EDA Workspace Chrome

- **Date:** 2026-11-30
- **Status:** 🟢 Accepted
- **Decider(s):** Human Engineer & Lead Architect
- **Governance Tier:** Tier 1 (Impacted Vectors: Vector 7: Module Interfaces, Vector 8: UI Stack Dependencies)

---

## 1. Context & Problem Statement

Opaque 3-sided panels squeezed the schematic canvas, bloated default padding cramped the toolbar, and adding heavy docking libraries increases binary size, compile time, and visual chrome clutter across desktop and Android.

## 2. The Decision: Why This Option Won

- **Chosen:** Custom zero-dependency frosted translucent floating capsules, collapsible edge rails, tabbed blueprint documents, `Ctrl+K` command palette, and thumb-first mobile spring sheets built directly on `egui`.
- **The Decisive Factor:** Minimizes visual clutter, keeps compile times and binary size lean, avoids third-party UI crate constraints, and adapts naturally between desktop and Android `NativeActivity`.

## 3. Rejected Alternatives ("Why Not That?")

* **Modular `egui_dock` Workbench**
  - *Why Considered:* Out-of-the-box split panes and drag-to-dock tabs.
  - *Why Rejected:* Introduces an external dependency, enforces rectangular IDE chrome clutter, and translates poorly to small mobile touchscreens.

## 4. Conscious Trade-offs (What We Sacrificed)

- Requires maintaining our own lightweight floating panel layout, tab strip, and mobile bottom-sheet physics instead of relying on an off-the-shelf docking crate.

## 5. Revisit Trigger (When to Change Your Mind)

Revisit if users require arbitrary multi-window floating OS panels or nested multi-column split views on desktop.
