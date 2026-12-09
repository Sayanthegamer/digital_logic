use crate::editor::color_coding::ColorOverrides;
use crate::editor::global_library;
use crate::engine::{ChipBlueprint, ComponentType};

use super::Editor;
use super::types::*;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ProjectFile {
    pub library: Vec<ChipBlueprint>,
    pub components: Vec<VisualComponent>,
    pub connections: Vec<VisualConnection>,
    pub next_component_id: usize,
    pub annotations: Vec<TextAnnotation>,
    /// Per-component and per-wire colour overrides (backward compat: defaults to empty)
    #[serde(default)]
    pub color_overrides: ColorOverrides,
    /// Manual routing nudges per wire
    #[serde(default)]
    pub wire_nudges: Vec<(crate::editor::types::VisualConnection, f32)>,
}

#[derive(serde::Serialize)]
pub struct ProjectFileRef<'a> {
    pub library: &'a [ChipBlueprint],
    pub components: &'a [VisualComponent],
    pub connections: &'a [VisualConnection],
    pub next_component_id: usize,
    pub annotations: &'a [TextAnnotation],
    pub color_overrides: &'a ColorOverrides,
    pub wire_nudges: Vec<(&'a crate::editor::types::VisualConnection, &'a f32)>,
}

impl Editor {
    pub fn save_to_path<P: AsRef<std::path::Path>>(
        &mut self,
        path: P,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if matches!(
            self.canvas.editing_target,
            crate::editor::state::EditingTarget::LibraryChip(_)
        ) {
            self.save_and_repack_blueprint();
        }

        let project = ProjectFileRef {
            library: &self.engine.library,
            components: &self.circuit.components,
            connections: &self.circuit.connections,
            next_component_id: self.circuit.next_component_id,
            annotations: &self.circuit.annotations,
            color_overrides: &self.circuit.color_overrides,
            wire_nudges: self.circuit.wire_nudges.iter().collect(),
        };

        let serialized = serde_json::to_string_pretty(&project)?;
        let mut file = std::fs::File::create(path)?;
        use std::io::Write;
        file.write_all(serialized.as_bytes())?;
        self.mark_workspace_saved();
        Ok(())
    }

    pub fn load_from_path<P: AsRef<std::path::Path>>(&mut self, path: P) -> bool {
        // Cap file reads at 50 MB to prevent OOM from maliciously large files.
        const MAX_FILE_SIZE: u64 = 50 * 1024 * 1024;
        if let Ok(file) = std::fs::File::open(path) {
            let mut contents = String::new();
            use std::io::Read;
            if file
                .take(MAX_FILE_SIZE)
                .read_to_string(&mut contents)
                .is_ok()
                && let Ok(mut project) = serde_json::from_str::<ProjectFile>(&contents)
            {
                // MIGRATION STEP: clock_period to bus_width for BusJoiner/BusSplitter
                for comp in &mut project.components {
                    if (comp.comp_type == ComponentType::BusJoiner
                        || comp.comp_type == ComponentType::BusSplitter)
                        && comp.bus_width.is_none()
                    {
                        comp.bus_width = comp.clock_period;
                    }
                }
                for bp in &mut project.library {
                    for comp in &mut bp.components {
                        if (comp.component_type == ComponentType::BusJoiner
                            || comp.component_type == ComponentType::BusSplitter)
                            && comp.bus_width.is_none()
                        {
                            comp.bus_width = comp.clock_period;
                        }
                    }
                }

                // Statically validate the library DAG and port bounds in O(V + E) time
                if let Err(e) = crate::engine::Simulator::validate_library(&project.library) {
                    eprintln!("Failed to validate project library: {e}");
                    return false;
                }

                // Import project-local chips into the global library and get index mapping
                let index_map = self.global_library.import_from_project(&project.library);
                if self.ui.persist_global_library {
                    global_library::save_global_library(&self.global_library);
                }

                // Rebuild engine library from global library
                self.engine.library = self.global_library.to_flat_list();

                self.circuit.components = project.components;

                // Remap subchip indices of loaded components to match the new flat library indices
                for comp in &mut self.circuit.components {
                    if let ComponentType::SubChip(ref mut sub_idx) = comp.comp_type
                        && let Some(&new_sub_idx) = index_map.get(sub_idx)
                    {
                        *sub_idx = new_sub_idx;
                    }
                }

                self.circuit.connections = project.connections;
                self.circuit.next_component_id = project.next_component_id;
                self.circuit.annotations = project.annotations;
                self.circuit.color_overrides = project.color_overrides;
                self.circuit.wire_nudges = project.wire_nudges.into_iter().collect();

                // Reset stale workspace/tab/selection/history state from any prior circuit
                self.canvas.editing_target = crate::editor::state::EditingTarget::MainCanvas;
                self.canvas.open_tabs = vec![crate::editor::state::EditingTarget::MainCanvas];
                self.canvas.stashed_main_canvas = None;
                self.canvas.stashed_main_history = None;
                self.canvas.stashed_main_chip_name = None;
                self.canvas.selected_comp_id = None;
                self.canvas.selected_comp_ids.clear();
                self.canvas.selected_connections.clear();
                self.canvas.selected_annotation_idx = None;
                self.canvas.clear_interaction_modes();
                self.canvas.inspection_path.clear();
                self.canvas.inspection_camera_stack.clear();
                *self.canvas.inspection_cache.borrow_mut() = None;
                self.history.undo_stack.clear();
                self.history.redo_stack.clear();
                self.history.undo_revisions.clear();
                self.history.redo_revisions.clear();
                self.history.stashed_main_revisions = None;
                self.ui.chip_name_input = "MY_CHIP".to_string();
                self.ui.opened_blueprint_hash = None;
                self.ui.opened_blueprint_revision = None;
                self.ui.opened_blueprint_name = None;
                self.ui.stashed_main_revision = None;
                self.ui.show_context_menu = None;

                // Clear previous simulator states before compiling a freshly loaded project
                self.engine.visual_to_sim_map.clear();
                self.engine.component_ports.clear();
                self.engine.compiled_components.clear();
                self.engine.top_level_sleep_info.clear();
                self.engine.dynamic_resolvers.clear();
                self.engine.instance_tree = crate::engine::types::InstanceTree::default();
                self.engine.active_clocks.clear();
                self.engine.pinned_probes.clear();
                self.engine.local_probe_history.clear();
                self.engine.peripheral_reset_pending = true;
                self.compile();
                crate::editor::layout::resolve_horizontal_overlaps(
                    &mut self.circuit.components,
                    48.0,
                );
                self.recompute_wire_offsets(None);
                self.rebuild_spatial_grid();
                self.mark_workspace_saved();
                return true;
            }
        }
        false
    }

    pub fn save_project(&mut self) -> bool {
        #[cfg(not(target_os = "android"))]
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Logic Simulator Projects", &["logic", "json"])
                .set_directory(".")
                .save_file()
            {
                match self.save_to_path(path) {
                    Ok(()) => return true,
                    Err(err) => eprintln!("Failed to save project: {err}"),
                }
            }
            false
        }

        #[cfg(target_os = "android")]
        {
            let path = match get_android_external_files_dir().or_else(|ext_err| {
                eprintln!("Failed to resolve external files dir: {ext_err}");
                get_android_internal_files_dir()
            }) {
                Ok(dir) => dir,
                Err(err) => {
                    eprintln!("Failed to resolve Android files dir: {err}");
                    return false;
                }
            };

            let mut save_path = path;
            save_path.push("project_save.logic");
            match self.save_to_path(save_path) {
                Ok(()) => true,
                Err(err) => {
                    eprintln!("Failed to save project: {err}");
                    false
                }
            }
        }
    }

    pub fn load_project(&mut self) -> bool {
        #[cfg(not(target_os = "android"))]
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Logic Simulator Projects", &["logic", "json"])
                .set_directory(".")
                .pick_file()
            {
                return self.load_from_path(path);
            }
            false
        }

        #[cfg(target_os = "android")]
        {
            let external_dir = match get_android_external_files_dir() {
                Ok(dir) => Some(dir),
                Err(err) => {
                    eprintln!("Failed to resolve external files dir: {err}");
                    None
                }
            };
            let internal_dir = match get_android_internal_files_dir() {
                Ok(dir) => Some(dir),
                Err(err) => {
                    eprintln!("Failed to resolve internal files dir: {err}");
                    None
                }
            };

            let mut external_path = external_dir.clone();
            if let Some(ref mut p) = external_path {
                p.push("project_save.logic");
            }
            let mut internal_path = internal_dir.clone();
            if let Some(ref mut p) = internal_path {
                p.push("project_save.logic");
            }

            if let Some(ref p) = external_path
                && p.exists()
                && self.load_from_path(p)
            {
                return true;
            }

            if let Some(ref p) = internal_path
                && p.exists()
                && self.load_from_path(p)
            {
                if let (Some(external_dir), Some(external_path)) = (external_dir, external_path) {
                    let _ = std::fs::create_dir_all(&external_dir);
                    if std::fs::copy(p, &external_path).is_ok() {
                        let _ = std::fs::remove_file(p);
                    }
                }
                return true;
            }

            false
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) fn get_android_external_files_dir()
-> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    use jni::objects::{JObject, JValue};

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast())? };
    let mut env = vm.attach_current_thread()?;
    let context_obj = unsafe { JObject::from_raw(ctx.context().cast()) };

    let file_obj = env
        .call_method(
            &context_obj,
            "getExternalFilesDir",
            "(Ljava/lang/String;)Ljava/io/File;",
            &[JValue::Object(&JObject::null())],
        )?
        .l()?;
    if file_obj.is_null() {
        return Err("getExternalFilesDir(null) returned null".into());
    }

    let path_jstring = env
        .call_method(&file_obj, "getAbsolutePath", "()Ljava/lang/String;", &[])?
        .l()?;
    let path: String = env.get_string((&path_jstring).into())?.into();
    Ok(std::path::PathBuf::from(path))
}

#[cfg(target_os = "android")]
pub(crate) fn get_android_internal_files_dir()
-> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    use jni::objects::JObject;

    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast())? };
    let mut env = vm.attach_current_thread()?;
    let context_obj = unsafe { JObject::from_raw(ctx.context().cast()) };

    let file_obj = env
        .call_method(&context_obj, "getFilesDir", "()Ljava/io/File;", &[])?
        .l()?;
    if file_obj.is_null() {
        return Err("getFilesDir() returned null".into());
    }

    let path_jstring = env
        .call_method(&file_obj, "getAbsolutePath", "()Ljava/lang/String;", &[])?
        .l()?;
    let path: String = env.get_string((&path_jstring).into())?.into();
    Ok(std::path::PathBuf::from(path))
}
