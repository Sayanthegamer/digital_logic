use super::Editor;
use super::state::UndoCommand;

impl Editor {
    pub fn handle_canvas_deletion(&mut self) {
        if let Some(idx) = self.canvas.selected_annotation_idx {
            self.push_history_snapshot();
            if idx < self.circuit.annotations.len() {
                self.circuit.annotations.remove(idx);
            }
            self.canvas.selected_annotation_idx = None;
        } else if !self.canvas.selected_comp_ids.is_empty()
            || !self.canvas.selected_connections.is_empty()
        {
            let removed_comps: Vec<_> = self
                .circuit
                .components
                .iter()
                .filter(|c| self.canvas.selected_comp_ids.contains(&c.id))
                .cloned()
                .collect();
            let removed_conns: Vec<_> = self
                .circuit
                .connections
                .iter()
                .filter(|c| {
                    self.canvas.selected_comp_ids.contains(&c.src_comp_id)
                        || self.canvas.selected_comp_ids.contains(&c.tgt_comp_id)
                        || self.canvas.selected_connections.contains(c)
                })
                .copied()
                .collect();

            if !removed_comps.is_empty() {
                self.push_undo_command(UndoCommand::RemoveComponents {
                    comps: removed_comps,
                    connections: removed_conns,
                });
            } else if !removed_conns.is_empty() {
                self.push_undo_command(UndoCommand::RemoveConnections(removed_conns));
            }

            self.circuit
                .components
                .retain(|c| !self.canvas.selected_comp_ids.contains(&c.id));
            self.circuit.connections.retain(|c| {
                !self.canvas.selected_comp_ids.contains(&c.src_comp_id)
                    && !self.canvas.selected_comp_ids.contains(&c.tgt_comp_id)
                    && !self.canvas.selected_connections.contains(c)
            });
            self.canvas.selected_comp_ids.clear();
            self.canvas.selected_connections.clear();
            self.canvas.selected_comp_id = None;
            self.compile();
        } else if let Some(id) = self.canvas.selected_comp_id {
            let removed_comps: Vec<_> = self
                .circuit
                .components
                .iter()
                .filter(|c| c.id == id)
                .cloned()
                .collect();
            let removed_conns: Vec<_> = self
                .circuit
                .connections
                .iter()
                .filter(|c| c.src_comp_id == id || c.tgt_comp_id == id)
                .copied()
                .collect();
            if !removed_comps.is_empty() {
                self.push_undo_command(UndoCommand::RemoveComponents {
                    comps: removed_comps,
                    connections: removed_conns,
                });
            }
            self.circuit.components.retain(|c| c.id != id);
            self.circuit
                .connections
                .retain(|c| c.src_comp_id != id && c.tgt_comp_id != id);
            self.canvas.selected_comp_id = None;
            self.compile();
        }
    }
}
