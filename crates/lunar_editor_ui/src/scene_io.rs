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
                self.discard_preview_for_scene_change(&path);
                let suffix = self.install_document(document, &path);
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
                    .and_then(|()| self.write_editor_flags_for(&path))
                {
                    Ok(()) => {
                        self.scene_stamp = Some(crate::import_options::stamp(&path));
                        self.autosave_after_save();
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
                self.write_editor_flags_for(&target)?;
                self.scene_stamp = Some(crate::import_options::stamp(&target));
                self.autosave_after_save();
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
                self.discard_preview_for_scene_change(&path);
                let suffix = self.install_document(document, &path);
                self.remember(path.clone());
                Ok(format!("Abierta {path:?}{suffix}"))
            }
            Err(error) => Err(format!("No se pudo abrir {path:?}: {error}")),
        }
    }

    /// Sustituye el documento por la versión actual del disco sin abrir otra
    /// ruta (E96, ADR-107). No escribe en recientes ni cambia la ruta de replay.
    pub(crate) fn request_reload(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        if self.document.is_dirty() {
            self.pending_action = Some(PendingAction::Reload);
            self.set_status("Confirma cómo guardar antes de recargar la escena");
        } else {
            self.reload_document();
        }
    }

    /// Indica si la escena abierta cambió en disco desde la última carga o
    /// guardado correctos (E101, ADR-113). Una ruta ausente cuenta como cambio.
    #[must_use]
    pub(crate) fn scene_changed_on_disk(&self) -> bool {
        let Some(saved) = self.scene_stamp else {
            return false;
        };
        !self.path.exists() || crate::import_options::stamp(&self.path) != saved
    }

    /// Recarga la ruta actual; si la lectura falla, el documento no cambia.
    pub(crate) fn reload_document(&mut self) -> bool {
        let path = self.path.clone();
        match EditorDocument::load_from_path(&path) {
            Ok(document) => {
                self.reset_preview_session();
                let suffix = self.install_document(document, &path);
                self.set_status(format!("Recargada {path:?}{suffix}"));
                true
            }
            Err(error) => {
                self.set_status(format!("No se pudo recargar {path:?}: {error}"));
                false
            }
        }
    }

    /// Instala un documento leído del disco: ruta, selección, revisión,
    /// sidecars, GUIDs y rutas de assets. El llamador decide recientes y
    /// ruta de replay (E96, ADR-107).
    pub(crate) fn install_document(&mut self, document: EditorDocument, path: &Path) -> String {
        self.document = document;
        self.document.select(&[]);
        self.selection_anchor = None;
        self.path = path.to_path_buf();
        self.path_text = path.to_string_lossy().into_owned();
        self.revision += 1;
        self.load_scripts();
        self.load_materials();
        self.load_lights();
        self.load_editor_flags();
        self.load_environment();
        self.load_ui();
        self.refresh_guids();
        let (rewritten, broken) = self.rewrite_asset_paths();
        self.scene_stamp = Some(crate::import_options::stamp(path));
        crate::guids::describe_guid_changes(rewritten, &broken)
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
                PendingAction::Reload => {
                    self.reload_document();
                }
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
        self.entity_flags.clear();
        self.ui_document = UiDocument::default();
        self.ui_undo.clear();
        self.ui_redo.clear();
        self.ui_map_stamp = 0;
        self.ui_selection.clear();
        self.ui_drag = crate::ui::UiDrag::None;
        self.selection_anchor = None;
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.path = PathBuf::from("scene.json");
        self.path_text = self.path.to_string_lossy().into_owned();
        self.scene_stamp = None;
        self.discard_preview_for_scene_change(Path::new("scene.json"));
        self.revision += 1;
        self.set_status("Escena nueva");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_editor::EditorCommand;

    fn temp_scene(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("lunar_reload_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root.join("escena.json")
    }

    fn scene_with_entity(path: &Path) {
        let mut document = EditorDocument::new();
        document
            .apply(EditorCommand::CreateEntity {
                id: 1,
                name: Some("Desde disco".to_owned()),
            })
            .unwrap();
        document.save_to_path(path).unwrap();
    }

    #[test]
    fn reload_reads_the_scene_again_without_touching_recent() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let path = temp_scene("ok");
        scene_with_entity(&path);
        app.path = path.clone();
        app.path_text = path.to_string_lossy().into_owned();
        app.document = EditorDocument::new();
        let recent = app.recent.clone();

        assert!(app.reload_document());
        assert_eq!(app.document.scene().entities.len(), 1);
        assert_eq!(
            app.document.scene().entities[0].name.as_deref(),
            Some("Desde disco")
        );
        assert!(!app.document.is_dirty());
        assert_eq!(app.recent, recent);
        assert!(app.status_text().contains("Recargada"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_scene_stamp_tracks_loads_saves_and_external_writes() {
        let ctx = egui::Context::default();
        let path = temp_scene("stamp");
        scene_with_entity(&path);
        let mut app = EditorApp::new(Some(path.clone()), &ctx);
        assert_eq!(app.scene_stamp, Some(crate::import_options::stamp(&path)));
        assert!(!app.scene_changed_on_disk());

        std::thread::sleep(std::time::Duration::from_millis(20));
        scene_with_entity(&path);
        assert!(app.scene_changed_on_disk());

        assert!(app.reload_document());
        assert!(!app.scene_changed_on_disk());
        assert_eq!(app.scene_stamp, Some(crate::import_options::stamp(&path)));

        std::thread::sleep(std::time::Duration::from_millis(20));
        app.apply(EditorCommand::CreateEntity {
            id: 9,
            name: Some("Guardada".to_owned()),
        });
        assert!(app.save());
        assert!(!app.scene_changed_on_disk());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_removed_scene_file_is_reported_and_a_new_scene_does_not_warn() {
        let ctx = egui::Context::default();
        let path = temp_scene("removed");
        scene_with_entity(&path);
        let mut app = EditorApp::new(Some(path.clone()), &ctx);
        std::fs::remove_file(&path).unwrap();
        assert!(app.scene_changed_on_disk());

        app.new_document();
        assert!(!app.scene_changed_on_disk());
        assert_eq!(app.scene_stamp, None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn dirty_reload_asks_first_and_discard_uses_the_disk_copy() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let path = temp_scene("dirty");
        scene_with_entity(&path);
        app.path = path.clone();
        app.path_text = path.to_string_lossy().into_owned();
        app.document = EditorDocument::from_scene(lunar_scenes::Scene::new()).unwrap();
        app.apply(EditorCommand::CreateEntity {
            id: 7,
            name: Some("Sin guardar".to_owned()),
        });
        assert!(app.document.is_dirty());

        app.request_reload();
        assert_eq!(app.pending_action, Some(PendingAction::Reload));
        assert_eq!(app.document.scene().entities.len(), 1);

        app.discard_and_continue();
        assert_eq!(app.pending_action, None);
        assert_eq!(app.document.scene().entities.len(), 1);
        assert_eq!(
            app.document.scene().entities[0].name.as_deref(),
            Some("Desde disco")
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_failed_reload_keeps_the_document_in_memory() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let path = temp_scene("missing");
        app.path = path.clone();
        app.document = EditorDocument::new();
        app.apply(EditorCommand::CreateEntity {
            id: 3,
            name: Some("Intacta".to_owned()),
        });
        let before = app.document.scene().clone();

        assert!(!app.reload_document());
        assert_eq!(app.document.scene(), &before);
        assert!(app.status_text().contains("No se pudo recargar"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn the_reload_pending_action_has_a_stable_label() {
        assert_eq!(
            PendingAction::Reload.label(),
            "recargar la escena desde disco"
        );
    }
}
