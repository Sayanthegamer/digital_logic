use super::Editor;
use super::state::{CanvasSnapshot, UndoCommand};
use std::collections::HashSet;

impl Editor {
    /// Pushes an explicit incremental undo command without cloning the entire canvas.
    pub fn push_undo_command(&mut self, cmd: UndoCommand) {
        let rev_before = self.ui.circuit_revision;
        self.bump_circuit_revision();
        let rev_after = self.ui.circuit_revision;
        self.history.undo_stack.push_back(cmd);
        self.history
            .undo_revisions
            .push_back((rev_before, rev_after));
        if self.history.undo_stack.len() > self.history.max_steps {
            self.history.undo_stack.pop_front();
            self.history.undo_revisions.pop_front();
        }
        self.history.redo_stack.clear();
        self.history.redo_revisions.clear();
        self.canvas.bump_topology_epoch();
    }

    /// Captures a full canvas snapshot (used as a fallback for bulk operations/property edits).
    /// Deduplicates consecutive identical circuit states so no-op clicks do not waste history slots.
    pub fn push_history_snapshot(&mut self) {
        if let Some(UndoCommand::FullSnapshot(last)) = self.history.undo_stack.back()
            && last.components == self.circuit.components
            && last.connections == self.circuit.connections
            && last.annotations == self.circuit.annotations
            && last.wire_nudges == self.circuit.wire_nudges
            && last.wire_offsets == self.circuit.wire_offsets
        {
            return;
        }

        let snapshot = CanvasSnapshot {
            components: self.circuit.components.clone(),
            connections: self.circuit.connections.clone(),
            annotations: self.circuit.annotations.clone(),
            next_component_id: self.circuit.next_component_id,
            pan: self.canvas.pan,
            zoom: self.canvas.zoom,
            wire_nudges: self.circuit.wire_nudges.clone(),
            wire_offsets: self.circuit.wire_offsets.clone(),
        };

        let rev_before = self.ui.circuit_revision;
        self.bump_circuit_revision();
        let rev_after = self.ui.circuit_revision;

        self.history
            .undo_stack
            .push_back(UndoCommand::FullSnapshot(Box::new(snapshot)));
        self.history
            .undo_revisions
            .push_back((rev_before, rev_after));

        if self.history.undo_stack.len() > self.history.max_steps {
            self.history.undo_stack.pop_front();
            self.history.undo_revisions.pop_front();
        }

        self.history.redo_stack.clear();
        self.history.redo_revisions.clear();
        self.canvas.bump_topology_epoch();
    }

    fn apply_command(&mut self, cmd: UndoCommand, undo_direction: bool) -> UndoCommand {
        let mut needs_compile = false;
        let mut moved_ids = HashSet::new();

        self.rebuild_comp_map();
        let inverse =
            self.apply_command_inner(cmd, undo_direction, &mut needs_compile, &mut moved_ids);

        self.rebuild_comp_map();
        if needs_compile {
            self.ui.suppress_compile_revision_bump = true;
            self.compile();
            self.ui.suppress_compile_revision_bump = false;
        } else {
            if !moved_ids.is_empty() {
                self.recompute_wire_offsets(Some(&moved_ids));
            }
            self.rebuild_spatial_grid();
        }
        self.canvas.bump_topology_epoch();

        // Clear any lingering selection or interactions
        self.canvas.selected_comp_id = None;
        self.canvas.selected_comp_ids.clear();
        self.canvas.selected_connections.clear();
        self.canvas.active_wire_drag = None;
        self.canvas.dragging_comp_id = None;
        self.canvas.dragging_annotation_idx = None;
        self.canvas.selected_annotation_idx = None;

        inverse
    }

    fn apply_command_inner(
        &mut self,
        cmd: UndoCommand,
        undo_direction: bool,
        needs_compile: &mut bool,
        moved_ids: &mut HashSet<usize>,
    ) -> UndoCommand {
        match cmd {
            UndoCommand::MoveComponents(moves) => {
                for &(id, from, to) in &moves {
                    let target = if undo_direction { from } else { to };
                    if let Some(c) = self.get_component_mut(id) {
                        c.pos = target;
                    }
                    moved_ids.insert(id);
                }
                UndoCommand::MoveComponents(moves)
            }
            UndoCommand::AddComponent { comp } => {
                *needs_compile = true;
                if undo_direction {
                    let removed_conns: Vec<_> = self
                        .circuit
                        .connections
                        .iter()
                        .filter(|c| c.src_comp_id == comp.id || c.tgt_comp_id == comp.id)
                        .copied()
                        .collect();
                    self.circuit.components.retain(|c| c.id != comp.id);
                    self.circuit
                        .connections
                        .retain(|c| c.src_comp_id != comp.id && c.tgt_comp_id != comp.id);
                    if !removed_conns.is_empty() {
                        UndoCommand::RemoveComponents {
                            comps: vec![comp],
                            connections: removed_conns,
                        }
                    } else {
                        UndoCommand::AddComponent { comp }
                    }
                } else {
                    if !self.circuit.components.iter().any(|c| c.id == comp.id) {
                        self.circuit.components.push(comp.clone());
                    }
                    UndoCommand::AddComponent { comp }
                }
            }
            UndoCommand::RemoveComponents { comps, connections } => {
                *needs_compile = true;
                if undo_direction {
                    for comp in &comps {
                        if !self.circuit.components.iter().any(|c| c.id == comp.id) {
                            self.circuit.components.push(comp.clone());
                        }
                    }
                    for conn in &connections {
                        if !self.circuit.connections.contains(conn) {
                            self.circuit.connections.push(*conn);
                        }
                    }
                } else {
                    let removed_ids: HashSet<usize> = comps.iter().map(|c| c.id).collect();
                    self.circuit
                        .components
                        .retain(|c| !removed_ids.contains(&c.id));
                    self.circuit.connections.retain(|c| {
                        !removed_ids.contains(&c.src_comp_id)
                            && !removed_ids.contains(&c.tgt_comp_id)
                            && !connections.contains(c)
                    });
                }
                UndoCommand::RemoveComponents { comps, connections }
            }
            UndoCommand::AddConnection { conn, replaced } => {
                *needs_compile = true;
                if undo_direction {
                    self.circuit.connections.retain(|c| c != &conn);
                    for old in &replaced {
                        if !self.circuit.connections.contains(old) {
                            self.circuit.connections.push(*old);
                        }
                    }
                } else {
                    self.circuit
                        .connections
                        .retain(|c| !replaced.contains(c) && c != &conn);
                    self.circuit.connections.push(conn);
                }
                UndoCommand::AddConnection { conn, replaced }
            }
            UndoCommand::RemoveConnections(conns) => {
                *needs_compile = true;
                if undo_direction {
                    for conn in &conns {
                        if !self.circuit.connections.contains(conn) {
                            self.circuit.connections.push(*conn);
                        }
                    }
                } else {
                    self.circuit.connections.retain(|c| !conns.contains(c));
                }
                UndoCommand::RemoveConnections(conns)
            }
            UndoCommand::Batch(cmds) => {
                let iter: Vec<UndoCommand> = if undo_direction {
                    cmds.into_iter().rev().collect()
                } else {
                    cmds
                };
                let mut inv = Vec::with_capacity(iter.len());
                for c in iter {
                    inv.push(self.apply_command_inner(c, undo_direction, needs_compile, moved_ids));
                }
                if undo_direction {
                    inv.reverse();
                }
                UndoCommand::Batch(inv)
            }
            UndoCommand::FullSnapshot(state) => {
                let current_snapshot = CanvasSnapshot {
                    components: self.circuit.components.clone(),
                    connections: self.circuit.connections.clone(),
                    annotations: self.circuit.annotations.clone(),
                    next_component_id: self.circuit.next_component_id,
                    pan: self.canvas.pan,
                    zoom: self.canvas.zoom,
                    wire_nudges: self.circuit.wire_nudges.clone(),
                    wire_offsets: self.circuit.wire_offsets.clone(),
                };

                self.circuit.components = state.components;
                self.circuit.connections = state.connections;
                self.circuit.annotations = state.annotations;
                self.circuit.next_component_id = state.next_component_id;
                self.canvas.pan = state.pan;
                self.canvas.zoom = state.zoom;
                let preserved_nudges = state.wire_nudges;
                let preserved_offsets = state.wire_offsets;
                self.circuit.wire_nudges = preserved_nudges.clone();
                self.circuit.wire_offsets = preserved_offsets.clone();
                self.ui.suppress_compile_revision_bump = true;
                self.compile();
                self.ui.suppress_compile_revision_bump = false;
                self.circuit.wire_nudges = preserved_nudges;
                self.circuit.wire_offsets = preserved_offsets;
                self.rebuild_spatial_grid();
                *needs_compile = false;

                UndoCommand::FullSnapshot(Box::new(current_snapshot))
            }
        }
    }

    /// Reverts the canvas to the previous state.
    pub fn undo(&mut self) {
        if let Some(cmd) = self.history.undo_stack.pop_back() {
            let rev_before_undo = self.ui.circuit_revision;
            let rev_pair = self.history.undo_revisions.pop_back();
            let inverse = self.apply_command(cmd, true);
            self.history.redo_stack.push_back(inverse);
            if let Some((rev_before, _)) = rev_pair {
                self.ui.circuit_revision = rev_before;
                self.history
                    .redo_revisions
                    .push_back((rev_before, rev_before_undo));
            } else {
                self.bump_circuit_revision();
            }
        }
    }

    /// Re-applies a previously undone state.
    pub fn redo(&mut self) {
        if let Some(cmd) = self.history.redo_stack.pop_back() {
            let rev_pair = self.history.redo_revisions.pop_back();
            let inverse = self.apply_command(cmd, false);
            self.history.undo_stack.push_back(inverse);
            if let Some((rev_before, rev_after)) = rev_pair {
                self.ui.circuit_revision = rev_after;
                self.history
                    .undo_revisions
                    .push_back((rev_before, rev_after));
            } else {
                self.bump_circuit_revision();
            }
        }
    }
}
