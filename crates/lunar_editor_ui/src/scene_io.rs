//! Ciclo de documento del editor: crear, abrir, guardar y recientes (E87, ADR-098).
//!
//! Este módulo compone lecturas y escrituras de escenas. No escribe sidecars
//! por su cuenta: delega en los métodos de `app.rs` y conserva el aviso de
//! cambios sin guardar y el bloqueo durante Play.

use std::path::{Path, PathBuf};

use lunar_editor::EditorDocument;

use crate::app::{EditorApp, PendingAction};
use crate::canvas::CanvasDrag;
use crate::file_picker::{FilePicker, PickerMode, absolute_dir, parent_dir};
use crate::recent;
use crate::ui::UiDocument;

impl EditorApp {
    pub(crate) fn request_new(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        if self.document.is_dirty() {
            self.pending_action = Some(PendingAction::New);
            self.set_status("Confirma cómo guardar antes de crear una escena nueva");
        } else {
            self.new_document();
        }
    }

    pub(crate) fn request_open(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        let path = PathBuf::from(&self.path_text);
        if self.document.is_dirty() {
            self.pending_action = Some(PendingAction::Open(path));
            self.set_status("Confirma cómo guardar antes de abrir otra escena");
        } else {
            self.open_path(path);
        }
    }

    pub(crate) fn open_path(&mut self, path: PathBuf) {
        if !self.ensure_editable() {
            return;
        }
        match EditorDocument::load_from_path(&path) {
            Ok(document) => {
                self.document = document;
                self.selection_anchor = None;
                self.path = path.clone();
                self.path_text = path.to_string_lossy().into_owned();
                self.discard_preview_for_scene_change(&path);
                self.revision += 1;
                self.load_scripts();
                self.load_materials();
                self.load_lights();
                self.load_environment();
                self.load_ui();
                self.refresh_guids();
                let (rewritten, broken) = self.rewrite_asset_paths();
                let suffix = crate::guids::describe_guid_changes(rewritten, &broken);
                self.set_status(format!("Abierta {path:?}{suffix}"));
                self.remember(path);
            }
            Err(error) => self.set_status(format!("No se pudo abrir {path:?}: {error}")),
        }
    }

    pub(crate) fn open_recent(&mut self, path: String) {
        self.path_text = path;
        self.request_open();
    }

    pub(crate) fn begin_save_as(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        self.save_as_buffer = self.path_text.clone();
        self.save_as_open = true;
    }

    /// Abre el explorador en la carpeta de la ruta correspondiente.
    pub(crate) fn begin_picker(&mut self, mode: PickerMode) {
        let text = match mode {
            PickerMode::Open => self.path_text.clone(),
            PickerMode::Save => self.save_as_buffer.clone(),
            PickerMode::OpenPreview => self.preview_path_text.clone(),
        };
        let path = absolute_dir(&PathBuf::from(&text));
        let directory = parent_dir(&path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.picker = Some(FilePicker::new(mode, directory, name));
    }

    pub(crate) fn commit_save_as(&mut self, path_text: String) {
        self.save_as_open = false;
        if self.save_to(PathBuf::from(&path_text)) {
            self.path_text = path_text;
        }
    }

    /// Guarda en la ruta del documento, nunca en la del campo de texto, para
    /// que «Guardar» no sobrescriba una escena distinta si se editó la ruta.
    pub(crate) fn save(&mut self) -> bool {
        self.save_to(self.path.clone())
    }

    pub(crate) fn save_to(&mut self, path: PathBuf) -> bool {
        if !self.ensure_editable() {
            return false;
        }
        self.refresh_guids();
        let (rewritten, broken) = self.rewrite_asset_paths();
        let suffix = crate::guids::describe_guid_changes(rewritten, &broken);
        match self.document.save_to_path(&path) {
            Ok(()) => {
                self.path = path.clone();
                match self
                    .write_scripts_for(&path)
                    .and_then(|()| self.write_materials_for(&path))
                    .and_then(|()| self.write_lights_for(&path))
                    .and_then(|()| self.write_environment_for(&path))
                    .and_then(|()| self.write_ui_for(&path))
                {
                    Ok(()) => {
                        self.set_status(format!("Guardada {path:?}{suffix}"));
                        self.remember(path);
                        true
                    }
                    Err(error) => {
                        self.set_status_level(crate::status::Level::Error, error);
                        false
                    }
                }
            }
            Err(error) => {
                self.set_status(format!("No se pudo guardar {path:?}: {error}"));
                false
            }
        }
    }

    /// Guardado usado por la consola: no escribe en `status_log` para que el
    /// resultado del comando sea el único mensaje registrado.
    pub(crate) fn console_save(&mut self, path: Option<&str>) -> Result<String, String> {
        if !self.ensure_editable() {
            return Err("Detén la simulación antes de editar".to_owned());
        }
        let target = path.map(PathBuf::from).unwrap_or_else(|| self.path.clone());
        if target.as_os_str().is_empty() {
            return Err("La escena no tiene ruta: usa save <ruta>".to_owned());
        }
        self.refresh_guids();
        let (rewritten, broken) = self.rewrite_asset_paths();
        let suffix = crate::guids::describe_guid_changes(rewritten, &broken);
        match self.document.save_to_path(&target) {
            Ok(()) => {
                self.path = target.clone();
                self.write_scripts_for(&target)?;
                self.write_materials_for(&target)?;
                self.write_lights_for(&target)?;
                self.write_environment_for(&target)?;
                self.remember(target.clone());
                Ok(format!("Guardada {target:?}{suffix}"))
            }
            Err(error) => Err(format!("No se pudo guardar {target:?}: {error}")),
        }
    }

    /// Apertura usada por la consola; respeta el aviso de cambios sin guardar.
    pub(crate) fn console_load(&mut self, text: &str) -> Result<String, String> {
        if !self.ensure_editable() {
            return Err("Detén la simulación antes de editar".to_owned());
        }
        let path = PathBuf::from(text);
        if self.document.is_dirty() {
            self.pending_action = Some(PendingAction::Open(path));
            return Ok("Cambios sin guardar: confirma antes de abrir otra escena".to_owned());
        }
        match EditorDocument::load_from_path(&path) {
            Ok(document) => {
                self.document = document;
                self.selection_anchor = None;
                self.path = path.clone();
                self.path_text = path.to_string_lossy().into_owned();
                self.discard_preview_for_scene_change(&path);
                self.revision += 1;
                self.load_scripts();
                self.load_materials();
                self.load_lights();
                self.load_environment();
                self.load_ui();
                self.refresh_guids();
                let (rewritten, broken) = self.rewrite_asset_paths();
                let suffix = crate::guids::describe_guid_changes(rewritten, &broken);
                self.remember(path.clone());
                Ok(format!("Abierta {path:?}{suffix}"))
            }
            Err(error) => Err(format!("No se pudo abrir {path:?}: {error}")),
        }
    }

    pub(crate) fn save_and_continue(&mut self) {
        if self.save() {
            self.continue_pending();
        }
    }

    pub(crate) fn discard_and_continue(&mut self) {
        self.continue_pending();
    }

    pub(crate) fn cancel_pending(&mut self) {
        self.pending_action = None;
        self.set_status("Acción cancelada");
    }

    fn continue_pending(&mut self) {
        if let Some(action) = self.pending_action.take() {
            match action {
                PendingAction::New => self.new_document(),
                PendingAction::Open(path) => self.open_path(path),
            }
        }
    }

    fn remember(&mut self, path: PathBuf) {
        let text = path.to_string_lossy().into_owned();
        self.recent = recent::remember(&self.recent, &text);
        let _ = recent::save(&self.recent);
    }

    /// Quita una ruta de los recientes y persiste solo si cambió algo (E93).
    pub(crate) fn forget_recent(&mut self, path: &str) {
        let next = recent::remove(&self.recent, path);
        if next == self.recent {
            return;
        }
        self.recent = next;
        let _ = recent::save(&self.recent);
    }

    /// Vacía los recientes y persiste solo si había entradas (E93).
    pub(crate) fn clear_recent(&mut self) {
        if self.recent.is_empty() {
            return;
        }
        self.recent.clear();
        let _ = recent::save(&self.recent);
    }

    pub(crate) fn new_document(&mut self) {
        self.document = EditorDocument::new();
        self.script_map = crate::scripts::ScriptMap::default();
        self.script_undo.clear();
        self.script_redo.clear();
        self.script_map_stamp = 0;
        self.script_diag_stamp = 0;
        self.material_map = crate::materials::MaterialMap::default();
        self.material_undo.clear();
        self.material_redo.clear();
        self.material_map_stamp = 0;
        self.ui_document = UiDocument::default();
        self.ui_undo.clear();
        self.ui_redo.clear();
        self.ui_map_stamp = 0;
        self.ui_selected_guid = None;
        self.selection_anchor = None;
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.path = PathBuf::from("scene.json");
        self.path_text = self.path.to_string_lossy().into_owned();
        self.discard_preview_for_scene_change(Path::new("scene.json"));
        self.revision += 1;
        self.set_status("Escena nueva");
    }
}
