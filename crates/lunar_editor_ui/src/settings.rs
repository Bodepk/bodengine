//! Preferencias persistentes del editor (ADR-031).
//!
//! Texto plano `clave=valor`, sin dependencias nuevas. La codificación y la
//! decodificación son puras; la lectura y escritura reales son funciones delgadas.

use std::path::PathBuf;

use crate::app::EditorApp;
use crate::assets::AssetView;
use crate::config::config_dir;
use crate::layout;
use crate::tools::TransformSpace;
use crate::validation::ValidationFilter;
use crate::view3d::{Camera3D, ShadingMode, ViewMode, clamp_camera};

pub(crate) const DEFAULT_ASSETS_ROOT: &str = "examples/sprite_platformer/assets";
pub(crate) const MIN_ZOOM: f32 = 8.0;
pub(crate) const MAX_ZOOM: f32 = 512.0;
/// Límite defensivo para geometrías restauradas de `settings.txt`.
pub(crate) const MAX_WINDOW_SIZE: f32 = 10000.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EditorSettings {
    pub(crate) assets_root: String,
    pub(crate) center: [f32; 2],
    pub(crate) zoom: f32,
    pub(crate) show_grid: bool,
    /// Rejilla del suelo de la vista 3D (ADR-052).
    pub(crate) show_grid3d: bool,
    /// Superposición de colisionadores en ambos viewports (ADR-053).
    pub(crate) show_colliders: bool,
    pub(crate) snap: bool,
    /// Espacio del gizmo (E14). Se guarda como texto estable, no como `Debug`.
    pub(crate) transform_space: TransformSpace,
    /// Relleno de la vista 3D (E44, ADR-037/044).
    pub(crate) shading_mode: ShadingMode,
    /// Vista del content browser (E44, ADR-038/044).
    pub(crate) asset_view: AssetView,
    /// Anchos de los paneles laterales y alto de la consola (E54, ADR-061).
    pub(crate) hierarchy_width: f32,
    pub(crate) assets_width: f32,
    pub(crate) inspector_width: f32,
    pub(crate) console_height: f32,
    /// Panel central activo (E54, ADR-061).
    pub(crate) view_mode: ViewMode,
    /// Cámara orbital de la vista 3D (E54, ADR-061).
    pub(crate) camera: Camera3D,
    /// Ventanas auxiliares abiertas al cerrar (E54, ADR-061).
    pub(crate) show_log: bool,
    pub(crate) show_history: bool,
    pub(crate) show_validation: bool,
    pub(crate) show_timeline: bool,
    pub(crate) show_environment: bool,
    /// Ventana «Editor de UI» (E56, ADR-064).
    pub(crate) show_ui_editor: bool,
    /// Ventana «Autoguardado y recuperación» (E111, ADR-125).
    pub(crate) show_recovery: bool,
    /// Intervalo de autoguardado en segundos (E111, ADR-125).
    pub(crate) autosave_seconds: u32,
    /// Última ruta de replay elegida (E67, ADR-077).
    pub(crate) preview_path: String,
    /// Geometría y estado de la ventana principal (E89, ADR-099).
    pub(crate) window_size: [f32; 2],
    pub(crate) window_position: Option<[f32; 2]>,
    pub(crate) window_maximized: bool,
    /// Filtros de validación y búsqueda de jerarquía (E89, ADR-099).
    pub(crate) validation_filter: ValidationFilter,
    pub(crate) hierarchy_query: String,
    /// Clip y tiempo de la timeline (E94, ADR-105).
    pub(crate) timeline_clip: usize,
    pub(crate) timeline_elapsed: f32,
    /// Comandos recordados por la consola (E98, ADR-110).
    pub(crate) console_history: Vec<String>,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            assets_root: DEFAULT_ASSETS_ROOT.to_owned(),
            center: [0.0, 0.0],
            zoom: 48.0,
            show_grid: true,
            show_grid3d: true,
            show_colliders: true,
            snap: false,
            transform_space: TransformSpace::default(),
            shading_mode: ShadingMode::default(),
            asset_view: AssetView::default(),
            hierarchy_width: layout::HIERARCHY_WIDTH,
            assets_width: layout::ASSETS_WIDTH,
            inspector_width: layout::INSPECTOR_WIDTH,
            console_height: layout::CONSOLE_HEIGHT,
            view_mode: ViewMode::default(),
            camera: Camera3D::default(),
            show_log: false,
            show_history: false,
            show_validation: false,
            show_timeline: false,
            show_environment: false,
            show_ui_editor: false,
            show_recovery: false,
            autosave_seconds: crate::recovery::AUTOSAVE_DEFAULT_SECONDS,
            preview_path: String::new(),
            window_size: layout::WINDOW_SIZE,
            window_position: None,
            window_maximized: false,
            validation_filter: ValidationFilter::default(),
            hierarchy_query: String::new(),
            timeline_clip: 0,
            timeline_elapsed: 0.0,
            console_history: Vec::new(),
        }
    }
}

/// Serializa las preferencias, una clave por línea.
#[must_use]
pub(crate) fn encode(settings: &EditorSettings) -> String {
    let root = settings.assets_root.replace(['\r', '\n'], "");
    let space = match settings.transform_space {
        TransformSpace::Global => "global",
        TransformSpace::Local => "local",
    };
    let shading = match settings.shading_mode {
        ShadingMode::Wireframe => "wireframe",
        ShadingMode::Solid => "solid",
        ShadingMode::Lit => "lit",
    };
    let view = match settings.asset_view {
        AssetView::List => "list",
        AssetView::Grid => "grid",
    };
    let view_mode = match settings.view_mode {
        ViewMode::TwoD => "2d",
        ViewMode::ThreeD => "3d",
    };
    let preview_path = settings.preview_path.replace(['\r', '\n'], "");
    let window_position = settings
        .window_position
        .map_or_else(String::new, |position| {
            format!("window_x={}\nwindow_y={}\n", position[0], position[1])
        });
    let validation_query = settings.validation_filter.query.replace(['\r', '\n'], "");
    let validation_category = settings
        .validation_filter
        .category
        .map_or("", crate::validation::IssueCategory::key);
    let hierarchy_query = settings.hierarchy_query.replace(['\r', '\n'], "");
    let history_start = settings
        .console_history
        .len()
        .saturating_sub(crate::console::MAX_COMMAND_HISTORY);
    let mut console_history = String::new();
    for line in &settings.console_history[history_start..] {
        let line = line.replace(['\r', '\n'], "");
        if !line.is_empty() {
            console_history.push_str("console_history=");
            console_history.push_str(&line);
            console_history.push('\n');
        }
    }
    format!(
        "assets_root={root}\ncenter_x={center_x}\ncenter_y={center_y}\nzoom={zoom}\n\
         show_grid={show_grid}\nshow_grid3d={show_grid3d}\nshow_colliders={show_colliders}\n\
         snap={snap}\ntransform_space={space}\nshading_mode={shading}\nasset_view={view}\n\
         hierarchy_width={hierarchy_width}\nassets_width={assets_width}\n\
         inspector_width={inspector_width}\nconsole_height={console_height}\n\
         view_mode={view_mode}\ncamera_yaw={camera_yaw}\ncamera_pitch={camera_pitch}\n\
         camera_distance={camera_distance}\ncamera_target_x={camera_target_x}\n\
         camera_target_y={camera_target_y}\ncamera_target_z={camera_target_z}\n\
         show_log={show_log}\nshow_history={show_history}\n\
         show_validation={show_validation}\nshow_timeline={show_timeline}\n\
         show_environment={show_environment}\nshow_ui_editor={show_ui_editor}\n\
         show_recovery={show_recovery}\nautosave_seconds={autosave_seconds}\n\
         preview_path={preview_path}\n\
         window_width={window_width}\nwindow_height={window_height}\n\
         window_maximized={window_maximized}\n{window_position}\
         validation_errors={validation_errors}\nvalidation_warnings={validation_warnings}\n\
         validation_query={validation_query}\nvalidation_category={validation_category}\n\
         hierarchy_query={hierarchy_query}\ntimeline_clip={timeline_clip}\n\
         timeline_elapsed={timeline_elapsed}\n{console_history}",
        center_x = settings.center[0],
        center_y = settings.center[1],
        zoom = settings.zoom,
        show_grid = settings.show_grid,
        show_grid3d = settings.show_grid3d,
        show_colliders = settings.show_colliders,
        snap = settings.snap,
        hierarchy_width = settings.hierarchy_width,
        assets_width = settings.assets_width,
        inspector_width = settings.inspector_width,
        console_height = settings.console_height,
        camera_yaw = settings.camera.yaw,
        camera_pitch = settings.camera.pitch,
        camera_distance = settings.camera.distance,
        camera_target_x = settings.camera.target[0],
        camera_target_y = settings.camera.target[1],
        camera_target_z = settings.camera.target[2],
        show_log = settings.show_log,
        show_history = settings.show_history,
        show_validation = settings.show_validation,
        show_timeline = settings.show_timeline,
        show_environment = settings.show_environment,
        show_ui_editor = settings.show_ui_editor,
        show_recovery = settings.show_recovery,
        autosave_seconds = settings.autosave_seconds,
        window_width = settings.window_size[0],
        window_height = settings.window_size[1],
        window_maximized = settings.window_maximized,
        validation_errors = settings.validation_filter.errors,
        validation_warnings = settings.validation_filter.warnings,
        timeline_clip = settings.timeline_clip,
        timeline_elapsed = settings.timeline_elapsed,
        console_history = console_history,
    )
}

/// Lee las preferencias; cada campo inválido cae a su valor por defecto.
#[must_use]
pub(crate) fn decode(contents: &str) -> EditorSettings {
    let mut settings = EditorSettings::default();
    let mut window_x = None;
    let mut window_y = None;
    for line in contents.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key {
            "assets_root" => {
                if !value.is_empty() {
                    settings.assets_root = value.to_owned();
                }
            }
            "center_x" => {
                if let Some(number) = finite(value) {
                    settings.center[0] = number;
                }
            }
            "center_y" => {
                if let Some(number) = finite(value) {
                    settings.center[1] = number;
                }
            }
            "zoom" => {
                if let Some(number) = finite(value) {
                    settings.zoom = number.clamp(MIN_ZOOM, MAX_ZOOM);
                }
            }
            "show_grid" => settings.show_grid = boolean(value, settings.show_grid),
            "show_grid3d" => settings.show_grid3d = boolean(value, settings.show_grid3d),
            "show_colliders" => settings.show_colliders = boolean(value, settings.show_colliders),
            "snap" => settings.snap = boolean(value, settings.snap),
            "transform_space" => {
                settings.transform_space = if value.eq_ignore_ascii_case("local") {
                    TransformSpace::Local
                } else if value.eq_ignore_ascii_case("global") {
                    TransformSpace::Global
                } else {
                    settings.transform_space
                };
            }
            "shading_mode" => {
                settings.shading_mode = if value.eq_ignore_ascii_case("solid") {
                    ShadingMode::Solid
                } else if value.eq_ignore_ascii_case("lit") {
                    ShadingMode::Lit
                } else if value.eq_ignore_ascii_case("wireframe") {
                    ShadingMode::Wireframe
                } else {
                    settings.shading_mode
                };
            }
            "asset_view" => {
                settings.asset_view = if value.eq_ignore_ascii_case("grid") {
                    AssetView::Grid
                } else if value.eq_ignore_ascii_case("list") {
                    AssetView::List
                } else {
                    settings.asset_view
                };
            }
            "hierarchy_width" => {
                if let Some(number) = finite(value) {
                    settings.hierarchy_width = layout::hierarchy_width(number);
                }
            }
            "assets_width" => {
                if let Some(number) = finite(value) {
                    settings.assets_width = layout::assets_width(number);
                }
            }
            "inspector_width" => {
                if let Some(number) = finite(value) {
                    settings.inspector_width = layout::inspector_width(number);
                }
            }
            "console_height" => {
                if let Some(number) = finite(value) {
                    settings.console_height = layout::console_height(number);
                }
            }
            "view_mode" => {
                settings.view_mode = if value.eq_ignore_ascii_case("2d") {
                    ViewMode::TwoD
                } else if value.eq_ignore_ascii_case("3d") {
                    ViewMode::ThreeD
                } else {
                    settings.view_mode
                };
            }
            "camera_yaw" => {
                if let Some(number) = finite(value) {
                    settings.camera.yaw = number;
                }
            }
            "camera_pitch" => {
                if let Some(number) = finite(value) {
                    settings.camera.pitch = number;
                }
            }
            "camera_distance" => {
                if let Some(number) = finite(value) {
                    settings.camera.distance = number;
                }
            }
            "camera_target_x" => {
                if let Some(number) = finite(value) {
                    settings.camera.target[0] = number;
                }
            }
            "camera_target_y" => {
                if let Some(number) = finite(value) {
                    settings.camera.target[1] = number;
                }
            }
            "camera_target_z" => {
                if let Some(number) = finite(value) {
                    settings.camera.target[2] = number;
                }
            }
            "show_log" => settings.show_log = boolean(value, settings.show_log),
            "show_history" => settings.show_history = boolean(value, settings.show_history),
            "show_validation" => {
                settings.show_validation = boolean(value, settings.show_validation)
            }
            "show_timeline" => settings.show_timeline = boolean(value, settings.show_timeline),
            "show_environment" => {
                settings.show_environment = boolean(value, settings.show_environment)
            }
            "show_ui_editor" => settings.show_ui_editor = boolean(value, settings.show_ui_editor),
            "show_recovery" => settings.show_recovery = boolean(value, settings.show_recovery),
            "autosave_seconds" => {
                if let Ok(seconds) = value.parse::<u32>() {
                    settings.autosave_seconds = seconds.clamp(
                        crate::recovery::AUTOSAVE_MIN_SECONDS,
                        crate::recovery::AUTOSAVE_MAX_SECONDS,
                    );
                }
            }
            "preview_path" if !value.is_empty() => settings.preview_path = value.to_owned(),
            "window_width" => {
                if let Some(number) = finite(value) {
                    settings.window_size[0] =
                        number.clamp(layout::MIN_WINDOW_SIZE[0], MAX_WINDOW_SIZE);
                }
            }
            "window_height" => {
                if let Some(number) = finite(value) {
                    settings.window_size[1] =
                        number.clamp(layout::MIN_WINDOW_SIZE[1], MAX_WINDOW_SIZE);
                }
            }
            "window_x" => window_x = finite(value),
            "window_y" => window_y = finite(value),
            "window_maximized" => {
                settings.window_maximized = boolean(value, settings.window_maximized);
            }
            "validation_errors" => {
                settings.validation_filter.errors =
                    boolean(value, settings.validation_filter.errors);
            }
            "validation_warnings" => {
                settings.validation_filter.warnings =
                    boolean(value, settings.validation_filter.warnings);
            }
            "validation_query" => {
                settings.validation_filter.query = value.replace(['\r', '\n'], "");
            }
            "validation_category" => {
                settings.validation_filter.category = if value.is_empty() {
                    None
                } else {
                    crate::validation::IssueCategory::from_key(value)
                };
            }
            "hierarchy_query" => settings.hierarchy_query = value.replace(['\r', '\n'], ""),
            "timeline_clip" => {
                if let Ok(clip) = value.parse::<usize>() {
                    settings.timeline_clip = clip;
                }
            }
            "timeline_elapsed" => {
                if let Some(number) = finite(value).filter(|number| *number >= 0.0) {
                    settings.timeline_elapsed = number;
                }
            }
            "console_history" if !value.is_empty() => {
                settings.console_history.push(value.to_owned());
                if settings.console_history.len() > crate::console::MAX_COMMAND_HISTORY {
                    settings.console_history.remove(0);
                }
            }
            _ => {}
        }
    }
    settings.window_position = window_x.zip(window_y).map(|(x, y)| [x, y]);
    settings.camera = clamp_camera(settings.camera);
    settings
}

fn finite(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
}

fn boolean(value: &str, fallback: bool) -> bool {
    if value.eq_ignore_ascii_case("true") {
        true
    } else if value.eq_ignore_ascii_case("false") {
        false
    } else {
        fallback
    }
}

/// Ruta de las preferencias, con el mismo directorio que `recent.txt`.
#[must_use]
pub(crate) fn file_path() -> PathBuf {
    config_dir()
        .map(|dir| dir.join("settings.txt"))
        .unwrap_or_else(|| PathBuf::from("lunar_editor_settings.txt"))
}

/// Carga las preferencias; un fichero ausente o ilegible significa «por defecto».
#[must_use]
pub(crate) fn load() -> EditorSettings {
    std::fs::read_to_string(file_path())
        .map(|contents| decode(&contents))
        .unwrap_or_default()
}

/// Guarda las preferencias, creando el directorio si hace falta.
pub(crate) fn save(settings: &EditorSettings) -> std::io::Result<()> {
    let path = file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, encode(settings))
}

/// Proyección de las preferencias persistidas desde el estado de la GUI (E79).
#[must_use]
pub(crate) fn snapshot(app: &EditorApp) -> EditorSettings {
    EditorSettings {
        assets_root: app.assets_root_text.clone(),
        center: app.view_center,
        zoom: app.zoom,
        show_grid: app.show_grid,
        show_grid3d: app.show_grid3d,
        show_colliders: app.show_colliders,
        snap: app.snap,
        transform_space: app.transform_space,
        shading_mode: app.shading_mode,
        asset_view: app.asset_view,
        hierarchy_width: app.hierarchy_width,
        assets_width: app.assets_width,
        inspector_width: app.inspector_width,
        console_height: app.console_height,
        view_mode: app.view_mode,
        camera: app.camera3d,
        show_log: app.show_log,
        show_history: app.show_history,
        show_validation: app.show_validation,
        show_timeline: app.show_timeline,
        show_environment: app.show_environment,
        show_ui_editor: app.show_ui_editor,
        show_recovery: app.show_recovery,
        autosave_seconds: app.autosave_seconds,
        preview_path: app.preview_path_text.clone(),
        window_size: app.window_size,
        window_position: app.window_position,
        window_maximized: app.window_maximized,
        validation_filter: app.validation_filter.clone(),
        hierarchy_query: app.hierarchy_query.clone(),
        // Si la timeline reproduce, se conserva la última combinación guardada
        // para no escribir el reloj en cada frame (E94, ADR-105).
        timeline_clip: app.persisted_timeline.0,
        timeline_elapsed: app.persisted_timeline.1,
        console_history: app.console_history.clone(),
    }
}

/// Acota los tamaños leídos de `egui` y devuelve si alguno cambió (E79).
pub(crate) fn sync_panel_sizes(
    app: &mut EditorApp,
    hierarchy: f32,
    assets: f32,
    inspector: f32,
    console: f32,
) -> bool {
    let hierarchy = layout::hierarchy_width(hierarchy);
    let assets = layout::assets_width(assets);
    let inspector = layout::inspector_width(inspector);
    let console = layout::console_height(console);
    let changed = app.hierarchy_width != hierarchy
        || app.assets_width != assets
        || app.inspector_width != inspector
        || app.console_height != console;
    app.hierarchy_width = hierarchy;
    app.assets_width = assets;
    app.inspector_width = inspector;
    app.console_height = console;
    changed
}

/// Refleja la geometría de la ventana principal y guarda solo cambios reales
/// (E89, ADR-099). Nunca sustituye el tamaño por el de una ventana maximizada.
pub(crate) fn sync_window_state(app: &mut EditorApp, ctx: &egui::Context) -> bool {
    let (inner, maximized, minimized) = ctx.input(|input| {
        let viewport = input.viewport();
        (viewport.inner_rect, viewport.maximized, viewport.minimized)
    });
    if minimized == Some(true) {
        return false;
    }
    let mut changed = false;
    if let Some(maximized) = maximized
        && app.window_maximized != maximized
    {
        app.window_maximized = maximized;
        changed = true;
    }
    if app.window_maximized {
        return changed;
    }
    if let Some(rect) = inner {
        let size = [
            rect.width()
                .clamp(layout::MIN_WINDOW_SIZE[0], MAX_WINDOW_SIZE),
            rect.height()
                .clamp(layout::MIN_WINDOW_SIZE[1], MAX_WINDOW_SIZE),
        ];
        if app.window_size != size {
            app.window_size = size;
            changed = true;
        }
        let position = [rect.min.x, rect.min.y];
        if app.window_position != Some(position) {
            app.window_position = Some(position);
            changed = true;
        }
    }
    changed
}

/// Detecta cambios en los filtros de validación o en la búsqueda de jerarquía
/// que deban escribirse en `settings.txt` (E89, ADR-099).
pub(crate) fn sync_filter_state(app: &mut EditorApp) -> bool {
    let current = (app.validation_filter.clone(), app.hierarchy_query.clone());
    if app.persisted_filters == current {
        return false;
    }
    app.persisted_filters = current;
    true
}

/// Detecta cambios del clip o del tiempo de la timeline que deban escribirse
/// en `settings.txt` (E94, ADR-105). Mientras reproduce no se guarda nada.
pub(crate) fn sync_timeline_state(app: &mut EditorApp) -> bool {
    let current = (app.timeline_state.clip, app.timeline_state.elapsed);
    if app.persisted_timeline == current {
        return false;
    }
    if app.timeline_state.playing || !app.timeline_state.elapsed.is_finite() {
        return false;
    }
    app.persisted_timeline = current;
    true
}

/// Persiste las preferencias actuales sin alterar el estado del editor (E79).
pub(crate) fn save_from(app: &EditorApp) {
    let _ = save(&snapshot(app));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_projects_the_visible_editor_state() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.assets_root_text = "assets/lighting_test".to_owned();
        app.hierarchy_width = 210.0;
        app.preview_path_text = "demo.preview.txt".to_owned();

        let settings = snapshot(&app);
        assert_eq!(settings.assets_root, "assets/lighting_test");
        assert_eq!(settings.hierarchy_width, 210.0);
        assert_eq!(settings.preview_path, "demo.preview.txt");
        assert_eq!(settings.view_mode, app.view_mode);
        assert_eq!(settings.show_grid, app.show_grid);
    }

    #[test]
    fn panel_sizes_are_clamped_and_report_changes() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);

        assert!(sync_panel_sizes(
            &mut app, -1000.0, 10000.0, -1000.0, 10000.0
        ));
        assert_eq!(app.hierarchy_width, layout::HIERARCHY_RANGE.0);
        assert_eq!(app.assets_width, layout::ASSETS_RANGE.1);
        assert_eq!(app.inspector_width, layout::INSPECTOR_RANGE.0);
        assert_eq!(app.console_height, layout::CONSOLE_RANGE.1);
        assert!(!sync_panel_sizes(
            &mut app, -1000.0, 10000.0, -1000.0, 10000.0
        ));
    }

    #[test]
    fn defaults_survive_a_round_trip() {
        let settings = EditorSettings {
            assets_root: "assets/nave".to_owned(),
            center: [3.5, -2.25],
            zoom: 96.0,
            show_grid: false,
            show_grid3d: false,
            show_colliders: false,
            snap: true,
            transform_space: TransformSpace::Local,
            shading_mode: ShadingMode::Lit,
            asset_view: AssetView::Grid,
            preview_path: "escena.preview-3.txt".to_owned(),
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);
    }

    #[test]
    fn autosave_settings_round_trip_and_clamp_tolerantly() {
        let settings = EditorSettings {
            show_recovery: true,
            autosave_seconds: 45,
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);
        assert_eq!(
            decode("autosave_seconds=0").autosave_seconds,
            crate::recovery::AUTOSAVE_MIN_SECONDS
        );
        assert_eq!(
            decode("autosave_seconds=9999").autosave_seconds,
            crate::recovery::AUTOSAVE_MAX_SECONDS
        );
        assert_eq!(
            decode("autosave_seconds=no").autosave_seconds,
            crate::recovery::AUTOSAVE_DEFAULT_SECONDS
        );
        assert_eq!(
            decode("").autosave_seconds,
            crate::recovery::AUTOSAVE_DEFAULT_SECONDS
        );
    }

    #[test]
    fn timeline_state_round_trips_and_rejects_invalid_values() {
        let settings = EditorSettings {
            timeline_clip: 3,
            timeline_elapsed: 1.25,
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);
        let decoded = decode("timeline_clip=nope\ntimeline_elapsed=-4");
        assert_eq!((decoded.timeline_clip, decoded.timeline_elapsed), (0, 0.0));
        let decoded = decode("timeline_clip=2\ntimeline_elapsed=NaN");
        assert_eq!((decoded.timeline_clip, decoded.timeline_elapsed), (2, 0.0));
    }

    #[test]
    fn console_history_round_trips_and_is_capped() {
        let settings = EditorSettings {
            console_history: vec!["help".to_owned(), "get 1".to_owned()],
            ..EditorSettings::default()
        };
        assert_eq!(
            decode(&encode(&settings)).console_history,
            settings.console_history
        );

        let encoded = encode(&EditorSettings {
            console_history: vec!["help\nmalo".to_owned(), String::new()],
            ..EditorSettings::default()
        });
        assert_eq!(decode(&encoded).console_history, ["helpmalo"]);

        let max = crate::console::MAX_COMMAND_HISTORY;
        let mut text = String::new();
        for index in 0..max + 3 {
            text.push_str(&format!("console_history=get {index}\n"));
        }
        let decoded = decode(&text);
        assert_eq!(decoded.console_history.len(), max);
        assert_eq!(
            decoded.console_history.first().map(String::as_str),
            Some("get 3")
        );
        let expected = format!("get {}", max + 2);
        assert_eq!(
            decoded.console_history.last().map(String::as_str),
            Some(expected.as_str())
        );
    }

    #[test]
    fn timeline_sync_waits_for_pause_and_reports_real_changes() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.persisted_timeline = (0, 0.0);
        app.timeline_state.clip = 1;
        app.timeline_state.elapsed = 0.5;
        app.timeline_state.playing = true;
        assert!(!sync_timeline_state(&mut app));
        assert_eq!(app.persisted_timeline, (0, 0.0));
        app.timeline_state.playing = false;
        assert!(sync_timeline_state(&mut app));
        assert_eq!(app.persisted_timeline, (1, 0.5));
        assert!(!sync_timeline_state(&mut app));
    }

    #[test]
    fn snapshot_keeps_the_saved_timeline_while_playing() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.persisted_timeline = (2, 3.0);
        app.timeline_state = crate::timeline::TimelineState {
            clip: 4,
            elapsed: 9.0,
            playing: true,
            ..crate::timeline::TimelineState::default()
        };
        let settings = snapshot(&app);
        assert_eq!(settings.timeline_clip, 2);
        assert_eq!(settings.timeline_elapsed, 3.0);
    }

    #[test]
    fn the_transform_space_is_persisted_and_validated() {
        assert_eq!(
            decode("transform_space=local").transform_space,
            TransformSpace::Local
        );
        assert_eq!(
            decode("transform_space=GLOBAL").transform_space,
            TransformSpace::Global
        );
        assert_eq!(
            decode("transform_space=otro").transform_space,
            TransformSpace::Global
        );
        assert!(encode(&EditorSettings::default()).contains("transform_space=global"));
    }

    #[test]
    fn preview_path_is_persisted_and_ignores_invalid_values() {
        assert_eq!(
            decode("preview_path=demo.scene.preview-2.txt").preview_path,
            "demo.scene.preview-2.txt"
        );
        assert_eq!(decode("preview_path=").preview_path, "");
        assert_eq!(decode("preview_path=valor\n extra=1").preview_path, "valor");
        let encoded = encode(&EditorSettings {
            preview_path: "ruta\nmaliciosa.txt".to_owned(),
            ..EditorSettings::default()
        });
        assert!(
            encoded.contains("preview_path=rutamaliciosa.txt"),
            "{encoded}"
        );
    }

    #[test]
    fn shading_mode_and_asset_view_are_persisted_and_validated() {
        let settings = decode("shading_mode=LIT\nasset_view=GRID\n");
        assert_eq!(settings.shading_mode, ShadingMode::Lit);
        assert_eq!(settings.asset_view, AssetView::Grid);
        assert_eq!(
            decode("shading_mode=raro\nasset_view=?").shading_mode,
            ShadingMode::Wireframe
        );
        assert_eq!(
            decode("shading_mode=raro\nasset_view=?").asset_view,
            AssetView::List
        );
        let encoded = encode(&EditorSettings::default());
        assert!(encoded.contains("shading_mode=wireframe"));
        assert!(encoded.contains("asset_view=list"));
    }

    #[test]
    fn invalid_fields_fall_back_independently() {
        let text = "assets_root=\ncenter_x=NaN\ncenter_y=4\nzoom=inf\nshow_grid=quizá\nshow_grid3d=quizá\nshow_colliders=quizá\nsnap=true\n";
        let settings = decode(text);
        assert_eq!(settings.assets_root, DEFAULT_ASSETS_ROOT);
        assert_eq!(settings.center, [0.0, 4.0]);
        assert_eq!(settings.zoom, 48.0);
        assert!(settings.show_grid);
        assert!(settings.show_grid3d);
        assert!(settings.show_colliders);
        assert!(settings.snap);
    }

    #[test]
    fn collider_overlay_preference_round_trips() {
        assert!(!decode("show_colliders=false").show_colliders);
        assert!(decode("show_colliders=TRUE").show_colliders);
        assert!(encode(&EditorSettings::default()).contains("show_colliders=true"));
    }

    #[test]
    fn zoom_is_clamped_to_the_canvas_range() {
        assert_eq!(decode("zoom=1").zoom, MIN_ZOOM);
        assert_eq!(decode("zoom=9999").zoom, MAX_ZOOM);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let text = "version=9\nassets_root=assets/ruta\n";
        assert_eq!(decode(text).assets_root, "assets/ruta");
    }

    #[test]
    fn encode_removes_newlines_from_paths() {
        let settings = EditorSettings {
            assets_root: "assets/ruta\ncon\nsalto".to_owned(),
            ..EditorSettings::default()
        };
        assert_eq!(
            decode(&encode(&settings)).assets_root,
            "assets/rutaconsalto"
        );
    }

    #[test]
    fn layout_windows_and_camera_round_trip() {
        let settings = EditorSettings {
            hierarchy_width: 250.0,
            assets_width: 210.0,
            inspector_width: 350.0,
            console_height: 200.0,
            view_mode: ViewMode::TwoD,
            camera: Camera3D {
                yaw: 1.25,
                pitch: -0.75,
                distance: 30.0,
                target: [1.0, 2.0, 3.0],
            },
            show_log: true,
            show_history: true,
            show_validation: false,
            show_timeline: true,
            show_environment: false,
            show_ui_editor: true,
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);
    }

    #[test]
    fn layout_and_camera_values_are_clamped_independently() {
        let text = "hierarchy_width=5\nassets_width=9999\ninspector_width=NaN\n\
                    console_height=-1\nview_mode=raro\ncamera_pitch=9\n\
                    camera_distance=9999\ncamera_target_x=NaN\nshow_timeline=true\n";
        let settings = decode(text);
        assert_eq!(settings.hierarchy_width, layout::HIERARCHY_RANGE.0);
        assert_eq!(settings.assets_width, layout::ASSETS_RANGE.1);
        assert_eq!(settings.inspector_width, layout::INSPECTOR_WIDTH);
        assert_eq!(settings.console_height, layout::CONSOLE_RANGE.0);
        assert_eq!(settings.view_mode, ViewMode::default());
        assert_eq!(settings.camera.pitch, 1.5);
        assert_eq!(settings.camera.distance, crate::view3d::MAX_DISTANCE);
        assert_eq!(settings.camera.target[0], 0.0);
        assert!(settings.show_timeline);
        assert!(!settings.show_history);
    }

    #[test]
    fn window_geometry_round_trips_and_is_clamped() {
        let settings = EditorSettings {
            window_size: [1400.0, 900.0],
            window_position: Some([-120.0, 40.0]),
            window_maximized: true,
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);

        let clamped = decode("window_width=5\nwindow_height=99999\nwindow_maximized=true");
        assert_eq!(clamped.window_size[0], layout::MIN_WINDOW_SIZE[0]);
        assert_eq!(clamped.window_size[1], MAX_WINDOW_SIZE);
        assert!(clamped.window_maximized);

        // Una sola coordenada no basta para restaurar una posición.
        assert_eq!(decode("window_x=10").window_position, None);
        assert_eq!(
            decode("window_x=10\nwindow_y=20").window_position,
            Some([10.0, 20.0])
        );
    }

    #[test]
    fn validation_filters_and_hierarchy_query_round_trip() {
        let settings = EditorSettings {
            validation_filter: ValidationFilter {
                errors: false,
                warnings: true,
                query: "hola".to_owned(),
                category: Some(crate::validation::IssueCategory::Sprite),
            },
            hierarchy_query: "héroe".to_owned(),
            ..EditorSettings::default()
        };
        assert_eq!(decode(&encode(&settings)), settings);

        let decoded = decode(
            "validation_errors=false\nvalidation_warnings=false\n\
             validation_category=SPRITE\nvalidation_query=salto\nhierarchy_query=raíz",
        );
        assert!(!decoded.validation_filter.errors);
        assert!(!decoded.validation_filter.warnings);
        assert_eq!(
            decoded.validation_filter.category,
            Some(crate::validation::IssueCategory::Sprite)
        );
        assert_eq!(decoded.validation_filter.query, "salto");
        assert_eq!(decoded.hierarchy_query, "raíz");

        let unknown = decode("validation_category=raro\nvalidation_errors=quizá");
        assert_eq!(unknown.validation_filter.category, None);
        assert!(unknown.validation_filter.errors);
    }

    #[test]
    fn old_settings_keep_the_layout_defaults() {
        let settings = decode("assets_root=assets/ruta\n");
        assert_eq!(settings.hierarchy_width, layout::HIERARCHY_WIDTH);
        assert_eq!(settings.assets_width, layout::ASSETS_WIDTH);
        assert_eq!(settings.inspector_width, layout::INSPECTOR_WIDTH);
        assert_eq!(settings.console_height, layout::CONSOLE_HEIGHT);
        assert_eq!(settings.view_mode, ViewMode::default());
        assert_eq!(settings.camera, Camera3D::default());
        assert!(!settings.show_timeline);
    }
}
