use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use egui::{Context, Ui};
use lunar_editor::preview::{PREVIEW_MAX_STEP, PreviewInput, PreviewSession};
use lunar_editor::{EditorCommand, EditorDocument, EditorError};
use lunar_scenes::{Component, SceneEntity, SceneError, Transform, normalize_asset_path};

use crate::assets::{AssetKind, AssetLibrary, AssetView, assets_ui};
use crate::canvas::{CanvasDrag, canvas_ui};
use crate::environment::Environment;
use crate::file_picker::{FilePicker, PickerMode, absolute_dir, parent_dir};
use crate::helpers::{
    audio_component, collider2_component, collider3_component, hierarchy_ids, image_component,
    next_entity_id, range_ids, toggle_selection, union_selection,
};
use crate::import_options::{ImportOptions, ReimportWatcher};
use crate::layout;
use crate::lights::{Light, LightMap, MAP_FILE as LIGHT_MAP_FILE};
use crate::materials::{MAP_FILE as MATERIAL_MAP_FILE, Material, MaterialLibrary, MaterialMap};
use crate::play::{PlayState, PreviewVerification, input_from_ctx};
use crate::recent;
use crate::status::{ConsoleFilter, LogEntry};
use crate::tools::{EntityTemplate, TransformMode, TransformSpace};
use crate::ui::UiDocument;
use crate::view3d::{Camera3D, Drag3D, ViewMode};
use crate::{hierarchy, inspector};

/// Acción que espera a resolver el aviso de cambios sin guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PendingAction {
    New,
    Open(PathBuf),
}

impl PendingAction {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::New => "crear escena nueva".to_owned(),
            Self::Open(path) => format!("abrir {}", path.display()),
        }
    }
}

/// Componente que se está editando en el inspector (ADR-030).
#[derive(Debug, Clone)]
pub(crate) struct ComponentEdit {
    pub(crate) id: u64,
    pub(crate) index: usize,
    pub(crate) component: Component,
}

/// Estado completo de los sidecars de material en un punto del historial (E47).
#[derive(Debug, Clone, PartialEq)]
struct MaterialSnapshot {
    library: MaterialLibrary,
    map: MaterialMap,
}

#[derive(Debug)]
pub(crate) struct EditorApp {
    pub(crate) document: EditorDocument,
    pub(crate) path: PathBuf,
    pub(crate) path_text: String,
    pub(crate) name_buffer: String,
    pub(crate) asset_buffer: String,
    pub(crate) translation: [f32; 3],
    pub(crate) rotation: [f32; 4],
    pub(crate) rotation_degrees: [f32; 3],
    pub(crate) scale: [f32; 3],
    pub(crate) component_edit: Option<ComponentEdit>,
    /// Última entidad usada como ancla para la selección por rango (E12) y
    /// como origen del gizmo en espacio local (E14).
    pub(crate) selection_anchor: Option<u64>,
    /// Portapapeles en memoria (E13): no se guarda en la escena y sobrevive a
    /// abrir otra o crear una nueva.
    clipboard: Vec<SceneEntity>,
    /// Nombre introducido para guardar la selección como plantilla (E15).
    pub(crate) prefab_name_buffer: String,
    /// Copias a crear desde el menú «+ Crear» (E15), acotadas en la GUI.
    pub(crate) prefab_instance_count: usize,
    synced_selection: Vec<u64>,
    synced_revision: u64,
    revision: u64,
    status: String,
    pub(crate) status_log: Vec<LogEntry>,
    pub(crate) console_filter: ConsoleFilter,
    pub(crate) console_search: String,
    /// Filtro de búsqueda de la jerarquía; no se persiste (E73, ADR-085).
    pub(crate) hierarchy_query: String,
    /// Línea en curso, historial y navegación de la consola de comandos (E19).
    pub(crate) console_input: String,
    pub(crate) console_history: Vec<String>,
    pub(crate) console_history_index: Option<usize>,
    pub(crate) console_draft: String,
    /// Ventana flotante del historial de estado; solo se persiste si está abierta (E54).
    pub(crate) show_log: bool,
    /// Ventana de historial de comandos (E45); solo se persiste si está abierta (E54).
    pub(crate) show_history: bool,
    /// Informe de validación y su ventana (E46); solo se persiste si está abierta (E54).
    pub(crate) show_validation: bool,
    pub(crate) validation_issues: Vec<crate::validation::Issue>,
    /// Filtros de la ventana de validación; no se persisten (E55, ADR-062).
    pub(crate) validation_filter: crate::validation::ValidationFilter,
    /// Incidencias de replay del Play, efímeras y fuera del documento (E62).
    preview_issues: Vec<crate::validation::Issue>,
    /// Ventana de timeline y su reloj de vista previa; solo se persiste si está abierta (E54).
    pub(crate) show_timeline: bool,
    pub(crate) timeline_state: crate::timeline::TimelineState,
    start_time: Instant,
    pub(crate) assets: AssetLibrary,
    /// GUIDs leídos de los `.meta` y alias de rutas movidas (ADR-034).
    pub(crate) guid_index: crate::guids::GuidIndex,
    pub(crate) assets_root_text: String,
    pub(crate) asset_search: String,
    pub(crate) asset_folder: String,
    pub(crate) asset_kind_filter: Option<AssetKind>,
    pub(crate) asset_view: AssetView,
    pub(crate) selected_asset: Option<String>,
    /// Opciones del asset seleccionado y ruta a la que pertenecen (E17).
    pub(crate) asset_options: ImportOptions,
    asset_options_path: Option<String>,
    /// Sondeo cooperativo de huellas en disco (E17, ADR-036).
    reimport: ReimportWatcher,
    /// Enlaces declarativos del fichero lateral `scripts.map.txt` (E20).
    pub(crate) script_map: crate::scripts::ScriptMap,
    script_undo: Vec<crate::scripts::ScriptMap>,
    script_redo: Vec<crate::scripts::ScriptMap>,
    script_map_stamp: u64,
    script_diag_stamp: u64,
    script_last_poll: u64,
    /// Materiales editor-owned y su asignación por entidad (E47, ADR-047).
    pub(crate) material_library: MaterialLibrary,
    pub(crate) material_map: MaterialMap,
    material_undo: Vec<MaterialSnapshot>,
    material_redo: Vec<MaterialSnapshot>,
    material_map_stamp: u64,
    pub(crate) material_name_buffer: String,
    /// Luces editor-owned por entidad y su historial paralelo (E49, ADR-050).
    pub(crate) light_map: LightMap,
    light_undo: Vec<LightMap>,
    light_redo: Vec<LightMap>,
    light_map_stamp: u64,
    /// Entorno del viewport y su historial paralelo (E50, ADR-051).
    pub(crate) environment: Environment,
    environment_undo: Vec<Environment>,
    environment_redo: Vec<Environment>,
    environment_stamp: u64,
    /// Documento de UI del juego y su historial paralelo (E56, ADR-064).
    pub(crate) ui_document: UiDocument,
    ui_undo: Vec<UiDocument>,
    ui_redo: Vec<UiDocument>,
    ui_map_stamp: u64,
    /// Widget seleccionado en la ventana de UI; no se persiste.
    pub(crate) ui_selected_guid: Option<String>,
    /// Ventana de entorno; solo se persiste si está abierta (E54).
    pub(crate) show_environment: bool,
    /// Ventana del editor de UI; solo se persiste si está abierta (E56).
    pub(crate) show_ui_editor: bool,
    /// Panel central y cámara orbital, restaurados al iniciar (E54, ADR-061).
    pub(crate) view_mode: ViewMode,
    /// Ayuda contextual de la barra del viewport (ADR-063); no se persiste.
    pub(crate) viewport_hint: crate::viewport_bar::ViewportHint,
    /// Relleno de la vista 3D (ADR-037/044).
    pub(crate) shading_mode: crate::view3d::ShadingMode,
    pub(crate) camera3d: Camera3D,
    /// Tamaños de panel reflejados en `settings.txt` (E54, ADR-061).
    pub(crate) hierarchy_width: f32,
    pub(crate) assets_width: f32,
    pub(crate) inspector_width: f32,
    pub(crate) console_height: f32,
    /// Última combinación escrita en `settings.txt` (E54, ADR-061).
    pub(crate) persisted_windows: [bool; 6],
    pub(crate) view3d_drag: Drag3D,
    pub(crate) view_center: [f32; 2],
    pub(crate) zoom: f32,
    pub(crate) show_grid: bool,
    /// Rejilla del suelo de la vista 3D (ADR-052); se persiste con el resto.
    pub(crate) show_grid3d: bool,
    /// Superposición de colisionadores (ADR-053); se persiste como la rejilla.
    pub(crate) show_colliders: bool,
    pub(crate) snap: bool,
    pub(crate) transform_mode: TransformMode,
    /// Espacio del gizmo de grupo (E14), persistido con el resto de preferencias.
    pub(crate) transform_space: TransformSpace,
    pub(crate) drag: CanvasDrag,
    pub(crate) preview: HashMap<u64, Transform>,
    pub(crate) play_state: PlayState,
    pub(crate) play_time: f32,
    preview_session: Option<PreviewSession>,
    preview_input: PreviewInput,
    pub(crate) preview_path_text: String,
    expected_preview_hash: Option<u64>,
    pub(crate) preview_verification: PreviewVerification,
    pub(crate) pending_action: Option<PendingAction>,
    pub(crate) save_as_open: bool,
    pub(crate) save_as_buffer: String,
    pub(crate) picker: Option<FilePicker>,
    pub(crate) recent: Vec<String>,
}

impl EditorApp {
    pub(crate) fn new(path: Option<PathBuf>, ctx: &Context) -> Self {
        let path = path.unwrap_or_else(|| PathBuf::from("scene.json"));
        let mut status = String::from("Listo");
        let document = match EditorDocument::load_from_path(&path) {
            Ok(document) => document,
            Err(EditorError::Scene(SceneError::Io(_))) => {
                status = format!("Sin escena en {}; guarda para crearla", path.display());
                EditorDocument::new()
            }
            Err(error) => {
                status = format!("No se pudo abrir {}: {error}", path.display());
                EditorDocument::new()
            }
        };
        let path_text = path.to_string_lossy().into_owned();
        let settings = crate::settings::load();
        let preview_path_text = if settings.preview_path.is_empty() {
            crate::preview_io::import_path(&path)
                .to_string_lossy()
                .into_owned()
        } else {
            settings.preview_path.clone()
        };
        let start_time = Instant::now();
        let mut status_log = Vec::new();
        crate::status::push(&mut status_log, status.clone(), 0.0);
        let assets_root_text = settings.assets_root.clone();
        let mut assets = AssetLibrary::new(PathBuf::from(&assets_root_text));
        assets.reload(ctx);
        if let Some(error) = &assets.error {
            status = error.clone();
        }
        let guid_index = crate::guids::load(&assets.root, &assets.entries);
        let mut reimport = ReimportWatcher::default();
        let samples = crate::import_options::sample(&assets.root, &assets.entries);
        let _ = reimport.poll(&samples, 0, 0);

        let mut app = Self {
            document,
            path,
            path_text: path_text.clone(),
            name_buffer: String::new(),
            asset_buffer: String::from("assets/sprite.png"),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            rotation_degrees: [0.0; 3],
            scale: [1.0; 3],
            component_edit: None,
            selection_anchor: None,
            clipboard: Vec::new(),
            prefab_name_buffer: String::new(),
            prefab_instance_count: crate::prefabs::clamp_instance_count(1),
            synced_selection: Vec::new(),
            synced_revision: 0,
            revision: 0,
            status,
            status_log,
            console_filter: ConsoleFilter::default(),
            console_search: String::new(),
            hierarchy_query: String::new(),
            console_input: String::new(),
            console_history: Vec::new(),
            console_history_index: None,
            console_draft: String::new(),
            show_log: settings.show_log,
            show_history: settings.show_history,
            show_validation: settings.show_validation,
            validation_issues: Vec::new(),
            validation_filter: crate::validation::ValidationFilter::default(),
            preview_issues: Vec::new(),
            show_timeline: settings.show_timeline,
            timeline_state: crate::timeline::TimelineState::default(),
            start_time,
            assets,
            guid_index,
            assets_root_text,
            asset_search: String::new(),
            asset_folder: String::new(),
            asset_kind_filter: None,
            asset_view: settings.asset_view,
            selected_asset: None,
            asset_options: ImportOptions::default(),
            asset_options_path: None,
            reimport,
            script_map: crate::scripts::ScriptMap::default(),
            script_undo: Vec::new(),
            script_redo: Vec::new(),
            script_map_stamp: 0,
            script_diag_stamp: 0,
            script_last_poll: 0,
            material_library: MaterialLibrary::default(),
            material_map: MaterialMap::default(),
            material_undo: Vec::new(),
            material_redo: Vec::new(),
            material_map_stamp: 0,
            material_name_buffer: String::new(),
            light_map: LightMap::default(),
            light_undo: Vec::new(),
            light_redo: Vec::new(),
            light_map_stamp: 0,
            environment: Environment::default(),
            environment_undo: Vec::new(),
            environment_redo: Vec::new(),
            environment_stamp: 0,
            ui_document: UiDocument::default(),
            ui_undo: Vec::new(),
            ui_redo: Vec::new(),
            ui_map_stamp: 0,
            ui_selected_guid: None,
            show_environment: settings.show_environment,
            show_ui_editor: settings.show_ui_editor,
            view_mode: settings.view_mode,
            viewport_hint: crate::viewport_bar::ViewportHint::default(),
            shading_mode: settings.shading_mode,
            camera3d: settings.camera,
            hierarchy_width: settings.hierarchy_width,
            assets_width: settings.assets_width,
            inspector_width: settings.inspector_width,
            console_height: settings.console_height,
            persisted_windows: [
                settings.show_log,
                settings.show_history,
                settings.show_validation,
                settings.show_timeline,
                settings.show_environment,
                settings.show_ui_editor,
            ],
            view3d_drag: Drag3D::default(),
            view_center: settings.center,
            zoom: settings.zoom,
            show_grid: settings.show_grid,
            show_grid3d: settings.show_grid3d,
            show_colliders: settings.show_colliders,
            snap: settings.snap,
            transform_mode: TransformMode::default(),
            transform_space: settings.transform_space,
            drag: CanvasDrag::None,
            preview: HashMap::new(),
            play_state: PlayState::Stopped,
            play_time: 0.0,
            preview_session: None,
            preview_input: PreviewInput::default(),
            preview_path_text,
            expected_preview_hash: None,
            preview_verification: PreviewVerification::Pending,
            pending_action: None,
            save_as_open: false,
            save_as_buffer: path_text.clone(),
            picker: None,
            recent: recent::load(),
        };
        app.load_scripts();
        app.load_materials();
        app.load_lights();
        app.load_environment();
        app.load_ui();
        app
    }

    /// Ruta del fichero lateral de enlaces junto a la escena actual.
    pub(crate) fn script_map_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, crate::scripts::MAP_FILE)
    }

    fn script_diagnostics_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, crate::scripts::DIAGNOSTICS_FILE)
    }

    fn sidecar_path(scene: &Path, name: &str) -> PathBuf {
        scene.parent().unwrap_or_else(|| Path::new(".")).join(name)
    }

    /// Lee el mapa lateral y los diagnósticos del juego sin tocar la escena.
    pub(crate) fn load_scripts(&mut self) {
        let path = self.script_map_path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let (map, errors) = crate::scripts::ScriptMap::parse(&text);
        self.script_map = map;
        self.script_map_stamp = crate::import_options::stamp(&path);
        self.script_undo.clear();
        self.script_redo.clear();
        for error in errors {
            self.set_status_level(crate::status::Level::Error, error);
        }
        self.load_script_diagnostics();
    }

    /// Ruta del fichero lateral de materiales junto a la escena actual.
    pub(crate) fn material_map_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, MATERIAL_MAP_FILE)
    }

    /// Lee materiales y asignaciones sin mutar la escena (E47, ADR-047).
    pub(crate) fn load_materials(&mut self) {
        self.material_library = MaterialLibrary::load(&self.assets.root);
        let path = self.material_map_path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        self.material_map = MaterialMap::decode(&text);
        let ids: Vec<u64> = self
            .document
            .scene()
            .entities
            .iter()
            .map(|entity| entity.id)
            .collect();
        self.material_map.retain(&ids);
        self.material_map_stamp = crate::import_options::stamp(&path);
        self.material_undo.clear();
        self.material_redo.clear();
    }

    fn write_materials_for(&mut self, path: &Path) -> Result<(), String> {
        let sidecar = Self::sidecar_path(path, MATERIAL_MAP_FILE);
        match crate::scripts::atomic_write(&sidecar, &self.material_map.encode()) {
            Ok(()) => {
                self.material_map_stamp = crate::import_options::stamp(&sidecar);
                Ok(())
            }
            Err(error) => Err(format!("No se pudo guardar {}: {error}", sidecar.display())),
        }
    }

    fn material_snapshot(&self) -> MaterialSnapshot {
        MaterialSnapshot {
            library: self.material_library.clone(),
            map: self.material_map.clone(),
        }
    }

    fn restore_materials(&mut self, snapshot: MaterialSnapshot) {
        let previous = self.material_snapshot();
        self.material_library = snapshot.library;
        self.material_map = snapshot.map;
        if previous.library != self.material_library
            && let Err(error) = self
                .material_library
                .sync_to_disk(&self.assets.root, &previous.library)
        {
            self.set_status_level(crate::status::Level::Error, error);
        }
        if let Err(error) = self.write_materials_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
        }
    }

    /// Asigna el material seleccionado a la primera entidad seleccionada.
    /// El cambio queda apareado a un paso del historial y es deshacible.
    pub(crate) fn assign_material_to_selection(&mut self, path: Option<&str>) {
        if !self.ensure_editable() {
            return;
        }
        let Some(id) = self.document.selection().first().copied() else {
            self.set_status("Selecciona una entidad para asignar el material");
            return;
        };
        self.assign_material_to_entity(id, path);
    }

    /// Asigna un material a una entidad concreta, también desde la vista 3D (E48).
    pub(crate) fn assign_material_to_entity(&mut self, id: u64, path: Option<&str>) {
        if !self.ensure_editable() {
            return;
        }
        if let Some(path) = path
            && self.material_library.get(path).is_none()
        {
            self.set_status(format!("Material no cargado: {path}"));
            return;
        }
        if self.material_map.get(id) == path {
            return;
        }
        let previous = self.material_snapshot();
        if self.try_apply(EditorCommand::MaterialEdit).is_err() {
            return;
        }
        self.material_undo.push(previous);
        self.material_redo.clear();
        self.material_map.set(id, path.map(str::to_owned));
        if let Err(error) = self.write_materials_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
            return;
        }
        self.set_status(match path {
            Some(path) => format!("Material {path} asignado a #{id}"),
            None => format!("Material retirado de #{id}"),
        });
    }

    pub(crate) fn commit_material_edit(&mut self, path: &str, material: Material) {
        if !self.ensure_editable() {
            return;
        }
        if self.material_library.get(path) == Some(&material) {
            return;
        }
        let previous = self.material_snapshot();
        if self.try_apply(EditorCommand::MaterialEdit).is_err() {
            return;
        }
        self.material_undo.push(previous);
        self.material_redo.clear();
        self.material_library.insert(path.to_owned(), material);
        if let Err(error) = self.material_library.save(&self.assets.root, path) {
            self.set_status_level(
                crate::status::Level::Error,
                format!("No se pudo guardar {path}: {error}"),
            );
            return;
        }
        self.set_status(format!("Material guardado: {path}"));
    }

    /// Crea un material con nombre seguro y le asigna GUID mediante `.meta`.
    pub(crate) fn create_material(&mut self, ctx: &Context) {
        if !self.ensure_editable() {
            return;
        }
        let stem: String = self
            .material_name_buffer
            .trim()
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        if stem.is_empty() {
            self.set_status("Escribe un nombre para el material");
            return;
        }
        let path = format!("{stem}{}", crate::materials::MATERIAL_SUFFIX);
        if self.material_library.get(&path).is_some() {
            self.set_status(format!("Ya existe el material {path}"));
            return;
        }
        let material = Material {
            name: stem.clone(),
            ..Material::default()
        };
        let previous = self.material_snapshot();
        if self.try_apply(EditorCommand::MaterialEdit).is_err() {
            return;
        }
        self.material_undo.push(previous);
        self.material_redo.clear();
        self.material_library.insert(path.clone(), material);
        if let Err(error) = self.material_library.save(&self.assets.root, &path) {
            self.set_status_level(
                crate::status::Level::Error,
                format!("No se pudo crear {path}: {error}"),
            );
            return;
        }
        self.assets.reload(ctx);
        self.rebuild_guids();
        self.selected_asset = Some(path.clone());
        self.material_name_buffer.clear();
        self.set_status(format!("Creado {path}"));
    }

    /// Ruta del fichero lateral de luces junto a la escena actual.
    pub(crate) fn light_map_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, LIGHT_MAP_FILE)
    }

    /// Lee luces y asignaciones sin mutar la escena (E49, ADR-050).
    pub(crate) fn load_lights(&mut self) {
        self.light_map = crate::lights::load(self.path.parent().unwrap_or_else(|| Path::new(".")));
        let ids: Vec<u64> = self
            .document
            .scene()
            .entities
            .iter()
            .map(|entity| entity.id)
            .collect();
        self.light_map.retain(&ids);
        self.light_map_stamp = crate::import_options::stamp(&self.light_map_path());
        self.light_undo.clear();
        self.light_redo.clear();
    }

    fn write_lights_for(&mut self, path: &Path) -> Result<(), String> {
        let sidecar = Self::sidecar_path(path, LIGHT_MAP_FILE);
        match crate::scripts::atomic_write(&sidecar, &self.light_map.encode()) {
            Ok(()) => {
                self.light_map_stamp = crate::import_options::stamp(&sidecar);
                Ok(())
            }
            Err(error) => Err(format!("No se pudo guardar {}: {error}", sidecar.display())),
        }
    }

    fn restore_lights(&mut self, snapshot: LightMap) {
        self.light_map = snapshot;
        if let Err(error) = self.write_lights_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
        }
    }

    /// Crea, edita o retira la luz de una entidad con undo/redo (ADR-050).
    pub(crate) fn commit_light(&mut self, id: u64, light: Option<Light>) {
        if !self.ensure_editable() {
            return;
        }
        if self.light_map.get(id) == light.as_ref() {
            return;
        }
        let previous = self.light_map.clone();
        if self.try_apply(EditorCommand::LightEdit).is_err() {
            return;
        }
        self.light_undo.push(previous);
        self.light_redo.clear();
        match light {
            Some(light) => self.light_map.set(id, light),
            None => self.light_map.remove(id),
        }
        if let Err(error) = self.write_lights_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
            return;
        }
        self.set_status(if light.is_some() {
            format!("Luz guardada para #{id}")
        } else {
            format!("Luz retirada de #{id}")
        });
    }

    /// Ruta del fichero lateral de entorno junto a la escena actual.
    pub(crate) fn environment_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, crate::environment::FILE)
    }

    /// Lee el entorno sin mutar la escena (E50, ADR-051).
    pub(crate) fn load_environment(&mut self) {
        self.environment =
            crate::environment::load(self.path.parent().unwrap_or_else(|| Path::new(".")));
        self.environment_stamp = crate::import_options::stamp(&self.environment_path());
        self.environment_undo.clear();
        self.environment_redo.clear();
    }

    fn write_environment_for(&mut self, path: &Path) -> Result<(), String> {
        let sidecar = Self::sidecar_path(path, crate::environment::FILE);
        match crate::scripts::atomic_write(&sidecar, &self.environment.encode()) {
            Ok(()) => {
                self.environment_stamp = crate::import_options::stamp(&sidecar);
                Ok(())
            }
            Err(error) => Err(format!("No se pudo guardar {}: {error}", sidecar.display())),
        }
    }

    fn restore_environment(&mut self, snapshot: Environment) {
        self.environment = snapshot;
        if let Err(error) = self.write_environment_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
        }
    }

    /// Aplica un cambio de cielo/niebla con el mismo historial que los sidecars (ADR-051).
    pub(crate) fn commit_environment(&mut self, next: Environment) {
        if !self.ensure_editable() || self.environment == next {
            return;
        }
        let previous = self.environment;
        if self.try_apply(EditorCommand::EnvironmentEdit).is_err() {
            return;
        }
        self.environment_undo.push(previous);
        self.environment_redo.clear();
        self.environment = next;
        if let Err(error) = self.write_environment_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
            return;
        }
        self.set_status(format!("Entorno actualizado · {}", next.mode.label()));
    }

    /// Ruta del sidecar de UI junto a la escena actual (E56, ADR-064).
    pub(crate) fn ui_map_path(&self) -> PathBuf {
        Self::sidecar_path(&self.path, crate::ui::MAP_FILE)
    }

    /// Lee `ui.map.txt` sin mutar la escena y reporta las líneas omitidas.
    pub(crate) fn load_ui(&mut self) {
        let path = self.ui_map_path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let document = UiDocument::decode(&text);
        for warning in &document.warnings {
            self.set_status_level(crate::status::Level::Warn, warning.clone());
        }
        self.ui_document = document;
        self.ui_selected_guid = None;
        self.ui_map_stamp = crate::import_options::stamp(&path);
        self.ui_undo.clear();
        self.ui_redo.clear();
    }

    fn write_ui_for(&mut self, path: &Path) -> Result<(), String> {
        let sidecar = Self::sidecar_path(path, crate::ui::MAP_FILE);
        match crate::scripts::atomic_write(&sidecar, &self.ui_document.encode()) {
            Ok(()) => {
                self.ui_map_stamp = crate::import_options::stamp(&sidecar);
                Ok(())
            }
            Err(error) => Err(format!("No se pudo guardar {}: {error}", sidecar.display())),
        }
    }

    /// Restaura el sidecar desde el historial junto con la escena.
    fn restore_ui(&mut self, snapshot: UiDocument) {
        self.ui_document = snapshot;
        if let Err(error) = self.write_ui_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
        }
    }

    /// Aplica una edición de UI con un único comando de historial (ADR-064).
    pub(crate) fn commit_ui(&mut self, next: UiDocument) {
        if !self.ensure_editable() || self.ui_document == next {
            return;
        }
        let previous = self.ui_document.clone();
        if self.try_apply(EditorCommand::UiEdit).is_err() {
            return;
        }
        self.ui_undo.push(previous);
        self.ui_redo.clear();
        self.ui_document = next;
        if let Err(error) = self.write_ui_for(&self.path.clone()) {
            self.set_status_level(crate::status::Level::Error, error);
            return;
        }
        self.set_status(format!(
            "UI actualizada · {} widget(s)",
            self.ui_document.widgets.len()
        ));
    }

    fn load_script_diagnostics(&mut self) {
        let path = self.script_diagnostics_path();
        self.script_diag_stamp = crate::import_options::stamp(&path);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for error in crate::scripts::diagnostics(&text) {
            self.set_status_level(crate::status::Level::Error, error);
        }
    }

    /// Recalcula el informe de validación sin mutar la escena (E46).
    pub(crate) fn run_validation(&mut self) {
        let text = std::fs::read_to_string(self.script_diagnostics_path()).unwrap_or_default();
        let preview_issues = self.preview_issues.clone();
        self.validation_issues = crate::validation::validate(
            self.document.scene(),
            &self.assets.entries,
            &self.guid_index,
            &self.script_map,
            &text,
            &self.ui_document,
        );
        self.validation_issues.extend(preview_issues);
        self.set_status(format!(
            "Validación: {} problema(s)",
            self.validation_issues.len()
        ));
    }

    /// Publica incidencias del replay en la categoría `Preview` (E62).
    pub(crate) fn set_preview_issues(&mut self, issues: Vec<crate::validation::Issue>) {
        self.preview_issues = issues;
        self.run_validation();
    }

    /// Retira las incidencias de replay al descartar o reemplazar la sesión.
    fn clear_preview_issues(&mut self) {
        self.preview_issues.clear();
        self.validation_issues
            .retain(|issue| issue.category != crate::validation::IssueCategory::Preview);
    }

    /// Descarta la sesión de Play al cambiar de documento (E64).
    fn discard_preview_for_scene_change(&mut self, path: &Path) {
        self.play_state = PlayState::Stopped;
        self.preview_session = None;
        self.expected_preview_hash = None;
        self.preview_verification = PreviewVerification::Pending;
        self.preview_input = PreviewInput::default();
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.view3d_drag = Drag3D::None;
        self.play_time = 0.0;
        self.clear_preview_issues();
        let derived = crate::preview_io::import_path(path)
            .to_string_lossy()
            .into_owned();
        self.remember_preview_path(derived);
    }

    /// Edita un enlace como un único paso de undo, apareado con un comando
    /// atómico del documento para que la pila del editor siga alineada.
    pub(crate) fn apply_script_binding(
        &mut self,
        id: u64,
        binding: Option<crate::scripts::Binding>,
    ) {
        if !self.ensure_editable() || self.script_map.get(id) == binding.as_ref() {
            return;
        }
        if self
            .try_apply(EditorCommand::SetTransforms {
                transforms: Vec::new(),
            })
            .is_err()
        {
            return;
        }
        self.script_map.set(id, binding);
        self.script_map_stamp = crate::import_options::stamp(&self.script_map_path());
        self.set_status(format!("Comportamiento actualizado para #{id}"));
    }

    /// Sondeo de diagnósticos y de cambios externos del fichero lateral.
    pub(crate) fn tick_scripts(&mut self, now_ms: u64) {
        const INTERVAL_MS: u64 = 750;
        if now_ms < self.script_last_poll + INTERVAL_MS {
            return;
        }
        self.script_last_poll = now_ms;
        let diagnostics_path = self.script_diagnostics_path();
        let stamp = crate::import_options::stamp(&diagnostics_path);
        if stamp != self.script_diag_stamp {
            self.script_diag_stamp = stamp;
            self.load_script_diagnostics();
        }
        let map_path = self.script_map_path();
        let stamp = crate::import_options::stamp(&map_path);
        if stamp != 0 && stamp != self.script_map_stamp && !self.document.is_dirty() {
            self.load_scripts();
            self.set_status("Enlaces de scripts recargados desde disco");
        }
        let light_path = self.light_map_path();
        let stamp = crate::import_options::stamp(&light_path);
        if stamp != 0 && stamp != self.light_map_stamp && !self.document.is_dirty() {
            self.load_lights();
            self.set_status("Luces recargadas desde disco");
        }
        let env_path = self.environment_path();
        let stamp = crate::import_options::stamp(&env_path);
        if stamp != 0 && stamp != self.environment_stamp && !self.document.is_dirty() {
            self.load_environment();
            self.set_status("Entorno recargado desde disco");
        }
        let ui_path = self.ui_map_path();
        let stamp = crate::import_options::stamp(&ui_path);
        if stamp != 0 && stamp != self.ui_map_stamp && !self.document.is_dirty() {
            self.load_ui();
            self.set_status("UI recargada desde disco");
        }
    }

    /// Actualiza la barra de estado y registra el mensaje en el historial.
    /// Los mensajes vacíos limpian la barra sin añadir una entrada.
    pub(crate) fn set_status(&mut self, message: impl Into<String>) {
        let message = message.into();
        let elapsed = self.start_time.elapsed().as_secs_f32();
        crate::status::push(&mut self.status_log, message.clone(), elapsed);
        self.status = message;
    }

    /// Mensaje con severidad elegida explícitamente (errores de consola, avisos
    /// de reimportado y opciones de asset inválidas).
    pub(crate) fn set_status_level(
        &mut self,
        level: crate::status::Level,
        message: impl Into<String>,
    ) {
        let message = message.into();
        let elapsed = self.start_time.elapsed().as_secs_f32();
        crate::status::push_level(&mut self.status_log, level, message.clone(), elapsed);
        self.status = message;
    }

    /// Única comprobación de que la escena se puede tocar. La usan tanto los
    /// atajos como los botones de la barra, para que ninguna acción escape al
    /// bloqueo durante Play (E6).
    pub(crate) fn ensure_editable(&mut self) -> bool {
        if self.play_state == PlayState::Stopped {
            true
        } else {
            self.set_status("Detén la simulación antes de editar");
            false
        }
    }

    pub(crate) fn apply(&mut self, command: EditorCommand) {
        let _ = self.try_apply(command);
    }

    /// Igual que `apply`, pero devuelve el error para la consola de comandos.
    pub(crate) fn try_apply(&mut self, command: EditorCommand) -> Result<(), String> {
        if !self.ensure_editable() {
            return Err("Detén la simulación antes de editar".to_owned());
        }
        match self.document.apply(command) {
            Ok(()) => {
                self.revision += 1;
                self.set_status("");
                let previous = self.script_map.clone();
                self.script_undo.push(previous);
                self.script_redo.clear();
                let ids: Vec<u64> = self
                    .document
                    .scene()
                    .entities
                    .iter()
                    .map(|entity| entity.id)
                    .collect();
                self.script_map.retain(&ids);
                self.material_map.retain(&ids);
                self.light_map.retain(&ids);
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status_level(crate::status::Level::Error, message.clone());
                Err(message)
            }
        }
    }

    /// Selección compartida por jerarquía, lienzo 2D y vista 3D (E12): el clic
    /// normal reemplaza, Ctrl alterna y Shift amplía el rango desde el ancla.
    pub(crate) fn select_clicked(&mut self, id: u64, ctrl: bool, shift: bool) {
        if shift {
            let range = self
                .selection_anchor
                .and_then(|anchor| {
                    let ordered = hierarchy_ids(self.document.scene());
                    let range = range_ids(&ordered, anchor, id);
                    (!range.is_empty()).then_some(range)
                })
                .unwrap_or_else(|| vec![id]);
            let next = union_selection(self.document.selection(), &range);
            self.document.select(&next);
            return;
        }
        if ctrl {
            let next = toggle_selection(self.document.selection(), id, true);
            self.document.select(&next);
        } else {
            self.document.select(&[id]);
        }
        self.selection_anchor = Some(id);
    }

    /// Limpia la selección y su ancla para que un Shift posterior no herede un
    /// rango de otra escena.
    pub(crate) fn clear_selection(&mut self) {
        self.document.select(&[]);
        self.selection_anchor = None;
    }

    /// Vista de las preferencias que se persisten (ADR-031/044).
    pub(crate) fn editor_settings(&self) -> crate::settings::EditorSettings {
        crate::settings::EditorSettings {
            assets_root: self.assets_root_text.clone(),
            center: self.view_center,
            zoom: self.zoom,
            show_grid: self.show_grid,
            show_grid3d: self.show_grid3d,
            show_colliders: self.show_colliders,
            snap: self.snap,
            transform_space: self.transform_space,
            shading_mode: self.shading_mode,
            asset_view: self.asset_view,
            hierarchy_width: self.hierarchy_width,
            assets_width: self.assets_width,
            inspector_width: self.inspector_width,
            console_height: self.console_height,
            view_mode: self.view_mode,
            camera: self.camera3d,
            show_log: self.show_log,
            show_history: self.show_history,
            show_validation: self.show_validation,
            show_timeline: self.show_timeline,
            show_environment: self.show_environment,
            show_ui_editor: self.show_ui_editor,
            preview_path: self.preview_path_text.clone(),
        }
    }

    /// Refleja los tamaños leídos de los paneles de `egui`, acotándolos con
    /// `layout.rs`. Devuelve si alguno cambió para guardar las preferencias.
    pub(crate) fn sync_panel_sizes(
        &mut self,
        hierarchy: f32,
        assets: f32,
        inspector: f32,
        console: f32,
    ) -> bool {
        let hierarchy = layout::hierarchy_width(hierarchy);
        let assets = layout::assets_width(assets);
        let inspector = layout::inspector_width(inspector);
        let console = layout::console_height(console);
        let changed = self.hierarchy_width != hierarchy
            || self.assets_width != assets
            || self.inspector_width != inspector
            || self.console_height != console;
        self.hierarchy_width = hierarchy;
        self.assets_width = assets;
        self.inspector_width = inspector;
        self.console_height = console;
        changed
    }

    /// Compara las ventanas auxiliares con la última combinación persistida.
    /// Detecta tanto cierres dentro de `egui` como aperturas desde botones.
    fn sync_window_flags(&mut self) -> bool {
        let current = [
            self.show_log,
            self.show_history,
            self.show_validation,
            self.show_timeline,
            self.show_environment,
            self.show_ui_editor,
        ];
        let changed = current != self.persisted_windows;
        self.persisted_windows = current;
        changed
    }

    /// Recuerda la ruta de replay elegida y la persiste si cambió (E67).
    pub(crate) fn remember_preview_path(&mut self, path: impl Into<String>) {
        let path = path.into();
        if self.preview_path_text == path {
            return;
        }
        self.preview_path_text = path;
        self.save_settings();
    }

    /// Persiste las preferencias de la GUI (ADR-031). Un fallo de escritura no
    /// altera el estado del editor.
    pub(crate) fn save_settings(&self) {
        let _ = crate::settings::save(&self.editor_settings());
    }

    pub(crate) fn undo(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        if self.document.undo() {
            if let Some(previous) = self.script_undo.pop() {
                self.script_redo
                    .push(std::mem::replace(&mut self.script_map, previous));
            }
            if let Some(previous) = self.material_undo.pop() {
                let current = self.material_snapshot();
                self.material_redo.push(current);
                self.restore_materials(previous);
            }
            if let Some(previous) = self.light_undo.pop() {
                let current = self.light_map.clone();
                self.light_redo.push(current);
                self.restore_lights(previous);
            }
            if let Some(previous) = self.environment_undo.pop() {
                let current = self.environment;
                self.environment_redo.push(current);
                self.restore_environment(previous);
            }
            if let Some(previous) = self.ui_undo.pop() {
                let current = self.ui_document.clone();
                self.ui_redo.push(current);
                self.restore_ui(previous);
                self.ui_selected_guid = None;
            }
            self.revision += 1;
            self.set_status("");
        } else {
            self.set_status("Nada para deshacer");
        }
    }

    pub(crate) fn redo(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        if self.document.redo() {
            if let Some(next) = self.script_redo.pop() {
                self.script_undo
                    .push(std::mem::replace(&mut self.script_map, next));
            }
            if let Some(next) = self.material_redo.pop() {
                let current = self.material_snapshot();
                self.material_undo.push(current);
                self.restore_materials(next);
            }
            if let Some(next) = self.light_redo.pop() {
                let current = self.light_map.clone();
                self.light_undo.push(current);
                self.restore_lights(next);
            }
            if let Some(next) = self.environment_redo.pop() {
                let current = self.environment;
                self.environment_undo.push(current);
                self.restore_environment(next);
            }
            if let Some(next) = self.ui_redo.pop() {
                let current = self.ui_document.clone();
                self.ui_undo.push(current);
                self.restore_ui(next);
                self.ui_selected_guid = None;
            }
            self.revision += 1;
            self.set_status("");
        } else {
            self.set_status("Nada para rehacer");
        }
    }

    /// Deshace hasta dejar `remaining` operaciones, con el mismo efecto sobre
    /// `scripts.map.txt` que una sucesión de `undo` (E45).
    pub(crate) fn undo_to(&mut self, remaining: usize) {
        if !self.ensure_editable() {
            return;
        }
        let target = remaining.min(self.document.undo_len());
        while self.document.undo_len() > target {
            self.undo();
        }
    }

    /// Rehace hasta dejar `remaining` operaciones pendientes (E45).
    pub(crate) fn redo_to(&mut self, remaining: usize) {
        if !self.ensure_editable() {
            return;
        }
        let target = remaining.min(self.document.redo_len());
        while self.document.redo_len() > target {
            self.redo();
        }
    }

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
                let suffix = Self::describe_guid_changes(rewritten, &broken);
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

    /// Escribe el mapa lateral tras un guardado correcto de la escena.
    fn write_scripts_for(&mut self, path: &Path) -> Result<(), String> {
        let sidecar = Self::sidecar_path(path, crate::scripts::MAP_FILE);
        match crate::scripts::atomic_write(&sidecar, &self.script_map.encode()) {
            Ok(()) => {
                self.script_map_stamp = crate::import_options::stamp(&sidecar);
                Ok(())
            }
            Err(error) => Err(format!("No se pudo guardar {}: {error}", sidecar.display())),
        }
    }

    fn save_to(&mut self, path: PathBuf) -> bool {
        if !self.ensure_editable() {
            return false;
        }
        self.refresh_guids();
        let (rewritten, broken) = self.rewrite_asset_paths();
        let suffix = Self::describe_guid_changes(rewritten, &broken);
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
        let suffix = Self::describe_guid_changes(rewritten, &broken);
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
                let suffix = Self::describe_guid_changes(rewritten, &broken);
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
        self.discard_preview_for_scene_change(&self.path.clone());
        self.revision += 1;
        self.set_status("Escena nueva");
    }

    pub(crate) fn delete_selected(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        let ids = self.document.selection().to_vec();
        if !ids.is_empty() {
            self.apply(EditorCommand::DeleteEntities { ids });
        }
    }

    /// Duplica toda la selección en un único comando atómico (E13).
    pub(crate) fn duplicate_selected(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        let ids = self.document.selection().to_vec();
        if ids.is_empty() {
            self.set_status("Selecciona una entidad para duplicar");
            return;
        }
        let copies = crate::helpers::duplicate_pairs(self.document.scene(), &ids);
        let count = copies.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::DuplicateEntities {
            copies,
            suffix: " copia".to_owned(),
        });
        if self.document.undo_len() > history {
            self.set_status(format!("Duplicadas {count} entidad(es)"));
        }
    }

    /// Copia la selección al portapapeles sin tocar el documento ni el historial.
    pub(crate) fn copy_selected(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        let ids = self.document.selection().to_vec();
        if ids.is_empty() {
            self.set_status("Selecciona una entidad para copiar");
            return;
        }
        self.clipboard = crate::helpers::selection_entities(self.document.scene(), &ids);
        self.set_status(format!("Copiadas {} entidad(es)", self.clipboard.len()));
    }

    /// Copia y borra en un solo paso de undo (E13).
    pub(crate) fn cut_selected(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        let ids = self.document.selection().to_vec();
        if ids.is_empty() {
            self.set_status("Selecciona una entidad para cortar");
            return;
        }
        self.clipboard = crate::helpers::selection_entities(self.document.scene(), &ids);
        let count = self.clipboard.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::DeleteEntities { ids });
        if self.document.undo_len() > history {
            self.set_status(format!("Cortadas {count} entidad(es)"));
        }
    }

    /// Pega el portapapeles con ids nuevos en un solo paso de undo (E13).
    pub(crate) fn paste_clipboard(&mut self) {
        if !self.ensure_editable() {
            return;
        }
        if self.clipboard.is_empty() {
            self.set_status("Portapapeles vacío");
            return;
        }
        let entities = crate::helpers::remap_for_paste(&self.clipboard, self.document.scene());
        let count = entities.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::PasteEntities { entities });
        if self.document.undo_len() > history {
            self.set_status(format!("Pegadas {count} entidad(es)"));
        }
    }

    /// Guarda la selección actual como plantilla en un solo paso de undo (E15).
    pub(crate) fn save_prefab(&mut self, name: &str) {
        if !self.ensure_editable() {
            return;
        }
        let name = name.trim();
        if name.is_empty() {
            self.set_status("Escribe un nombre para la plantilla");
            return;
        }
        let ids = self.document.selection().to_vec();
        if ids.is_empty() {
            self.set_status("Selecciona entidades para guardar una plantilla");
            return;
        }
        let entities = crate::helpers::selection_entities(self.document.scene(), &ids);
        let count = entities.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::SavePrefab {
            name: name.to_owned(),
            entities,
        });
        if self.document.undo_len() > history {
            self.prefab_name_buffer.clear();
            self.set_status(format!(
                "Guardada plantilla «{name}» con {count} entidad(es)"
            ));
        }
    }

    /// Instancia una plantilla tantas veces como indique el menú «+ Crear» (E15).
    pub(crate) fn instantiate_prefab(&mut self, name: &str) {
        if !self.ensure_editable() {
            return;
        }
        if !crate::prefabs::prefab_names(self.document.scene())
            .iter()
            .any(|candidate| candidate == name)
        {
            self.set_status(format!("Plantilla no encontrada: {name}"));
            return;
        }
        let copies = crate::prefabs::clamp_instance_count(self.prefab_instance_count);
        let entities = crate::prefabs::instantiate(self.document.scene(), name, copies);
        if entities.is_empty() {
            self.set_status(format!("No se pudo instanciar «{name}»"));
            return;
        }
        let created = entities.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::PasteEntities { entities });
        if self.document.undo_len() > history {
            self.set_status(format!(
                "Instanciada «{name}» ×{copies} ({created} entidad(es))"
            ));
        }
    }

    /// Aplica los cambios de una plantilla a sus instancias en un solo paso (E43).
    pub(crate) fn apply_prefab(&mut self, name: &str) {
        if !self.ensure_editable() {
            return;
        }
        let changes = crate::prefabs::propagate(self.document.scene(), name);
        if changes.transforms.is_empty() && changes.components.is_empty() {
            self.set_status(format!("No hay instancias de «{name}» que actualizar"));
            return;
        }
        let skipped = changes.skipped;
        let history = self.document.undo_len();
        self.apply(EditorCommand::ApplyPrefab {
            name: name.to_owned(),
            transforms: changes.transforms,
            components: changes.components,
        });
        if self.document.undo_len() > history {
            let message = if skipped == 0 {
                format!("Actualizadas las instancias de «{name}»")
            } else {
                format!(
                    "Actualizadas las instancias de «{name}»; {skipped} omitida(s) por estructura distinta"
                )
            };
            if skipped == 0 {
                self.set_status(message);
            } else {
                self.set_status_level(crate::status::Level::Warn, message);
            }
        }
    }

    /// Sustituye una plantilla por la selección actual, con descendientes (E43).
    pub(crate) fn update_prefab(&mut self, name: &str) {
        if !self.ensure_editable() {
            return;
        }
        let selected = self.document.selection().to_vec();
        if selected.is_empty() {
            self.set_status("Selecciona la instancia con los cambios");
            return;
        }
        let entities = crate::prefabs::template_from_scene(self.document.scene(), &selected);
        let count = entities.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::UpdatePrefab {
            name: name.to_owned(),
            entities,
        });
        if self.document.undo_len() > history {
            self.set_status(format!(
                "Actualizada plantilla «{name}» con {count} entidad(es)"
            ));
        }
    }

    /// Borra una plantilla y deja las instancias como entidades normales (E15).
    pub(crate) fn delete_prefab(&mut self, name: &str) {
        if !self.ensure_editable() {
            return;
        }
        let references = crate::prefabs::count_prefab_refs(self.document.scene(), name);
        let history = self.document.undo_len();
        self.apply(EditorCommand::DeletePrefab {
            name: name.to_owned(),
        });
        if self.document.undo_len() > history {
            self.set_status(format!(
                "Borrada plantilla «{name}»; {references} referencia(s) limpiadas"
            ));
        }
    }

    pub(crate) fn has_clipboard(&self) -> bool {
        !self.clipboard.is_empty()
    }

    /// Lee los `.meta` existentes sin crear ficheros; se usa al abrir y guardar.
    fn refresh_guids(&mut self) {
        if self.assets.error.is_some() {
            self.guid_index = crate::guids::GuidIndex::default();
            return;
        }
        self.guid_index = crate::guids::load(&self.assets.root, &self.assets.entries);
    }

    /// Genera los `.meta` ausentes y persiste el índice tras un escaneo explícito.
    fn rebuild_guids(&mut self) {
        if self.assets.error.is_some() {
            self.guid_index = crate::guids::GuidIndex::default();
            return;
        }
        self.guid_index = crate::guids::rebuild(&self.assets.root, &self.assets.entries);
    }

    /// Reescribe en memoria las rutas resueltas por GUID en un solo paso de
    /// undo. Las referencias desconocidas se devuelven para informar, sin tocarlas.
    fn rewrite_asset_paths(&mut self) -> (usize, Vec<String>) {
        if self.assets.error.is_some() || self.guid_index.is_empty() {
            return (0, Vec::new());
        }
        let broken = crate::guids::broken_paths(self.document.scene(), &self.guid_index);
        let changes = crate::guids::path_changes(self.document.scene(), &self.guid_index);
        if changes.is_empty() {
            return (0, broken);
        }
        let count = changes.len();
        let history = self.document.undo_len();
        self.apply(EditorCommand::SetComponents { changes });
        if self.document.undo_len() > history {
            (count, broken)
        } else {
            (0, broken)
        }
    }

    fn describe_guid_changes(rewritten: usize, broken: &[String]) -> String {
        let mut suffix = String::new();
        if rewritten > 0 {
            suffix.push_str(&format!("; {rewritten} ruta(s) GUID actualizada(s)"));
        }
        if !broken.is_empty() {
            suffix.push_str(&format!(
                "; {} referencia(s) rota(s): {}",
                broken.len(),
                broken.join(", ")
            ));
        }
        suffix
    }

    pub(crate) fn reload_assets(&mut self, ctx: &Context) {
        self.assets = AssetLibrary::new(PathBuf::from(&self.assets_root_text));
        self.assets.reload(ctx);
        self.rebuild_guids();
        self.load_materials();
        let (rewritten, broken) = self.rewrite_asset_paths();
        let suffix = Self::describe_guid_changes(rewritten, &broken);
        let status = match &self.assets.error {
            Some(error) => error.clone(),
            None => format!(
                "{} asset(s), {} GUID(s) en {}{suffix}",
                self.assets.entries.len(),
                self.guid_index.len(),
                self.assets.root.display()
            ),
        };
        self.set_status(status);
        self.save_settings();
    }

    /// Carga las opciones del asset seleccionado solo cuando cambia la ruta,
    /// para que los campos editables no se sobrescriban en cada frame.
    pub(crate) fn refresh_asset_options(&mut self) {
        let Some(path) = self.selected_asset.clone() else {
            self.asset_options_path = None;
            return;
        };
        if self.asset_options_path.as_deref() == Some(path.as_str()) {
            return;
        }
        self.asset_options = crate::import_options::load_for(&self.assets.root, &path);
        self.asset_options_path = Some(path);
    }

    /// Persiste las opciones en el `.meta` y recarga las miniaturas afectadas.
    pub(crate) fn save_asset_options(&mut self, ctx: &Context) {
        let Some(path) = self.selected_asset.clone() else {
            return;
        };
        let options = self.asset_options;
        match crate::import_options::save_for(&self.assets.root, &path, &options) {
            Ok(()) => {
                let changed_texture = self.assets.kind(&path) == Some(AssetKind::Image);
                self.assets.reload(ctx);
                self.refresh_guids();
                self.asset_options_path = None;
                self.refresh_asset_options();
                let suffix = if changed_texture {
                    " (miniatura actualizada)"
                } else {
                    ""
                };
                self.set_status(format!("Opciones guardadas en {path}.meta{suffix}"));
            }
            Err(error) => self.set_status_level(
                crate::status::Level::Error,
                format!("No se pudieron guardar opciones de {path}: {error}"),
            ),
        }
    }

    /// Sondeo cooperativo de cambios en disco. No crea hilos y solo muta la
    /// escena a través de `rewrite_asset_paths` cuando una ruta resuelta cambia.
    pub(crate) fn tick_reimport(&mut self, ctx: &Context, now_ms: u64) {
        const INTERVAL_MS: u64 = 750;
        let samples = crate::import_options::sample(&self.assets.root, &self.assets.entries);
        let missing = self.reimport.missing(&samples);
        let changed = self.reimport.poll(&samples, now_ms, INTERVAL_MS);
        if changed.is_empty() && missing.is_empty() {
            return;
        }
        self.assets.reload(ctx);
        self.refresh_guids();
        self.asset_options_path = None;
        self.refresh_asset_options();
        let (rewritten, broken) = self.rewrite_asset_paths();
        let suffix = Self::describe_guid_changes(rewritten, &broken);
        let message = if missing.is_empty() {
            format!(
                "Reimportado(s): {} asset(s) cambiado(s){suffix}",
                changed.len()
            )
        } else {
            format!(
                "Reimportado(s): {} cambiado(s), {} desaparecido(s){suffix}",
                changed.len(),
                missing.len()
            )
        };
        self.set_status(message);
    }

    pub(crate) fn create_entity_from_asset(&mut self, asset: &str, position: [f32; 2]) {
        if !self.ensure_editable() {
            return;
        }
        let Some(kind) = self.assets.kind(asset) else {
            self.set_status(format!("Asset no cargado: {asset}"));
            return;
        };
        if kind == AssetKind::Material {
            self.assign_material_to_selection(Some(asset));
            return;
        }
        let id = next_entity_id(self.document.scene());
        let name = PathBuf::from(asset)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("Entidad {id}"));
        self.apply(EditorCommand::CreateEntity {
            id,
            name: Some(name),
        });
        let component = match kind {
            AssetKind::Image => image_component(asset),
            AssetKind::Audio => audio_component(asset, 0.5, false),
            AssetKind::Mesh => Component::Mesh {
                asset: normalize_asset_path(asset),
                primitive: None,
            },
            AssetKind::Material => unreachable!("los materiales se asignan arriba"),
        };
        self.apply(EditorCommand::AddComponent { id, component });
        let scale = if kind == AssetKind::Mesh {
            crate::import_options::load_for(&self.assets.root, asset)
                .gltf
                .scale
        } else {
            1.0
        };
        self.apply(EditorCommand::SetTransform {
            id,
            transform: Transform {
                translation: [position[0], position[1], 0.0],
                scale: [scale; 3],
                ..Transform::default()
            },
        });
        self.set_status(format!("Creada entidad #{id} desde {asset}"));
    }

    /// Crea una entidad desde una plantilla, usando el primer asset del panel
    /// cuando la plantilla lo necesita. Todo pasa por `EditorDocument::apply`.
    pub(crate) fn create_from_template(&mut self, template: EntityTemplate) {
        if !self.ensure_editable() {
            return;
        }
        let component = match template.asset_kind() {
            Some(kind) => {
                let asset = self
                    .assets
                    .entries
                    .iter()
                    .find(|entry| entry.kind == kind)
                    .map(|entry| entry.path.clone());
                let Some(asset) = asset else {
                    let kind_name = match kind {
                        AssetKind::Image => "imagen",
                        AssetKind::Audio => "audio",
                        AssetKind::Mesh => "malla",
                        AssetKind::Material => "material",
                    };
                    self.set_status(format!(
                        "No hay asset de {} en {}",
                        kind_name,
                        self.assets.root.display()
                    ));
                    return;
                };
                Some(match kind {
                    AssetKind::Image => image_component(&asset),
                    AssetKind::Audio => audio_component(&asset, 0.5, false),
                    AssetKind::Mesh => Component::Mesh {
                        asset: normalize_asset_path(&asset),
                        primitive: None,
                    },
                    AssetKind::Material => unreachable!("ninguna plantilla crea materiales"),
                })
            }
            None => match template {
                EntityTemplate::Collider2D => Some(collider2_component()),
                EntityTemplate::Collider3D => Some(collider3_component()),
                _ => None,
            },
        };

        let id = next_entity_id(self.document.scene());
        self.apply(EditorCommand::CreateEntity {
            id,
            name: Some(template.name(id)),
        });
        if let Some(transform) = template.transform() {
            self.apply(EditorCommand::SetTransform { id, transform });
        }
        if let Some(component) = component {
            self.apply(EditorCommand::AddComponent { id, component });
        }
        if template == EntityTemplate::Light3D {
            self.commit_light(id, Some(Light::default()));
        }
        self.set_status(format!("Creada {} (#{id})", template.label()));
    }

    /// Mensaje de estado actual, expuesto a la consola y a las pruebas.
    pub(crate) fn status_text(&self) -> &str {
        &self.status
    }

    /// Sesión activa del contrato, expuesta al HUD y a las pruebas.
    pub(crate) fn preview_session(&self) -> Option<&PreviewSession> {
        self.preview_session.as_ref()
    }

    /// Mutación acotada de la sesión, usada al congelar la grabación.
    pub(crate) fn preview_session_mut(&mut self) -> Option<&mut PreviewSession> {
        self.preview_session.as_mut()
    }

    /// Captura el input de `egui` para el siguiente frame del contrato.
    fn capture_play_input(&mut self, ctx: &Context) {
        self.preview_input = if self.play_state == PlayState::Playing {
            input_from_ctx(ctx)
        } else {
            PreviewInput::default()
        };
    }

    /// Exporta la grabación activa; sin ruta, junto a la escena (E63/E68).
    pub(crate) fn export_preview_replay(&mut self, path: Option<&str>) -> Result<String, String> {
        match crate::preview_io::export_replay_to(self, path) {
            Ok((path, count)) => {
                let message = format!("Replay exportado: {} ({count} frames)", path.display());
                self.remember_preview_path(path.to_string_lossy().into_owned());
                self.set_status(message.clone());
                Ok(message)
            }
            Err(error) => {
                self.set_status_level(crate::status::Level::Error, error.clone());
                Err(error)
            }
        }
    }

    /// Exporta el informe de validación con nombre único (E76).
    pub(crate) fn export_validation_report(
        &mut self,
        path: Option<&str>,
    ) -> Result<String, String> {
        match crate::validation::export_report(self, path) {
            Ok(destination) => {
                let message = format!("Informe exportado: {}", destination.display());
                self.set_status(message.clone());
                Ok(message)
            }
            Err(error) => {
                self.set_status_level(crate::status::Level::Error, error.clone());
                Err(error)
            }
        }
    }

    /// Valida el replay configurado y publica sus incidencias (E65).
    pub(crate) fn validate_preview_replay(&mut self) -> Result<String, String> {
        let path = PathBuf::from(&self.preview_path_text);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
        let (frames, errors) = crate::preview_io::parse(&text);
        let issues = crate::preview_io::issues(&path, &errors, frames.is_empty());
        let count = issues.len();
        let detail = issues
            .iter()
            .take(3)
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>()
            .join(" · ");
        self.set_preview_issues(issues);
        if count == 0 {
            Ok(format!(
                "Replay válido: {} frame(s) en {}",
                frames.len(),
                path.display()
            ))
        } else {
            Err(format!("Replay inválido ({count}): {detail}"))
        }
    }

    /// Importa un replay escrito por E60 y lo reproduce desde la escena actual.
    pub(crate) fn import_preview_replay(&mut self) {
        match self.load_preview_replay(None) {
            Ok(message) => self.set_status(message),
            Err(error) => self.set_status_level(crate::status::Level::Error, error),
        }
    }

    /// Carga un replay desde la ruta indicada y devuelve un resultado para la consola.
    pub(crate) fn load_preview_replay(&mut self, path: Option<&str>) -> Result<String, String> {
        if let Some(path) = path {
            self.remember_preview_path(path);
        }
        if self.play_state != PlayState::Stopped {
            return Err("Detén el Play antes de cargar un replay".to_owned());
        }
        let path = PathBuf::from(&self.preview_path_text);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                let message = format!("No se pudo leer {}: {error}", path.display());
                self.set_preview_issues(vec![crate::validation::Issue::error(
                    crate::validation::IssueCategory::Preview,
                    None,
                    message.clone(),
                )]);
                return Err(message);
            }
        };
        let (frames, errors) = crate::preview_io::parse(&text);
        self.set_preview_issues(crate::preview_io::issues(&path, &errors, frames.is_empty()));
        if !errors.is_empty() {
            let detail = errors
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            return Err(format!("Replay inválido ({}): {detail}", errors.len()));
        }
        if frames.is_empty() {
            return Err("El fichero de replay no tiene frames".to_owned());
        }
        let mut session = PreviewSession::start(self.document.scene());
        if let Err(error) = session.load_frames(&frames) {
            let message = format!("No se pudo cargar el replay: {error}");
            self.set_preview_issues(vec![crate::validation::Issue::error(
                crate::validation::IssueCategory::Preview,
                None,
                message.clone(),
            )]);
            return Err(message);
        }
        if !session.start_replay() {
            let message = "No se pudo iniciar la reproducción del replay".to_owned();
            self.set_preview_issues(vec![crate::validation::Issue::error(
                crate::validation::IssueCategory::Preview,
                None,
                message.clone(),
            )]);
            return Err(message);
        }
        self.preview_session = Some(session);
        self.expected_preview_hash = crate::preview_io::parse_hash(&text);
        self.preview_verification = PreviewVerification::Pending;
        self.preview_input = PreviewInput::default();
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.play_time = 0.0;
        self.play_state = PlayState::Playing;
        Ok(format!(
            "Replay cargado: {} frame(s) desde {}",
            frames.len(),
            path.display()
        ))
    }

    /// Captura la escena y comienza la simulación determinista.
    pub(crate) fn play(&mut self) {
        if self.play_state != PlayState::Stopped {
            return;
        }
        self.clear_preview_issues();
        let mut session = PreviewSession::start(self.document.scene());
        session.begin_recording();
        let bodies = session.body_count();
        self.preview_session = Some(session);
        self.expected_preview_hash = None;
        self.preview_verification = PreviewVerification::Pending;
        self.preview_input = PreviewInput::default();
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.play_time = 0.0;
        self.play_state = PlayState::Playing;
        self.set_status(format!("Play: {bodies} cuerpo(s) dinámico(s)"));
    }

    /// Alterna entre juego y pausa. Sin efecto con la simulación detenida.
    pub(crate) fn toggle_pause(&mut self) {
        match self.play_state {
            PlayState::Playing => {
                self.play_state = PlayState::Paused;
                self.preview_input = PreviewInput::default();
                self.set_status("Play en pausa");
            }
            PlayState::Paused => {
                self.play_state = PlayState::Playing;
                self.set_status("Play reanudado");
            }
            PlayState::Stopped => {}
        }
    }

    /// Descarta la sesión y vuelve al modo edición.
    pub(crate) fn stop_play(&mut self) {
        if self.play_state == PlayState::Stopped {
            return;
        }
        if let Some(session) = self.preview_session.take()
            && self.document.scene() != session.snapshot()
        {
            // La sesión solo escribe en `preview`, así que esto no debería
            // ocurrir. Se restaura solo en ese caso para no perder el historial
            // de undo/redo en el camino normal (E6).
            match EditorDocument::from_scene(session.snapshot().clone()) {
                Ok(document) => {
                    self.document = document;
                    self.selection_anchor = None;
                }
                Err(error) => self.set_status(format!("No se pudo restaurar: {error}")),
            }
        }
        self.play_state = PlayState::Stopped;
        self.play_time = 0.0;
        self.expected_preview_hash = None;
        self.preview_verification = PreviewVerification::Pending;
        self.clear_preview_issues();
        self.preview_input = PreviewInput::default();
        self.preview.clear();
        self.drag = CanvasDrag::None;
        self.view3d_drag = Drag3D::None;
        self.set_status("Play detenido; vista previa descartada");
    }

    /// Avanza la vista previa de la timeline sin mutar la escena (E42).
    pub(crate) fn tick_timeline(&mut self, dt: f32) {
        if !self.timeline_state.playing {
            return;
        }
        let Some(id) = self.document.selection().first().copied() else {
            return;
        };
        let Some((_, clips)) = crate::timeline::selected_clips(self.document.scene(), id) else {
            return;
        };
        let Some(clip) = clips.get(self.timeline_state.clip).cloned() else {
            return;
        };
        crate::timeline::advance(&mut self.timeline_state, dt, &clip);
    }

    /// Avanza la sesión del contrato. Los cambios viven en `preview`, nunca en la escena.
    pub(crate) fn tick_play(&mut self, dt: f32) {
        if self.play_state != PlayState::Playing {
            return;
        }
        let replaying_before = self
            .preview_session
            .as_ref()
            .is_some_and(PreviewSession::is_replay_playing);
        let frame = {
            let Some(session) = self.preview_session.as_ref() else {
                return;
            };
            let step = dt.clamp(0.0, PREVIEW_MAX_STEP);
            let elapsed_ns = session
                .elapsed_ns()
                .saturating_add((step * 1_000_000_000.0) as u64);
            self.preview_input.frame(elapsed_ns)
        };
        let result = {
            let Some(session) = self.preview_session.as_mut() else {
                return;
            };
            session.step(frame)
        };
        match result {
            Ok(step) => {
                self.preview = step.transforms.into_iter().collect();
                if let Some(session) = self.preview_session.as_ref() {
                    self.play_time = session.play_time();
                }
                let replay_finished = replaying_before
                    && self
                        .preview_session
                        .as_ref()
                        .is_some_and(|session| !session.is_replay_playing());
                if replay_finished && let Some(expected) = self.expected_preview_hash.take() {
                    let actual = self
                        .preview_session
                        .as_ref()
                        .map_or(0, PreviewSession::state_hash);
                    if actual == expected {
                        self.preview_verification =
                            PreviewVerification::Verified { expected, actual };
                        self.set_preview_issues(Vec::new());
                        self.set_status(format!("Replay verificado: hash {actual:016x}"));
                    } else {
                        self.preview_verification =
                            PreviewVerification::Divergent { expected, actual };
                        let message = format!(
                            "Replay divergente: esperado {expected:016x}, obtenido {actual:016x}"
                        );
                        self.set_preview_issues(vec![crate::validation::Issue::error(
                            crate::validation::IssueCategory::Preview,
                            None,
                            format!("{}: {message}", self.preview_path_text),
                        )]);
                        self.set_status_level(crate::status::Level::Error, message);
                    }
                }
            }
            Err(error) => {
                self.set_status_level(crate::status::Level::Error, error.to_string());
            }
        }
    }

    /// Carga un replay soltado desde el sistema de archivos (E66).
    fn handle_dropped_preview_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        let Some(path) = crate::preview_io::preview_path_from_dropped(&dropped) else {
            return;
        };
        if self.play_state != PlayState::Stopped {
            self.set_status_level(
                crate::status::Level::Error,
                "Detén el Play antes de cargar un replay soltado",
            );
            return;
        }
        self.remember_preview_path(path.to_string_lossy().into_owned());
        match self.load_preview_replay(None) {
            Ok(message) => self.set_status(message),
            Err(error) => self.set_status_level(crate::status::Level::Error, error),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let keys = ctx.input(|input| crate::shortcuts::ShortcutKeys {
            command: input.modifiers.ctrl || input.modifiers.command,
            shift: input.modifiers.shift,
            save: input.key_pressed(egui::Key::S),
            open: input.key_pressed(egui::Key::O),
            undo: input.key_pressed(egui::Key::Z),
            redo: input.key_pressed(egui::Key::Y),
            delete: input.key_pressed(egui::Key::Delete),
            duplicate: input.key_pressed(egui::Key::D),
            copy: input.key_pressed(egui::Key::C),
            cut: input.key_pressed(egui::Key::X),
            paste: input.key_pressed(egui::Key::V),
            move_tool: input.key_pressed(egui::Key::W),
            rotate_tool: input.key_pressed(egui::Key::E),
            scale_tool: input.key_pressed(egui::Key::R),
            toggle_space: input.key_pressed(egui::Key::Q),
            toggle_play: input.key_pressed(egui::Key::Space),
            stop_play: input.key_pressed(egui::Key::Escape),
            export_preview: input.key_pressed(egui::Key::E),
            replay_preview: input.key_pressed(egui::Key::R),
            validate_preview: input.key_pressed(egui::Key::V),
        });
        let actions = crate::shortcuts::resolve(keys);

        if actions.toggle_play {
            match self.play_state {
                PlayState::Stopped => self.play(),
                _ => self.toggle_pause(),
            }
        }
        if actions.stop_play {
            self.stop_play();
        }
        // Estos atajos funcionan también durante el Play: exportar exige una
        // sesión grabando y validar no depende del estado del documento (E65).
        if actions.export_preview {
            let _ = self.export_preview_replay(None);
        }
        if actions.replay_preview {
            match self.load_preview_replay(None) {
                Ok(message) => self.set_status(message),
                Err(error) => self.set_status_level(crate::status::Level::Error, error),
            }
        }
        if actions.validate_preview {
            match self.validate_preview_replay() {
                Ok(message) => self.set_status(message),
                Err(error) => self.set_status_level(crate::status::Level::Error, error),
            }
        }
        if self.play_state != PlayState::Stopped {
            return;
        }

        if actions.save {
            self.save();
        }
        if actions.save_as {
            self.begin_save_as();
        }
        if actions.open {
            self.request_open();
        }
        if actions.undo {
            self.undo();
        }
        if actions.redo {
            self.redo();
        }
        if actions.delete {
            self.delete_selected();
        }
        if actions.duplicate {
            self.duplicate_selected();
        }
        if actions.copy {
            self.copy_selected();
        }
        if actions.cut {
            self.cut_selected();
        }
        if actions.paste {
            self.paste_clipboard();
        }
        if actions.move_tool {
            self.transform_mode = TransformMode::Move;
        }
        if actions.rotate_tool {
            self.transform_mode = TransformMode::Rotate;
        }
        if actions.scale_tool {
            self.transform_mode = TransformMode::Scale;
        }
        if actions.toggle_space {
            self.transform_space = self.transform_space.toggle();
            self.save_settings();
            self.set_status(format!("Gizmo en espacio {}", self.transform_space.label()));
        }
        if self.view_mode == ViewMode::ThreeD && (actions.rotate_tool || actions.scale_tool) {
            self.set_status("En la vista 3D, rotar y escalar se hacen desde el inspector");
        }
    }

    fn sync_inspector(&mut self) {
        let selection = self.document.selection().to_vec();
        if self.synced_selection == selection && self.synced_revision == self.revision {
            return;
        }
        self.synced_selection = selection.clone();
        self.synced_revision = self.revision;

        let Some(id) = selection.first().copied() else {
            self.name_buffer.clear();
            self.translation = [0.0; 3];
            self.rotation = [0.0, 0.0, 0.0, 1.0];
            self.rotation_degrees = [0.0; 3];
            self.scale = [1.0; 3];
            self.component_edit = None;
            return;
        };
        let Some(entity) = self
            .document
            .scene()
            .entities
            .iter()
            .find(|entity| entity.id == id)
            .cloned()
        else {
            return;
        };
        self.name_buffer = entity.name.unwrap_or_default();
        self.translation = entity.transform.translation;
        self.rotation = entity.transform.rotation;
        self.rotation_degrees = crate::helpers::degrees_from_quaternion(entity.transform.rotation);
        self.scale = entity.transform.scale;

        let active = self.component_edit.take().and_then(|edit| {
            let current = self
                .document
                .scene()
                .entities
                .iter()
                .find(|candidate| candidate.id == edit.id)?;
            let component = current.components.get(edit.index)?.clone();
            Some(ComponentEdit { component, ..edit })
        });
        self.component_edit = active;
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.draw(ui, &ctx);
    }
}

impl EditorApp {
    /// Dibuja la ventana completa. Separado de `eframe::App` para poder
    /// ejecutarlo en pruebas sin una ventana real (auditoría de UI).
    pub(crate) fn draw(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let ctx = ctx.clone();
        let dt = ctx.input(|input| input.stable_dt);
        let now_ms = (ctx.input(|input| input.time) * 1000.0) as u64;
        self.capture_play_input(&ctx);
        self.tick_play(dt);
        self.tick_timeline(dt);
        self.tick_reimport(&ctx, now_ms);
        self.tick_scripts(now_ms);
        self.handle_shortcuts(&ctx);
        self.handle_dropped_preview_files(&ctx);
        self.sync_inspector();

        egui::Panel::top("toolbar")
            .size_range(layout::TOOLBAR_HEIGHT..=layout::TOOLBAR_HEIGHT)
            .resizable(false)
            .show(ui, |ui| hierarchy::toolbar_ui(self, ui));
        let hierarchy_panel = egui::Panel::left("hierarchy")
            .size_range(layout::HIERARCHY_RANGE.0..=layout::HIERARCHY_RANGE.1)
            .default_size(self.hierarchy_width)
            .show(ui, |ui| hierarchy::hierarchy_ui(self, ui));
        let hierarchy_width = hierarchy_panel.response.rect.width();
        let assets_panel = egui::Panel::left("assets")
            .size_range(layout::ASSETS_RANGE.0..=layout::ASSETS_RANGE.1)
            .default_size(self.assets_width)
            .show(ui, |ui| assets_ui(self, ui));
        let assets_width = assets_panel.response.rect.width();
        let inspector_panel = egui::Panel::right("inspector")
            .size_range(layout::INSPECTOR_RANGE.0..=layout::INSPECTOR_RANGE.1)
            .default_size(self.inspector_width)
            .show(ui, |ui| inspector::inspector_ui(self, ui));
        let inspector_width = inspector_panel.response.rect.width();
        // El primero de los paneles inferiores queda pegado al borde de la
        // ventana; la consola se apila encima de la barra de estado.
        egui::Panel::bottom("status")
            .size_range(layout::STATUS_HEIGHT..=layout::STATUS_HEIGHT)
            .resizable(false)
            .show(ui, |ui| {
                let entities = self.document.scene().entities.len();
                if self.status.is_empty() {
                    ui.label(format!("Listo · {entities} entidad(es)"));
                } else {
                    ui.colored_label(
                        egui::Color32::LIGHT_GREEN,
                        format!("{} · {entities} entidad(es)", self.status),
                    );
                }
            });
        let console_panel = egui::Panel::bottom("console")
            .size_range(layout::CONSOLE_RANGE.0..=layout::CONSOLE_RANGE.1)
            .default_size(self.console_height)
            .show(ui, |ui| crate::status::console_ui(self, ui));
        let console_height = console_panel.response.rect.height();
        let sizes_changed = self.sync_panel_sizes(
            hierarchy_width,
            assets_width,
            inspector_width,
            console_height,
        );
        egui::CentralPanel::default().show(ui, |ui| match self.view_mode {
            ViewMode::TwoD => canvas_ui(self, ui),
            ViewMode::ThreeD => crate::view3d::view3d_ui(self, ui),
        });
        crate::dialogs::show(self, &ctx);
        crate::status::log_window(self, &ctx);
        let mut validation_open = self.show_validation;
        if validation_open {
            egui::Window::new("Validación de escena")
                .open(&mut validation_open)
                .show(&ctx, |ui| crate::validation::validation_ui(self, ui));
            self.show_validation = validation_open;
        }
        let mut history_open = self.show_history;
        if history_open {
            egui::Window::new("Historial")
                .open(&mut history_open)
                .show(&ctx, |ui| crate::history::history_ui(self, ui));
            self.show_history = history_open;
        }
        let mut timeline_open = self.show_timeline;
        if timeline_open {
            egui::Window::new("Timeline de animación")
                .open(&mut timeline_open)
                .show(&ctx, |ui| crate::timeline::timeline_ui(self, ui));
            self.show_timeline = timeline_open;
        }
        let mut environment_open = self.show_environment;
        if environment_open {
            egui::Window::new("Entorno 3D")
                .open(&mut environment_open)
                .show(&ctx, |ui| crate::environment::environment_ui(self, ui));
            self.show_environment = environment_open;
        }
        let mut ui_editor_open = self.show_ui_editor;
        if ui_editor_open {
            egui::Window::new("Editor de UI")
                .open(&mut ui_editor_open)
                .show(&ctx, |ui| crate::ui::ui_editor_ui(self, ui));
            self.show_ui_editor = ui_editor_open;
        }
        if sizes_changed || self.sync_window_flags() {
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::AssetEntry;
    use lunar_scenes::{BodyType, Scene, SceneEntity, Shape2D};

    fn scene_with_dynamic_entity() -> Scene {
        let mut entity = SceneEntity::new(1);
        entity.name = Some("Dinámica".to_owned());
        entity.transform.translation = [0.0, 3.0, 0.0];
        entity.components.push(Component::Collider2D {
            shape: Shape2D::Ball { radius: 0.5 },
            body: BodyType::Dynamic,
        });
        let mut scene = Scene::new();
        scene.entities.push(entity);
        scene
    }

    fn fresh_app() -> EditorApp {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        app.assets.entries.clear();
        app
    }

    #[test]
    fn material_assignment_is_undoable_and_written_to_sidecar() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_mat_app_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        app.assets.root = root.clone();
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();
        app.apply(EditorCommand::CreateEntity { id: 1, name: None });
        app.material_library
            .insert("m.material.json".to_owned(), Material::default());

        app.assign_material_to_selection(Some("m.material.json"));
        assert_eq!(app.material_map.get(1), Some("m.material.json"));
        let sidecar = std::fs::read_to_string(app.material_map_path()).expect("sidecar");
        assert!(sidecar.contains("1=m.material.json"), "{sidecar}");
        assert!(app.document.can_undo());
        assert_eq!(EditorCommand::MaterialEdit.label(), "Editar material");

        app.undo();
        assert_eq!(app.material_map.get(1), None);
        let sidecar = std::fs::read_to_string(app.material_map_path()).expect("sidecar");
        assert!(!sidecar.contains("1=m.material.json"), "{sidecar}");

        app.redo();
        assert_eq!(app.material_map.get(1), Some("m.material.json"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn light_edits_are_undoable_and_written_to_sidecar() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_light_app_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();
        app.apply(EditorCommand::CreateEntity { id: 1, name: None });
        let history = app.document.undo_len();

        app.commit_light(1, Some(Light::default()));
        assert_eq!(app.light_map.get(1), Some(&Light::default()));
        assert_eq!(app.document.undo_len(), history + 1);
        let sidecar = std::fs::read_to_string(app.light_map_path()).expect("sidecar");
        assert!(sidecar.contains("1=d:"), "{sidecar}");

        app.undo();
        assert_eq!(app.light_map.get(1), None);
        let sidecar = std::fs::read_to_string(app.light_map_path()).expect("sidecar");
        assert!(!sidecar.contains("1="), "{sidecar}");

        app.redo();
        assert_eq!(app.light_map.get(1), Some(&Light::default()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ui_edits_are_undoable_and_written_to_sidecar() {
        use crate::ui::{UiDocument, UiKind};

        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_ui_app_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let _ = std::fs::remove_file(root.join(crate::ui::MAP_FILE));
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();
        app.ui_document = UiDocument::default();
        app.ui_undo.clear();
        app.ui_redo.clear();
        app.ui_map_stamp = 0;
        let history = app.document.undo_len();

        let mut next = app.ui_document.clone();
        next.add(UiKind::Text);
        app.commit_ui(next);
        assert_eq!(app.ui_document.widgets.len(), 1);
        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(EditorCommand::UiEdit.label(), "Editar UI");
        let sidecar = std::fs::read_to_string(app.ui_map_path()).expect("sidecar");
        assert!(sidecar.starts_with("canvas="), "{sidecar}");
        assert!(sidecar.contains("=text;"), "{sidecar}");

        app.undo();
        assert!(app.ui_document.widgets.is_empty());
        let sidecar = std::fs::read_to_string(app.ui_map_path()).expect("sidecar");
        assert!(!sidecar.contains("=text;"), "{sidecar}");

        app.redo();
        assert_eq!(app.ui_document.widgets.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn light_template_creates_a_default_light() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_light_tpl_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();

        app.create_from_template(EntityTemplate::Light3D);

        assert_eq!(app.document.scene().entities.len(), 1);
        assert_eq!(
            app.document.scene().entities[0].name.as_deref(),
            Some("Luz 3D 1")
        );
        assert!(app.light_map.get(1).is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn primitive_templates_create_positioned_boxes() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_primitive_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();

        app.create_from_template(EntityTemplate::Cube);
        app.create_from_template(EntityTemplate::Plane);

        let entities = &app.document.scene().entities;
        assert_eq!(entities.len(), 2);
        assert_eq!(entities[0].name.as_deref(), Some("Cubo 1"));
        assert_eq!(entities[0].transform.translation, [0.0, 0.5, 0.0]);
        assert!(!crate::view3d::is_marker(&entities[0]));
        assert_eq!(entities[1].name.as_deref(), Some("Plano 2"));
        assert_eq!(entities[1].transform.scale, [8.0, 0.1, 8.0]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn environment_edit_is_one_undo_step_and_persists() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_env_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(&root);
        app.path = root.join("scene.json");
        app.document = EditorDocument::new();
        let history = app.document.undo_len();
        let original = app.environment;

        let mut changed = original;
        changed.mode = crate::environment::SkyMode::Gradient;
        changed.fog = true;
        app.commit_environment(changed);

        assert_eq!(app.environment, changed);
        assert_eq!(app.document.undo_len(), history + 1);
        let text = std::fs::read_to_string(app.environment_path()).expect("sidecar");
        let persisted = crate::environment::Environment::decode(&text);
        assert_eq!(persisted.mode, changed.mode);
        assert_eq!(persisted.fog, changed.fog);
        app.undo();
        assert_eq!(app.environment, original);
        let restored = crate::environment::load(&root);
        assert_eq!(restored.mode, original.mode);
        assert_eq!(restored.fog, original.fog);
        app.redo();
        assert_eq!(app.environment, changed);
        let persisted = crate::environment::load(&root);
        assert_eq!(persisted.mode, changed.mode);
        assert_eq!(persisted.fog, changed.fog);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn creating_a_material_writes_json_and_guid() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let root = std::env::temp_dir().join(format!("lunar_mat_create_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        app.assets.root = root.clone();
        app.assets.entries.clear();
        app.path = root.join("scene.json");
        app.material_name_buffer = "Ladrillo rojo".to_owned();

        app.create_material(&ctx);

        let path = "Ladrillo_rojo.material.json";
        assert!(root.join(path).exists());
        let text = std::fs::read_to_string(root.join(path)).expect("material json");
        assert_eq!(
            crate::materials::Material::decode(&text).name,
            "Ladrillo_rojo"
        );
        assert!(root.join(format!("{path}.meta")).exists());
        assert_eq!(app.selected_asset.as_deref(), Some(path));
        assert!(app.material_library.get(path).is_some());

        app.undo();
        assert!(
            !root.join(path).exists(),
            "el undo retira el fichero creado"
        );
        assert!(
            !root.join(format!("{path}.meta")).exists(),
            "el undo retira también el GUID huérfano"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_move_tool_is_active_on_startup() {
        let app = fresh_app();
        assert_eq!(app.transform_mode, TransformMode::Move);
    }

    #[test]
    fn templates_create_entities_through_apply() {
        let mut app = fresh_app();
        app.assets.entries.push(AssetEntry {
            path: "images/hero.png".to_owned(),
            kind: AssetKind::Image,
        });
        app.create_from_template(EntityTemplate::Empty);
        app.create_from_template(EntityTemplate::Sprite);
        app.create_from_template(EntityTemplate::Collider2D);
        app.create_from_template(EntityTemplate::Camera2D);
        let entities = &app.document.scene().entities;
        assert_eq!(entities.len(), 4);
        assert_eq!(entities[0].name.as_deref(), Some("Entidad 1"));
        assert!(
            matches!(entities[1].components.first(), Some(Component::Image { asset }) if asset == "images/hero.png")
        );
        assert!(matches!(
            entities[2].components.first(),
            Some(Component::Collider2D { .. })
        ));
        assert_eq!(entities[3].name.as_deref(), Some("Cámara 2D 4"));
        assert!(entities[3].components.is_empty());
        assert!(app.document.can_undo());
    }

    #[test]
    fn asset_templates_fail_without_mutating_the_scene() {
        let mut app = fresh_app();
        app.create_from_template(EntityTemplate::Audio);
        assert!(app.document.scene().entities.is_empty());
        assert!(app.status.starts_with("No hay asset"));
        assert!(!app.document.can_undo());
    }

    #[test]
    fn play_previews_motion_and_stop_restores_the_scene() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::from_scene(scene_with_dynamic_entity()).unwrap();
        app.play();
        assert_eq!(app.play_state, PlayState::Playing);
        assert_eq!(app.preview_session().unwrap().body_count(), 1);

        app.tick_play(0.1);
        let moved = app.preview[&1].translation[1];
        assert!(moved < 3.0);
        assert!(
            moved < 2.99,
            "la caída debe acumularse, no ser de un solo paso"
        );
        assert_eq!(
            app.document.scene().entities[0].transform.translation[1],
            3.0
        );

        app.toggle_pause();
        let frozen = app.preview[&1].translation[1];
        app.tick_play(0.1);
        assert_eq!(app.preview[&1].translation[1], frozen);
        app.toggle_pause();
        app.tick_play(0.1);
        assert!(app.preview[&1].translation[1] < frozen);

        app.stop_play();
        assert_eq!(app.play_state, PlayState::Stopped);
        assert!(app.preview.is_empty());
        assert!(app.preview_session().is_none());
        assert_eq!(
            app.document.scene().entities[0].transform.translation[1],
            3.0
        );
        assert!(!app.document.is_dirty());
    }

    #[test]
    fn presentation_preferences_are_included_in_saved_settings() {
        let mut app = fresh_app();
        app.shading_mode = crate::view3d::ShadingMode::Lit;
        app.asset_view = AssetView::Grid;

        let restored = crate::settings::decode(&crate::settings::encode(&app.editor_settings()));

        assert_eq!(restored.shading_mode, crate::view3d::ShadingMode::Lit);
        assert_eq!(restored.asset_view, AssetView::Grid);
    }

    #[test]
    fn the_animation_timeline_advances_without_touching_the_scene() {
        use lunar_scenes::{AnimationClip, SpriteMeta};

        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Sprite {
            asset: "hero.png".to_owned(),
            meta: SpriteMeta {
                frame_width: 16,
                frame_height: 16,
                columns: 2,
                rows: 1,
                fps: 4.0,
                looping: true,
            },
            animations: vec![AnimationClip {
                name: "caminar".to_owned(),
                frames: vec![0, 1],
                fps: 4.0,
                looping: true,
            }],
        });
        let mut scene = Scene::new();
        scene.entities.push(entity);
        let mut app = fresh_app();
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.select_clicked(1, false, false);
        app.timeline_state.playing = true;
        app.tick_timeline(0.25);
        assert_eq!(app.timeline_state.elapsed, 0.25);
        let clip = match &app.document.scene().entities[0].components[0] {
            Component::Sprite { animations, .. } => animations[0].clone(),
            _ => panic!("se esperaba un sprite"),
        };
        assert_eq!(
            crate::timeline::frame_at(&clip, app.timeline_state.elapsed),
            1
        );
        assert!(!app.document.is_dirty());
    }

    #[test]
    fn play_does_not_snap_entities_upward() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let mut scene = scene_with_dynamic_entity();
        scene.entities[0].transform.translation[1] = -3.0;
        let mut ground = SceneEntity::new(2);
        ground.transform.translation = [0.0, -5.0, 0.0];
        ground.components.push(Component::Collider2D {
            shape: Shape2D::Ball { radius: 0.5 },
            body: BodyType::Fixed,
        });
        scene.entities.push(ground);
        app.document = EditorDocument::from_scene(scene).unwrap();
        app.play();
        app.tick_play(0.1);
        let y = app.preview[&1].translation[1];
        assert!(
            y < -3.0,
            "la entidad debe caer hacia abajo, no saltar a 0 ({y})"
        );
        app.stop_play();
    }

    #[test]
    fn importing_a_replay_reproduces_the_header_hash_without_touching_the_scene() {
        let ctx = Context::default();
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar-e61-replay-{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let frames: Vec<_> = (1..=3)
            .map(|n| PreviewInput::default().frame(n * 16_666_667))
            .collect();
        let mut expected = PreviewSession::start(&Scene::new());
        assert_eq!(expected.load_frames(&frames), Ok(frames.len()));
        assert!(expected.start_replay());
        for _ in 0..frames.len() {
            expected
                .step(PreviewInput::default().frame(u64::MAX))
                .expect("paso de referencia");
        }
        let hash = expected.state_hash();
        let replay_path = root.join("demo.scene.preview.txt");
        std::fs::write(&replay_path, crate::preview_io::encode(&frames, hash)).expect("replay");

        let mut app = EditorApp::new(Some(root.join("demo.scene.json")), &ctx);
        let scene_before = app.document.scene().clone();
        let undo_before = app.document.can_undo();
        app.preview_path_text = replay_path.to_string_lossy().into_owned();
        app.import_preview_replay();

        assert_eq!(app.play_state, PlayState::Playing);
        assert!(app.preview_session().expect("sesión").is_replay_playing());
        assert_eq!(app.preview_verification, PreviewVerification::Pending);
        for _ in 0..frames.len() {
            app.tick_play(16_666_667.0 / 1_000_000_000.0);
        }
        assert!(!app.preview_session().expect("sesión").is_replay_playing());
        assert_eq!(app.preview_session().expect("sesión").state_hash(), hash);
        assert!(app.status.contains("Replay verificado"), "{}", app.status);
        assert_eq!(
            app.preview_verification,
            PreviewVerification::Verified {
                expected: hash,
                actual: hash
            }
        );
        app.stop_play();
        assert_eq!(app.preview_verification, PreviewVerification::Pending);
        assert_eq!(app.document.scene(), &scene_before);
        assert_eq!(app.document.can_undo(), undo_before);
        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn changing_scene_discards_the_preview_session_and_its_issues() {
        let ctx = Context::default();
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar-e64-{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let first = root.join("primera.scene.json");
        let second = root.join("segunda.scene.json");
        let mut app = EditorApp::new(Some(first.clone()), &ctx);
        app.console_save(Some(&first.to_string_lossy())).unwrap();
        let mut other = EditorApp::new(Some(second.clone()), &ctx);
        other.console_save(Some(&second.to_string_lossy())).unwrap();

        app.play();
        app.tick_play(16_666_667.0 / 1_000_000_000.0);
        // Simula datos residuales de un replay ya detenido: la consola exige
        // el Play parado antes de abrir otra escena.
        app.play_state = PlayState::Stopped;
        app.expected_preview_hash = Some(0x1234_5678);
        app.set_preview_issues(vec![crate::validation::Issue::error(
            crate::validation::IssueCategory::Preview,
            None,
            "fallo del replay anterior".to_owned(),
        )]);
        app.preview_path_text = "replay anterior.txt".to_owned();
        assert!(app.preview_session().is_some());
        assert!(
            app.validation_issues
                .iter()
                .any(|issue| issue.message.contains("fallo del replay anterior"))
        );

        app.console_load(&second.to_string_lossy()).unwrap();

        assert_eq!(app.play_state, PlayState::Stopped);
        assert!(app.preview_session().is_none());
        assert!(app.expected_preview_hash.is_none());
        assert!(app.preview.is_empty());
        assert!(app.preview_issues.is_empty());
        assert!(
            !app.validation_issues
                .iter()
                .any(|issue| issue.category == crate::validation::IssueCategory::Preview)
        );
        assert_eq!(
            app.preview_path_text,
            crate::preview_io::import_path(&second)
                .to_string_lossy()
                .into_owned()
        );

        app.new_document();
        assert_eq!(app.path, PathBuf::from("scene.json"));
        assert!(app.preview_session().is_none());
        assert!(app.preview_issues.is_empty());
        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn dropping_a_replay_loads_it_without_touching_the_scene() {
        use std::sync::Arc;

        #[derive(Debug)]
        struct Dropped(PathBuf);
        impl egui::DroppedFile for Dropped {
            fn path(&self) -> &Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                std::fs::read(&self.0).map_err(|error| error.to_string())
            }
        }

        let ctx = Context::default();
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar-e66-{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let frames: Vec<_> = (1..=2)
            .map(|n| PreviewInput::default().frame(n * 16_666_667))
            .collect();
        let mut expected = PreviewSession::start(&Scene::new());
        assert_eq!(expected.load_frames(&frames), Ok(frames.len()));
        assert!(expected.start_replay());
        for _ in 0..frames.len() {
            expected
                .step(PreviewInput::default().frame(u64::MAX))
                .expect("paso de referencia");
        }
        let replay = root.join("demo.scene.preview.txt");
        std::fs::write(
            &replay,
            crate::preview_io::encode(&frames, expected.state_hash()),
        )
        .expect("replay");

        let mut app = EditorApp::new(Some(root.join("demo.scene.json")), &ctx);
        let scene_before = app.document.scene().clone();
        let input = egui::RawInput {
            dropped_files: vec![
                Arc::new(Dropped(root.join("sprite.png"))),
                Arc::new(Dropped(replay.clone())),
            ],
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |ctx| app.handle_dropped_preview_files(ctx));
        output.textures_delta.clear();

        assert_eq!(app.play_state, PlayState::Playing);
        assert!(app.preview_session().expect("sesión").is_replay_playing());
        assert_eq!(app.preview_path_text, replay.to_string_lossy().into_owned());
        assert_eq!(app.document.scene(), &scene_before);

        let input = egui::RawInput {
            dropped_files: vec![Arc::new(Dropped(replay.clone()))],
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |ctx| app.handle_dropped_preview_files(ctx));
        output.textures_delta.clear();
        assert!(app.status.contains("Detén el Play"), "{}", app.status);
        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn editing_is_blocked_while_playing() {
        let mut app = fresh_app();
        app.play();
        app.apply(EditorCommand::CreateEntity { id: 99, name: None });
        assert!(app.document.scene().entities.is_empty());
        assert!(app.status.contains("Detén"));
        app.stop_play();
    }

    #[test]
    fn full_flow_create_select_edit_save_play_and_undo() {
        let ctx = Context::default();
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("lunar-e6-flow-{unique}.scene.json"));
        let mut app = EditorApp::new(Some(path.clone()), &ctx);

        // Crear desde plantilla: la entidad queda seleccionada.
        app.create_from_template(EntityTemplate::Empty);
        let id = app.document.scene().entities[0].id;
        assert_eq!(app.document.selection(), &[id]);

        // Editar por los mismos comandos que usan inspector y gizmos.
        app.apply(EditorCommand::RenameEntity {
            id,
            name: Some("Nave".to_owned()),
        });
        app.apply(EditorCommand::SetTransform {
            id,
            transform: Transform {
                translation: [2.0, 4.0, 0.0],
                ..Transform::default()
            },
        });
        app.apply(EditorCommand::AddComponent {
            id,
            component: Component::Collider2D {
                shape: Shape2D::Ball { radius: 0.5 },
                body: BodyType::Dynamic,
            },
        });
        assert!(app.document.is_dirty());
        let history = app.document.undo_len();
        assert_eq!(history, 4);

        // Guardar y volver a leer desde disco.
        assert!(app.save());
        assert!(!app.document.is_dirty());
        assert!(path.exists());
        let saved = EditorDocument::load_from_path(&path).unwrap();
        assert_eq!(saved.scene().entities[0].name.as_deref(), Some("Nave"));
        assert_eq!(
            saved.scene().entities[0].transform.translation,
            [2.0, 4.0, 0.0]
        );

        // Play: la escena no se toca, guardar queda bloqueado, el historial
        // sobrevive al ciclo y la vista previa se descarta al detener.
        app.play();
        app.tick_play(0.1);
        assert!(app.preview[&id].translation[1] < 4.0);
        assert_eq!(
            app.document.scene().entities[0].transform.translation[1],
            4.0
        );
        assert!(!app.save());
        assert!(app.status.contains("Detén"));
        app.stop_play();
        assert!(app.preview.is_empty());
        assert_eq!(app.document.undo_len(), history);

        // Deshacer y rehacer siguen actuando sobre la escena real.
        app.undo();
        assert!(app.document.scene().entities[0].components.is_empty());
        app.redo();
        assert_eq!(app.document.scene().entities[0].components.len(), 1);
        assert_eq!(app.document.undo_len(), history);

        let messages: Vec<&str> = app
            .status_log
            .iter()
            .map(|entry| entry.message.as_str())
            .collect();
        assert!(messages.iter().any(|message| message.contains("Creada")));
        assert!(messages.iter().any(|message| message.contains("Guardada")));
        assert!(messages.iter().any(|message| message.contains("Play:")));
        assert!(messages.iter().any(|message| message.contains("detenido")));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn toolbar_actions_stay_locked_during_play() {
        let mut app = fresh_app();
        app.play();
        app.request_new();
        app.request_open();
        app.begin_save_as();
        app.duplicate_selected();
        app.copy_selected();
        app.cut_selected();
        app.paste_clipboard();
        app.delete_selected();
        assert!(app.pending_action.is_none());
        assert!(!app.save_as_open);
        assert!(!app.has_clipboard());
        assert!(app.document.scene().entities.is_empty());
        assert!(app.status.contains("Detén"));
        app.stop_play();
    }

    #[test]
    fn tool_keys_switch_the_active_mode() {
        let ctx = Context::default();
        let mut app = fresh_app();
        for (key, expected) in [
            (egui::Key::E, TransformMode::Rotate),
            (egui::Key::R, TransformMode::Scale),
            (egui::Key::W, TransformMode::Move),
        ] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let mut output = ctx.run_pass(input, |ctx| app.handle_shortcuts(ctx));
            output.textures_delta.clear();
            assert_eq!(app.transform_mode, expected);
        }
    }

    fn app_with_entities(count: u64) -> EditorApp {
        let mut app = fresh_app();
        for id in 1..=count {
            app.document
                .apply(EditorCommand::CreateEntity {
                    id,
                    name: Some(format!("E{id}")),
                })
                .expect("create entity");
        }
        app
    }

    #[test]
    fn ctrl_click_toggles_selection_without_losing_other_entities() {
        let mut app = app_with_entities(4);
        app.select_clicked(1, false, false);
        assert_eq!(app.document.selection(), &[1]);
        app.select_clicked(3, true, false);
        assert_eq!(app.document.selection(), &[1, 3]);
        app.select_clicked(1, true, false);
        assert_eq!(app.document.selection(), &[3]);
        app.select_clicked(404, true, false);
        assert_eq!(app.document.selection(), &[3]);
    }

    #[test]
    fn shift_click_extends_the_range_from_the_last_anchor() {
        let mut app = app_with_entities(5);
        app.select_clicked(2, false, false);
        app.select_clicked(5, true, true);
        assert_eq!(app.document.selection(), &[2, 3, 4, 5]);
        // El ancla no cambia con Shift: seguir ampliando o recortar el rango
        // parte siempre de la misma entidad.
        app.select_clicked(4, true, true);
        assert_eq!(app.document.selection(), &[2, 3, 4, 5]);
        app.select_clicked(1, false, false);
        app.select_clicked(3, true, true);
        assert_eq!(app.document.selection(), &[1, 2, 3]);
    }

    #[test]
    fn shift_click_follows_hierarchy_order_not_scene_order() {
        let mut app = fresh_app();
        for id in [1, 3, 2] {
            app.document
                .apply(EditorCommand::CreateEntity {
                    id,
                    name: Some(format!("E{id}")),
                })
                .expect("create entity");
        }
        app.document
            .apply(EditorCommand::SetParent {
                id: 3,
                parent: Some(1),
            })
            .expect("set parent");
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, true);
        assert_eq!(app.document.selection(), &[1, 3, 2]);
    }

    #[test]
    fn clearing_selection_resets_the_range_anchor() {
        let mut app = app_with_entities(5);
        app.select_clicked(2, false, false);
        app.clear_selection();
        assert!(app.document.selection().is_empty());
        app.select_clicked(5, true, true);
        assert_eq!(app.document.selection(), &[5]);
    }

    #[test]
    fn history_jumps_repeat_normal_undo_and_redo_steps() {
        let mut app = fresh_app();
        app.apply(EditorCommand::CreateEntity { id: 1, name: None });
        app.apply_script_binding(
            1,
            Some(crate::scripts::Binding::new(
                crate::scripts::Behavior::Patrol,
            )),
        );
        let history = app.document.undo_len();
        assert_eq!(history, app.script_undo.len());
        assert!(app.script_map.get(1).is_some());

        app.undo_to(history - 1);

        assert_eq!(app.document.undo_len(), history - 1);
        assert_eq!(app.script_undo.len(), history - 1);
        assert!(app.script_map.get(1).is_none());

        app.redo_to(0);

        assert_eq!(app.document.undo_len(), history);
        assert_eq!(app.script_undo.len(), history);
        assert!(app.script_map.get(1).is_some());
    }

    #[test]
    fn deleting_a_multi_selection_is_a_single_undo_step() {
        let mut app = app_with_entities(3);
        app.select_clicked(1, false, false);
        app.select_clicked(3, true, false);
        let history = app.document.undo_len();

        app.delete_selected();

        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(app.document.scene().entities.len(), 1);
        assert_eq!(app.document.scene().entities[0].id, 2);
        assert!(app.document.selection().is_empty());
        app.document.undo();
        assert_eq!(app.document.scene().entities.len(), 3);
    }

    #[test]
    fn hierarchy_and_canvas_read_the_same_selection() {
        let ctx = Context::default();
        let mut app = app_with_entities(3);
        app.select_clicked(1, false, false);
        app.select_clicked(3, true, false);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |ctx| {
            egui::Window::new("Paneles").show(ctx, |ui| {
                crate::hierarchy::hierarchy_ui(&mut app, ui);
                crate::canvas::canvas_ui(&mut app, ui);
            });
        });
        output.textures_delta.clear();
        assert_eq!(app.document.selection(), &[1, 3]);
    }

    #[test]
    fn duplicating_a_multi_selection_is_one_undo_step() {
        let mut app = app_with_entities(3);
        app.select_clicked(1, false, false);
        app.select_clicked(3, true, false);
        let history = app.document.undo_len();

        app.duplicate_selected();

        assert_eq!(app.document.undo_len(), history + 1);
        let entities = &app.document.scene().entities;
        assert_eq!(entities.len(), 5);
        assert_eq!(entities[3].id, 4);
        assert_eq!(entities[3].name.as_deref(), Some("E1 copia"));
        assert_eq!(entities[4].id, 5);
        assert_eq!(entities[4].name.as_deref(), Some("E3 copia"));
        assert_eq!(app.document.selection(), &[4, 5]);
        app.document.undo();
        assert_eq!(app.document.scene().entities.len(), 3);
    }

    #[test]
    fn copying_a_group_keeps_internal_parents_and_drops_external_ones() {
        let mut app = app_with_entities(3);
        for (child, parent) in [(2, 1), (3, 2)] {
            app.document
                .apply(EditorCommand::SetParent {
                    id: child,
                    parent: Some(parent),
                })
                .expect("parent");
        }
        app.select_clicked(2, false, false);
        app.select_clicked(3, true, false);
        let history = app.document.undo_len();
        let dirty = app.document.is_dirty();

        app.copy_selected();

        assert_eq!(app.clipboard.len(), 2);
        assert_eq!(app.clipboard[0].id, 2);
        assert_eq!(app.clipboard[0].parent, None);
        assert_eq!(app.clipboard[1].id, 3);
        assert_eq!(app.clipboard[1].parent, Some(2));
        assert_eq!(app.document.undo_len(), history);
        assert_eq!(app.document.is_dirty(), dirty);
        assert!(app.has_clipboard());
    }

    #[test]
    fn cutting_removes_a_group_in_one_step_and_keeps_the_clipboard() {
        let mut app = app_with_entities(3);
        app.select_clicked(1, false, false);
        app.select_clicked(3, true, false);
        let history = app.document.undo_len();

        app.cut_selected();

        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(app.document.scene().entities.len(), 1);
        assert_eq!(app.document.scene().entities[0].id, 2);
        assert_eq!(app.clipboard.len(), 2);
        assert!(app.document.selection().is_empty());
        assert!(app.status.contains("Cortadas"));
        app.document.undo();
        assert_eq!(app.document.scene().entities.len(), 3);
        assert_eq!(app.clipboard.len(), 2);
    }

    #[test]
    fn pasting_uses_fresh_ids_and_one_undo_step() {
        let mut app = app_with_entities(2);
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, false);
        app.copy_selected();
        let history = app.document.undo_len();

        app.paste_clipboard();

        let ids: Vec<u64> = app
            .document
            .scene()
            .entities
            .iter()
            .map(|entity| entity.id)
            .collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert_eq!(app.document.selection(), &[3, 4]);
        assert_eq!(app.document.undo_len(), history + 1);
        assert!(app.status.contains("Pegadas"));

        app.document.undo();
        assert_eq!(app.document.scene().entities.len(), 2);
        app.document.redo();
        assert_eq!(app.document.scene().entities.len(), 4);
    }

    #[test]
    fn pasting_twice_never_reuses_ids() {
        let mut app = app_with_entities(1);
        app.select_clicked(1, false, false);
        app.copy_selected();
        app.paste_clipboard();
        app.paste_clipboard();
        let ids: Vec<u64> = app
            .document
            .scene()
            .entities
            .iter()
            .map(|entity| entity.id)
            .collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn the_clipboard_survives_a_new_scene() {
        let mut app = app_with_entities(2);
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, false);
        app.copy_selected();
        app.new_document();
        assert!(app.document.scene().entities.is_empty());
        assert!(app.has_clipboard());
        app.paste_clipboard();
        assert_eq!(app.document.scene().entities.len(), 2);
    }

    #[test]
    fn copy_cut_and_paste_are_locked_during_play() {
        let mut app = app_with_entities(2);
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, false);
        app.copy_selected();
        let clipboard = app.clipboard.clone();
        app.play();
        app.copy_selected();
        app.cut_selected();
        app.paste_clipboard();
        assert_eq!(app.clipboard, clipboard);
        assert_eq!(app.document.scene().entities.len(), 2);
        assert!(app.status.contains("Detén"));
        app.stop_play();
    }

    #[test]
    fn ctrl_c_x_v_drive_the_clipboard_actions() {
        let ctx = Context::default();
        let mut app = app_with_entities(2);
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, false);
        let history = app.document.undo_len();
        for (key, expected_history) in [
            (egui::Key::C, history),
            (egui::Key::X, history + 1),
            (egui::Key::V, history + 2),
        ] {
            let input = egui::RawInput {
                events: vec![
                    egui::Event::ModifiersChanged(egui::Modifiers::CTRL),
                    egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::CTRL,
                    },
                ],
                ..Default::default()
            };
            let mut output = ctx.run_pass(input, |ctx| app.handle_shortcuts(ctx));
            output.textures_delta.clear();
            assert_eq!(app.document.undo_len(), expected_history, "tecla {key:?}");
        }
        assert_eq!(app.document.scene().entities.len(), 2);
        assert_eq!(app.clipboard.len(), 2);
    }

    fn app_with_prefab() -> EditorApp {
        let mut app = fresh_app();
        app.document
            .apply(EditorCommand::CreateEntity {
                id: 1,
                name: Some("Escena".to_owned()),
            })
            .expect("create entity");
        app.document
            .apply(EditorCommand::SavePrefab {
                name: "base".to_owned(),
                entities: vec![SceneEntity::new(2)],
            })
            .expect("save prefab");
        app
    }

    #[test]
    fn saving_a_prefab_from_the_selection_uses_one_undo_step() {
        let mut app = app_with_entities(2);
        app.select_clicked(1, false, false);
        app.select_clicked(2, true, false);
        app.prefab_name_buffer = "  enemigo  ".to_owned();
        let history = app.document.undo_len();

        app.save_prefab(&app.prefab_name_buffer.clone());

        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(app.document.scene().prefabs.len(), 1);
        assert_eq!(app.document.scene().prefabs[0].name, "enemigo");
        assert_eq!(app.document.scene().prefabs[0].entities.len(), 2);
        assert!(app.prefab_name_buffer.is_empty());
        assert!(app.status.contains("Guardada plantilla"));

        app.document.undo();
        assert!(app.document.scene().prefabs.is_empty());
        app.document.redo();
        assert_eq!(app.document.scene().prefabs.len(), 1);
    }

    #[test]
    fn saving_a_prefab_needs_a_name_and_a_selection() {
        let mut app = app_with_entities(1);
        app.save_prefab("   ");
        assert!(app.status.contains("nombre"));
        assert!(app.document.scene().prefabs.is_empty());

        app.document.select(&[]);
        app.save_prefab("sin_seleccion");
        assert!(app.status.contains("Selecciona"));
        assert!(app.document.scene().prefabs.is_empty());
    }

    #[test]
    fn instantiating_a_prefab_uses_fresh_ids_and_one_undo_step() {
        let mut app = app_with_prefab();
        app.prefab_instance_count = 2;
        let history = app.document.undo_len();

        app.instantiate_prefab("base");

        let ids: Vec<u64> = app
            .document
            .scene()
            .entities
            .iter()
            .map(|entity| entity.id)
            .collect();
        assert_eq!(ids, vec![1, 2, 3]);
        assert_eq!(app.document.selection(), &[2, 3]);
        assert_eq!(app.document.undo_len(), history + 1);
        assert!(app.status.contains("Instanciada"));
        app.document.undo();
        assert_eq!(app.document.scene().entities.len(), 1);
        app.document.redo();
        assert_eq!(app.document.scene().entities.len(), 3);
    }

    #[test]
    fn updating_then_applying_a_prefab_keeps_each_instance_in_place() {
        let mut app = app_with_prefab();
        app.prefab_instance_count = 2;
        app.instantiate_prefab("base");
        let rotated = Transform {
            rotation: [0.0, 0.707, 0.0, 0.707],
            ..Transform::default()
        };
        app.document
            .apply(EditorCommand::SetTransform {
                id: 2,
                transform: rotated,
            })
            .expect("rotate instance");
        app.document.select(&[2]);

        app.update_prefab("base");

        assert_eq!(
            app.document.scene().prefabs[0].entities[0].transform,
            rotated
        );
        assert!(app.status.contains("Actualizada plantilla"));

        let before_apply = app.document.scene().clone();
        let history = app.document.undo_len();
        app.apply_prefab("base");

        assert_eq!(app.document.undo_len(), history + 1);
        assert!(app.status.contains("Actualizadas"));
        for id in [2, 3] {
            let entity = app
                .document
                .scene()
                .entities
                .iter()
                .find(|entity| entity.id == id)
                .expect("instance");
            assert_eq!(entity.transform.rotation, rotated.rotation);
        }
        let translations: Vec<[f32; 3]> = app
            .document
            .scene()
            .entities
            .iter()
            .filter(|entity| entity.id != 1)
            .map(|entity| entity.transform.translation)
            .collect();
        assert_eq!(translations, vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
        assert!(app.document.undo());
        assert_eq!(app.document.scene(), &before_apply);
    }

    #[test]
    fn an_unknown_prefab_cannot_be_instantiated() {
        let mut app = app_with_prefab();
        let history = app.document.undo_len();
        app.instantiate_prefab("inexistente");
        assert_eq!(app.document.undo_len(), history);
        assert_eq!(app.document.scene().entities.len(), 1);
        assert!(app.status.contains("no encontrada"));
    }

    #[test]
    fn deleting_a_prefab_keeps_instances_and_is_undoable() {
        let mut app = app_with_prefab();
        app.instantiate_prefab("base");
        let history = app.document.undo_len();

        app.delete_prefab("base");

        assert!(app.document.scene().prefabs.is_empty());
        assert_eq!(app.document.scene().entities.len(), 2);
        assert!(
            app.document.scene().entities[1]
                .components
                .iter()
                .all(|component| !matches!(component, Component::PrefabRef { .. }))
        );
        assert_eq!(app.document.undo_len(), history + 1);
        assert!(app.status.contains("referencia(s)"));

        app.document.undo();
        assert_eq!(app.document.scene().prefabs.len(), 1);
        assert!(
            app.document.scene().entities[1]
                .components
                .iter()
                .any(|component| matches!(component, Component::PrefabRef { .. }))
        );
    }

    #[test]
    fn prefab_actions_are_locked_during_play() {
        let mut app = app_with_prefab();
        app.select_clicked(1, false, false);
        app.play();
        let history = app.document.undo_len();

        app.save_prefab("bloqueada");
        app.instantiate_prefab("base");
        app.apply_prefab("base");
        app.update_prefab("base");
        app.delete_prefab("base");

        assert_eq!(app.document.undo_len(), history);
        assert!(app.document.scene().prefabs.len() == 1);
        assert_eq!(app.document.scene().entities.len(), 1);
        assert!(app.status.contains("Detén"));
        app.stop_play();
    }

    fn temp_guid_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "lunar_e16_{label}_{}_{}",
            std::process::id(),
            crate::guids::fresh_seed()
        ));
        let _ = std::fs::create_dir_all(&root);
        root
    }

    #[test]
    fn reloading_guids_rewrites_moved_asset_paths_in_one_undo_step() {
        let ctx = Context::default();
        let root = temp_guid_root("move");
        let _ = std::fs::write(root.join("jump.wav"), b"wav");
        let mut app = fresh_app();
        app.assets = AssetLibrary::new(root.clone());
        app.assets.reload(&ctx);
        app.rebuild_guids();

        let guid = app
            .guid_index
            .guid_for("jump.wav")
            .expect("guid for jump.wav")
            .to_owned();
        assert!(crate::guids::is_guid(&guid));
        assert_eq!(
            crate::guids::parse_meta(&std::fs::read_to_string(root.join("jump.wav.meta")).unwrap()),
            Some(guid.clone())
        );
        app.document
            .apply(EditorCommand::CreateEntity { id: 1, name: None })
            .expect("create entity");
        app.document
            .apply(EditorCommand::AddComponent {
                id: 1,
                component: Component::Audio {
                    asset: "jump.wav".to_owned(),
                    volume: 0.5,
                    autoplay: false,
                },
            })
            .expect("add audio");
        let history = app.document.undo_len();

        std::fs::rename(root.join("jump.wav"), root.join("moved.wav")).unwrap();
        std::fs::rename(root.join("jump.wav.meta"), root.join("moved.wav.meta")).unwrap();
        app.assets.reload(&ctx);
        app.rebuild_guids();
        let (rewritten, broken) = app.rewrite_asset_paths();

        assert_eq!(rewritten, 1);
        assert!(broken.is_empty());
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("moved.wav")
        );
        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(
            crate::guids::parse_meta(
                &std::fs::read_to_string(root.join("moved.wav.meta")).unwrap()
            ),
            Some(guid.clone())
        );
        assert!(
            std::fs::read_to_string(root.join(crate::guids::INDEX_FILE))
                .unwrap()
                .contains(&format!("{guid}=moved.wav"))
        );
        app.document.undo();
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("jump.wav")
        );
        app.document.redo();
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("moved.wav")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_asset_paths_are_reported_without_being_rewritten() {
        let ctx = Context::default();
        let root = temp_guid_root("broken");
        let _ = std::fs::write(root.join("jump.wav"), b"wav");
        let mut app = fresh_app();
        app.assets = AssetLibrary::new(root.clone());
        app.assets.reload(&ctx);
        app.rebuild_guids();
        app.document
            .apply(EditorCommand::CreateEntity { id: 1, name: None })
            .expect("create entity");
        app.document
            .apply(EditorCommand::AddComponent {
                id: 1,
                component: Component::Image {
                    asset: "perdido.png".to_owned(),
                },
            })
            .expect("add broken image");
        let history = app.document.undo_len();

        let (rewritten, broken) = app.rewrite_asset_paths();

        assert_eq!(rewritten, 0);
        assert_eq!(broken, ["perdido.png".to_owned()]);
        assert_eq!(app.document.undo_len(), history);
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("perdido.png")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reimport_watcher_reports_a_missing_asset_in_the_console() {
        let ctx = Context::default();
        let root = temp_guid_root("reimport");
        let file = root.join("jump.wav");
        let _ = std::fs::write(&file, b"wav");
        let mut app = fresh_app();
        app.assets = AssetLibrary::new(root.clone());
        app.assets.reload(&ctx);
        app.rebuild_guids();
        let samples = crate::import_options::sample(&app.assets.root, &app.assets.entries);
        let _ = app.reimport.poll(&samples, 0, 0);

        std::fs::remove_file(&file).unwrap();
        app.tick_reimport(&ctx, 0);

        assert!(app.status.contains("desaparecido(s)"), "{}", app.status);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn script_bindings_survive_save_load_and_one_undo_step() {
        let ctx = Context::default();
        let root = std::env::temp_dir().join(format!("lunar_scripts_app_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let scene = root.join("escena.json");
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        app.document
            .apply(EditorCommand::CreateEntity {
                id: 4,
                name: Some("caja".to_owned()),
            })
            .unwrap();
        let mut binding = crate::scripts::Binding::new(crate::scripts::Behavior::Patrol);
        binding.params.insert("speed".to_owned(), "3.5".to_owned());
        app.apply_script_binding(4, Some(binding.clone()));

        app.console_save(Some(&scene.to_string_lossy()))
            .expect("save scene and script map");
        assert!(app.script_map_path().exists());
        let text = std::fs::read_to_string(app.script_map_path()).unwrap();
        assert!(text.contains("4=Patrol"), "{text}");
        assert!(text.contains("speed=3.5"), "{text}");

        let loaded = EditorApp::new(Some(scene.clone()), &ctx);
        assert_eq!(loaded.script_map.get(4), Some(&binding));

        app.undo();
        assert!(app.script_map.get(4).is_none());
        app.redo();
        assert_eq!(app.script_map.get(4), Some(&binding));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn validation_report_reads_diagnostics_without_changing_the_scene() {
        let ctx = Context::default();
        let root = std::env::temp_dir().join(format!("lunar_validation_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        app.path = root.join("escena.json");
        let diagnostics = app.script_diagnostics_path();
        std::fs::write(&diagnostics, "problema del juego\n").expect("diagnostics");
        let before = app.document.scene().clone();

        app.run_validation();

        assert_eq!(app.document.scene(), &before);
        assert!(
            app.validation_issues
                .iter()
                .any(|issue| issue.message.contains("problema del juego"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn script_diagnostics_reach_the_console_without_touching_the_scene() {
        let ctx = Context::default();
        let root = std::env::temp_dir().join(format!("lunar_scripts_diag_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let scene = root.join("escena.json");
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        app.path = scene;
        let diagnostics = app.script_diagnostics_path();
        std::fs::write(&diagnostics, "línea 2: speed no válido\n").unwrap();
        let before = app.document.scene().clone();

        app.tick_scripts(5_000);

        assert_eq!(app.document.scene(), &before);
        assert!(app.status_log.iter().any(|entry| {
            entry.level == crate::status::Level::Error && entry.message.contains("speed no válido")
        }));
        std::fs::write(&diagnostics, "").unwrap();
        app.tick_scripts(10_000);
        assert_eq!(
            app.script_diag_stamp,
            crate::import_options::stamp(&diagnostics)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn editor_settings_expose_layout_and_view_state() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.view_mode = ViewMode::TwoD;
        app.camera3d = Camera3D {
            yaw: 1.0,
            pitch: -0.5,
            distance: 24.0,
            target: [2.0, 3.0, 4.0],
        };
        app.hierarchy_width = 250.0;
        app.assets_width = 210.0;
        app.inspector_width = 350.0;
        app.console_height = 200.0;
        app.show_log = true;
        app.show_history = false;
        app.show_validation = false;
        app.show_timeline = true;
        app.show_environment = false;
        app.show_ui_editor = true;

        let settings = app.editor_settings();
        assert_eq!(settings.view_mode, ViewMode::TwoD);
        assert_eq!(settings.camera, app.camera3d);
        assert_eq!(settings.hierarchy_width, 250.0);
        assert_eq!(settings.assets_width, 210.0);
        assert_eq!(settings.inspector_width, 350.0);
        assert_eq!(settings.console_height, 200.0);
        assert!(settings.show_log && settings.show_timeline && settings.show_ui_editor);
        assert!(!settings.show_history && !settings.show_validation);
        assert_eq!(settings.preview_path, app.preview_path_text);
    }

    #[test]
    fn panel_sizes_are_clamped_and_signal_only_real_changes() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.hierarchy_width = layout::HIERARCHY_WIDTH;
        app.assets_width = layout::ASSETS_WIDTH;
        app.inspector_width = layout::INSPECTOR_WIDTH;
        app.console_height = layout::CONSOLE_HEIGHT;
        assert!(app.sync_panel_sizes(10.0, 1000.0, 10.0, 1000.0));
        assert_eq!(app.hierarchy_width, layout::HIERARCHY_RANGE.0);
        assert_eq!(app.assets_width, layout::ASSETS_RANGE.1);
        assert_eq!(app.inspector_width, layout::INSPECTOR_RANGE.0);
        assert_eq!(app.console_height, layout::CONSOLE_RANGE.1);
        assert!(!app.sync_panel_sizes(10.0, 1000.0, 10.0, 1000.0));
    }

    #[test]
    fn opening_a_window_before_draw_is_persisted() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.persisted_windows = [false; 6];
        app.show_log = false;
        app.show_history = false;
        app.show_validation = false;
        app.show_timeline = true;
        app.show_environment = false;
        app.show_ui_editor = false;

        assert!(app.sync_window_flags());
        assert_eq!(
            app.persisted_windows,
            [false, false, false, true, false, false]
        );
        assert!(app.editor_settings().show_timeline);
        assert!(!app.sync_window_flags());

        app.show_timeline = false;
        assert!(app.sync_window_flags());
        assert!(!app.editor_settings().show_timeline);
    }
}
