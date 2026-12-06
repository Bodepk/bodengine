//! Autoguardado y recuperación tras un cierre inesperado (E105, ADR-118).
//!
//! La copia de recuperación vive en el directorio de configuración, no junto a
//! la escena. Cada escritura usa una generación inactiva y solo publica el
//! paquete al final con `current.txt`; así una caída a mitad de escritura deja
//! disponible la generación anterior.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lunar_editor::EditorDocument;

use crate::app::EditorApp;
use crate::editor_flags;

/// Intervalo de autoguardado por defecto, en segundos.
pub(crate) const AUTOSAVE_DEFAULT_SECONDS: u32 = 30;
/// Mínimo configurable para no escribir la copia en cada frame.
pub(crate) const AUTOSAVE_MIN_SECONDS: u32 = 5;
/// Máximo configurable para que la recuperación siga siendo útil.
pub(crate) const AUTOSAVE_MAX_SECONDS: u32 = 300;
const CURRENT_FILE: &str = "current.txt";
const META_FILE: &str = "meta.txt";
const SCENE_FILE: &str = "scene.json";
const GENERATION_A: &str = "0";
const GENERATION_B: &str = "1";

/// Paquete pendiente de recuperar, ya validado y con su ruta original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recovery {
    pub(crate) root: PathBuf,
    pub(crate) scene: PathBuf,
    pub(crate) original: PathBuf,
}

/// Directorio de recuperación dentro de la configuración del editor.
#[must_use]
pub(crate) fn recovery_dir() -> PathBuf {
    crate::config::config_dir()
        .map(|dir| dir.join("recovery"))
        .unwrap_or_else(|| PathBuf::from("lunar_editor_recovery"))
}

fn current_generation(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(CURRENT_FILE)).ok()?;
    let name = text.trim();
    matches!(name, GENERATION_A | GENERATION_B).then(|| name.to_owned())
}

fn next_generation(current: Option<&str>) -> &'static str {
    if current == Some(GENERATION_A) {
        GENERATION_B
    } else {
        GENERATION_A
    }
}

/// Lee un paquete pendiente solo si la generación actual y su escena existen.
#[must_use]
pub(crate) fn pending_at(root: &Path) -> Option<Recovery> {
    let generation = current_generation(root)?;
    let directory = root.join(generation);
    let scene = directory.join(SCENE_FILE);
    if !scene.is_file() {
        return None;
    }
    let meta = fs::read_to_string(directory.join(META_FILE)).ok()?;
    let original = meta.lines().find_map(|line| line.strip_prefix("path="))?;
    if original.is_empty() {
        return None;
    }
    Some(Recovery {
        root: root.to_path_buf(),
        scene,
        original: PathBuf::from(original),
    })
}

/// Busca un paquete en el directorio real de configuración.
#[must_use]
pub(crate) fn pending() -> Option<Recovery> {
    pending_at(&recovery_dir())
}

/// Borra el paquete completo; un directorio ausente no es un error.
pub(crate) fn clear_at(root: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(root) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn write_sidecars(app: &EditorApp, directory: &Path) -> Result<(), String> {
    let sidecars = [
        (crate::scripts::MAP_FILE, app.script_map.encode()),
        (crate::materials::MAP_FILE, app.material_map.encode()),
        (crate::lights::MAP_FILE, app.light_map.encode()),
        (crate::environment::FILE, app.environment.encode()),
        (crate::ui::MAP_FILE, app.ui_document.encode()),
        (
            editor_flags::MAP_FILE,
            editor_flags::encode(&app.entity_flags),
        ),
    ];
    for (name, contents) in sidecars {
        let path = directory.join(name);
        crate::scripts::atomic_write(&path, &contents)
            .map_err(|error| format!("No se pudo autoguardar {}: {error}", path.display()))?;
    }
    Ok(())
}

/// Escribe una copia no destructiva del estado actual en la generación inactiva.
pub(crate) fn write_at(app: &EditorApp, root: &Path) -> Result<(), String> {
    let generation = next_generation(current_generation(root).as_deref());
    let directory = root.join(generation);
    if directory.exists() {
        fs::remove_dir_all(&directory)
            .map_err(|error| format!("No se pudo preparar {}: {error}", directory.display()))?;
    }
    fs::create_dir_all(&directory)
        .map_err(|error| format!("No se pudo crear {}: {error}", directory.display()))?;

    let result = (|| -> Result<(), String> {
        let scene = directory.join(SCENE_FILE);
        app.document
            .scene()
            .save_to_path(&scene)
            .map_err(|error| format!("No se pudo autoguardar la escena: {error}"))?;
        write_sidecars(app, &directory)?;

        let original = app.path.to_string_lossy().replace(['\r', '\n'], " ");
        let meta = format!("# lunar recovery (ADR-118)\npath={original}\n");
        crate::scripts::atomic_write(&directory.join(META_FILE), &meta)
            .map_err(|error| format!("No se pudo autoguardar los metadatos: {error}"))?;
        crate::scripts::atomic_write(&root.join(CURRENT_FILE), &format!("{generation}\n"))
            .map_err(|error| format!("No se pudo publicar la copia de recuperación: {error}"))
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&directory);
    }
    result
}

impl EditorApp {
    /// Carga el paquete pendiente al arrancar la ventana, sin aplicarlo.
    pub(crate) fn load_pending_recovery(&mut self) {
        self.recovery_pending = pending();
        if self.recovery_pending.is_some() {
            self.set_status("Hay una escena autoguardada pendiente de recuperar");
        }
    }

    /// Comprueba el reloj y escribe la copia si hubo cambios desde la última.
    pub(crate) fn tick_autosave(&mut self, now: Instant) {
        self.tick_autosave_at(now, &recovery_dir());
    }

    /// Variante con raíz explícita para tests y auditoría.
    pub(crate) fn tick_autosave_at(&mut self, now: Instant, root: &Path) {
        if self.recovery_pending.is_some() {
            return;
        }
        if now.duration_since(self.autosave_at) < self.autosave_interval() {
            return;
        }
        self.autosave_at = now;

        let flags_changed = self.entity_flags != self.autosaved_flags;
        let revision_changed = self.revision != self.autosaved_revision;
        if !self.document.is_dirty() && !flags_changed {
            self.autosaved_revision = self.revision;
            return;
        }
        if !revision_changed && !flags_changed {
            return;
        }

        match write_at(self, root) {
            Ok(()) => {
                self.autosave_written = true;
                self.autosaved_revision = self.revision;
                self.autosaved_flags = self.entity_flags.clone();
            }
            Err(error) => {
                self.set_status_level(
                    crate::status::Level::Error,
                    format!("No se pudo autoguardar: {error}"),
                );
            }
        }
    }

    /// Aplica la escena y los sidecars de la copia y deja el documento sucio.
    pub(crate) fn recover_pending(&mut self) -> bool {
        let Some(recovery) = self.recovery_pending.clone() else {
            return false;
        };
        let document = match EditorDocument::load_from_path(&recovery.scene) {
            Ok(document) => document,
            Err(error) => {
                self.set_status_level(
                    crate::status::Level::Error,
                    format!("No se pudo recuperar {:?}: {error}", recovery.scene),
                );
                return false;
            }
        };

        self.discard_preview_for_scene_change(&recovery.original);
        let suffix = self.install_document(document, &recovery.scene);
        self.path = recovery.original.clone();
        self.path_text = recovery.original.to_string_lossy().into_owned();
        self.document.mark_dirty();
        self.scene_stamp = recovery
            .original
            .exists()
            .then(|| crate::import_options::stamp(&recovery.original));
        self.revision += 1;
        self.autosaved_revision = self.revision;
        self.autosaved_flags = self.entity_flags.clone();
        self.autosave_written = true;
        self.autosave_at = Instant::now();
        self.recovery_pending = None;
        self.set_status(format!("Recuperada {:?}{suffix}", recovery.original));
        true
    }

    /// Intervalo efectivo del autoguardado, ya acotado al rango configurable.
    #[must_use]
    pub(crate) fn autosave_interval(&self) -> Duration {
        Duration::from_secs(u64::from(
            self.autosave_seconds
                .clamp(AUTOSAVE_MIN_SECONDS, AUTOSAVE_MAX_SECONDS),
        ))
    }

    /// Ajusta el intervalo y persiste el cambio sin tocar la copia ni el historial.
    pub(crate) fn set_autosave_seconds(&mut self, seconds: u32) {
        let seconds = seconds.clamp(AUTOSAVE_MIN_SECONDS, AUTOSAVE_MAX_SECONDS);
        if self.autosave_seconds == seconds {
            return;
        }
        self.autosave_seconds = seconds;
        self.save_settings();
    }

    /// Escribe una copia de recuperación ahora, sin esperar al reloj.
    pub(crate) fn autosave_now(&mut self) {
        self.autosave_now_at(&recovery_dir());
    }

    /// Variante con raíz explícita para tests y auditoría.
    pub(crate) fn autosave_now_at(&mut self, root: &Path) {
        if self.recovery_pending.is_some() {
            return;
        }
        match write_at(self, root) {
            Ok(()) => {
                self.autosave_written = true;
                self.autosaved_revision = self.revision;
                self.autosaved_flags = self.entity_flags.clone();
                self.autosave_at = Instant::now();
                self.set_status("Copia de recuperación escrita");
            }
            Err(error) => self.set_status_level(
                crate::status::Level::Error,
                format!("No se pudo autoguardar: {error}"),
            ),
        }
    }

    /// Descarta la copia de la sesión actual sin tocar una recuperación pendiente.
    pub(crate) fn discard_session_autosave(&mut self) {
        self.discard_session_autosave_at(&recovery_dir());
    }

    /// Variante con raíz explícita para tests y auditoría.
    pub(crate) fn discard_session_autosave_at(&mut self, root: &Path) {
        if self.recovery_pending.is_some() {
            return;
        }
        let _ = clear_at(root);
        self.autosave_written = false;
        self.autosaved_revision = self.revision;
        self.autosaved_flags = self.entity_flags.clone();
        self.autosave_at = Instant::now();
        self.set_status("Copia de autoguardado descartada");
    }

    /// Elimina la copia pendiente sin tocar la escena abierta.
    pub(crate) fn discard_pending_recovery(&mut self) {
        let Some(recovery) = self.recovery_pending.take() else {
            return;
        };
        let _ = clear_at(&recovery.root);
        self.autosave_written = false;
        self.autosaved_revision = self.revision;
        self.autosaved_flags = self.entity_flags.clone();
        self.autosave_at = Instant::now();
        self.set_status("Autoguardado descartado");
    }

    /// Tras guardar de verdad, la copia ya no aporta nada.
    pub(crate) fn autosave_after_save(&mut self) {
        self.autosave_after_save_at(&recovery_dir());
    }

    /// Variante con raíz explícita para tests y auditoría.
    pub(crate) fn autosave_after_save_at(&mut self, root: &Path) {
        if self.recovery_pending.is_some() {
            return;
        }
        if self.autosave_written {
            let _ = clear_at(root);
            self.autosave_written = false;
        }
        self.autosaved_revision = self.revision;
        self.autosaved_flags = self.entity_flags.clone();
        self.autosave_at = Instant::now();
    }

    /// Un cierre ordenado retira la copia, salvo que haya una pendiente.
    pub(crate) fn clear_autosave_on_exit(&mut self) {
        if self.recovery_pending.is_some() {
            return;
        }
        if self.autosave_written {
            let _ = clear_at(&recovery_dir());
            self.autosave_written = false;
        }
    }
}

/// Ventana visible de configuración y gestión de la copia de recuperación.
pub(crate) fn recovery_ui(app: &mut EditorApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Autoguardar cada");
        let mut seconds = app.autosave_seconds;
        if ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(AUTOSAVE_MIN_SECONDS..=AUTOSAVE_MAX_SECONDS)
                    .speed(1.0)
                    .suffix(" s"),
            )
            .changed()
        {
            app.set_autosave_seconds(seconds);
        }
    });
    ui.label("La copia se escribe fuera de la escena y no sustituye al guardado manual.");
    ui.separator();
    let pending = app.recovery_pending.clone();
    let can_search = pending.is_none() && !app.autosave_written;
    if let Some(recovery) = pending {
        ui.label("Copia pendiente de recuperar:");
        ui.label(recovery.original.display().to_string());
        ui.horizontal(|ui| {
            if ui.button("Recuperar").clicked() {
                app.recover_pending();
            }
            if ui.button("Descartar").clicked() {
                app.discard_pending_recovery();
            }
        });
    } else {
        if app.autosave_written {
            ui.label("Hay una copia de recuperación de esta sesión.");
            if ui.button("Descartar copia").clicked() {
                app.discard_session_autosave();
            }
        } else {
            ui.label("No hay ninguna copia de recuperación pendiente.");
        }
        if ui.button("Autoguardar ahora").clicked() {
            app.autosave_now();
        }
    }
    ui.separator();
    ui.label(format!("Directorio: {}", recovery_dir().display()));
    if can_search && ui.button("Buscar copia pendiente").clicked() {
        app.load_pending_recovery();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_editor::EditorCommand;

    fn temp_root(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("lunar_recovery_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn app_with_entity(root: &Path) -> (egui::Context, EditorApp) {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.path = root.join("escena.json");
        app.path_text = app.path.to_string_lossy().into_owned();
        app.apply(EditorCommand::CreateEntity {
            id: 1,
            name: Some("Recuperable".to_owned()),
        });
        (ctx, app)
    }

    #[test]
    fn autosave_keeps_the_document_dirty_and_writes_scene_and_sidecars() {
        let root = temp_root("write");
        let (_ctx, mut app) = app_with_entity(&root);
        app.toggle_entity_hidden(1);

        write_at(&app, &root).unwrap();

        assert!(app.document.is_dirty());
        let recovery = pending_at(&root).expect("paquete publicado");
        assert_eq!(recovery.original, app.path);
        let scene = lunar_scenes::Scene::load_from_path(&recovery.scene).unwrap();
        assert_eq!(scene.entities.len(), 1);
        assert_eq!(scene.entities[0].name.as_deref(), Some("Recuperable"));
        let flags = fs::read_to_string(
            recovery
                .scene
                .parent()
                .unwrap()
                .join(editor_flags::MAP_FILE),
        )
        .unwrap();
        assert_eq!(flags, "# lunar editor.map.txt (ADR-116)\nhidden=1\n");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_second_autosave_publishes_the_other_generation() {
        let root = temp_root("generations");
        let (_ctx, mut app) = app_with_entity(&root);
        write_at(&app, &root).unwrap();
        app.apply(EditorCommand::CreateEntity {
            id: 2,
            name: Some("Segunda".to_owned()),
        });
        write_at(&app, &root).unwrap();

        assert_eq!(current_generation(&root).as_deref(), Some(GENERATION_B));
        assert!(root.join(GENERATION_A).join(SCENE_FILE).is_file());
        let recovery = pending_at(&root).unwrap();
        let scene = lunar_scenes::Scene::load_from_path(&recovery.scene).unwrap();
        assert_eq!(scene.entities.len(), 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn recovery_loads_scene_and_sidecars_and_marks_the_document_dirty() {
        let root = temp_root("recover");
        let original = root.join("original.json");
        let (_ctx, mut source) = app_with_entity(&root);
        source.path = original.clone();
        source.path_text = original.to_string_lossy().into_owned();
        source.toggle_entity_locked(1);
        write_at(&source, &root).unwrap();

        let ctx = egui::Context::default();
        let mut app = EditorApp::new(Some(original.clone()), &ctx);
        app.recovery_pending = pending_at(&root);
        assert!(app.recover_pending());

        assert_eq!(app.path, original);
        assert!(app.document.is_dirty());
        assert_eq!(app.document.scene().entities.len(), 1);
        assert!(app.entity_locked(1));
        assert_eq!(app.recovery_pending, None);
        assert!(root.join(GENERATION_A).is_dir());
        assert!(app.status_text().contains("Recuperada"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn discarding_removes_the_package_without_touching_the_document() {
        let root = temp_root("discard");
        let (_ctx, mut app) = app_with_entity(&root);
        write_at(&app, &root).unwrap();
        app.recovery_pending = pending_at(&root);
        let before = app.document.scene().clone();

        app.discard_pending_recovery();

        assert_eq!(app.document.scene(), &before);
        assert_eq!(app.recovery_pending, None);
        assert!(pending_at(&root).is_none());
        assert!(!root.exists());
        assert!(app.status_text().contains("descartado"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_real_save_clears_the_package() {
        let root = temp_root("save");
        let (_ctx, mut app) = app_with_entity(&root);
        write_at(&app, &root).unwrap();
        app.autosave_written = true;
        assert!(pending_at(&root).is_some());

        app.autosave_after_save_at(&root);

        assert!(!app.autosave_written);
        assert!(pending_at(&root).is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_tick_waits_for_the_interval_and_ignores_clean_documents() {
        let root = temp_root("tick");
        let (_ctx, mut app) = app_with_entity(&root);
        let later = app.autosave_at + app.autosave_interval() + Duration::from_secs(1);

        app.document = EditorDocument::new();
        app.tick_autosave_at(later, &root);
        assert!(pending_at(&root).is_none());

        app.apply(EditorCommand::CreateEntity { id: 3, name: None });
        app.tick_autosave_at(later + app.autosave_interval(), &root);
        assert!(pending_at(&root).is_some());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn configured_interval_drives_the_tick_and_is_clamped() {
        let root = temp_root("configured");
        let (_ctx, mut app) = app_with_entity(&root);
        app.autosave_seconds = 5;
        assert_eq!(app.autosave_interval(), Duration::from_secs(5));

        app.tick_autosave_at(app.autosave_at + Duration::from_secs(4), &root);
        assert!(pending_at(&root).is_none());
        app.tick_autosave_at(app.autosave_at + Duration::from_secs(6), &root);
        assert!(pending_at(&root).is_some());

        app.autosave_seconds = 0;
        assert_eq!(
            app.autosave_interval(),
            Duration::from_secs(u64::from(AUTOSAVE_MIN_SECONDS))
        );
        app.autosave_seconds = 10_000;
        assert_eq!(
            app.autosave_interval(),
            Duration::from_secs(u64::from(AUTOSAVE_MAX_SECONDS))
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn manual_autosave_can_be_discarded_for_the_current_session() {
        let root = temp_root("manual");
        let (_ctx, mut app) = app_with_entity(&root);

        app.autosave_now_at(&root);
        assert!(app.autosave_written);
        assert!(pending_at(&root).is_some());
        assert!(app.status_text().contains("Copia de recuperación escrita"));

        app.discard_session_autosave_at(&root);
        assert!(!app.autosave_written);
        assert!(pending_at(&root).is_none());
        assert!(app.status_text().contains("descartada"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_pending_recovery_survives_the_exit_path() {
        let root = temp_root("exit");
        let (_ctx, mut app) = app_with_entity(&root);
        write_at(&app, &root).unwrap();
        app.recovery_pending = pending_at(&root);

        app.clear_autosave_on_exit();

        assert!(pending_at(&root).is_some());
        let _ = fs::remove_dir_all(root);
    }
}
