//! Validación legible y accionable de la escena del editor (E46/E55, ADR-046/062).
//!
//! El análisis es puro: recibe la escena y el estado ya cargado de assets y
//! scripts, y devuelve una lista de problemas con categoría y entidad. Los
//! filtros y el informe exportado trabajan sobre esa lista; ninguna
//! comprobación muta la escena ni autorepara silenciosamente.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use egui::Color32;
use egui::Ui;
use lunar_scenes::{Component, Scene};

use crate::app::EditorApp;
use crate::assets::AssetEntry;
use crate::guids::GuidIndex;
use crate::scripts::ScriptMap;
use crate::ui::UiDocument;

/// Severidad de un problema detectado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Severity {
    Error,
    Warn,
}

impl Severity {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warn => "Aviso",
        }
    }
}

/// Origen del problema, para filtrar el informe sin volver a analizar la escena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IssueCategory {
    Scene,
    Entity,
    Prefab,
    Asset,
    Sprite,
    Script,
    Ui,
    Preview,
}

impl IssueCategory {
    pub(crate) const ALL: [Self; 8] = [
        Self::Scene,
        Self::Entity,
        Self::Prefab,
        Self::Asset,
        Self::Sprite,
        Self::Script,
        Self::Ui,
        Self::Preview,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Scene => "Escena",
            Self::Entity => "Entidad",
            Self::Prefab => "Plantilla",
            Self::Asset => "Asset",
            Self::Sprite => "Sprite",
            Self::Script => "Script",
            Self::Ui => "UI",
            Self::Preview => "Preview",
        }
    }

    /// Clave estable para `settings.txt` (E89, ADR-099).
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Entity => "entity",
            Self::Prefab => "prefab",
            Self::Asset => "asset",
            Self::Sprite => "sprite",
            Self::Script => "script",
            Self::Ui => "ui",
            Self::Preview => "preview",
        }
    }

    /// Lee una clave de `settings.txt`; un valor desconocido cae a «todas».
    pub(crate) fn from_key(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|category| category.key().eq_ignore_ascii_case(value))
    }
}

/// Problema de escena, assets o scripts listo para mostrar y exportar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Issue {
    pub(crate) severity: Severity,
    pub(crate) category: IssueCategory,
    /// Id de la escena implicado, cuando el problema pertenece a una entidad.
    pub(crate) entity: Option<u64>,
    pub(crate) message: String,
}

impl Issue {
    pub(crate) fn warn(
        category: IssueCategory,
        entity: Option<u64>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: Severity::Warn,
            category,
            entity,
            message: message.into(),
        }
    }

    pub(crate) fn error(
        category: IssueCategory,
        entity: Option<u64>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity: Severity::Error,
            category,
            entity,
            message: message.into(),
        }
    }
}

/// Filtros de la ventana; se restauran al iniciar (E89, ADR-099).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidationFilter {
    pub(crate) errors: bool,
    pub(crate) warnings: bool,
    pub(crate) query: String,
    pub(crate) category: Option<IssueCategory>,
}

impl Default for ValidationFilter {
    fn default() -> Self {
        Self {
            errors: true,
            warnings: true,
            query: String::new(),
            category: None,
        }
    }
}

/// Comprueba referencias y consistencia sin tocar el disco ni la escena.
#[must_use]
pub(crate) fn validate(
    scene: &Scene,
    entries: &[AssetEntry],
    guids: &GuidIndex,
    scripts: &ScriptMap,
    diagnostics_text: &str,
    ui: &UiDocument,
) -> Vec<Issue> {
    let mut issues = Vec::new();

    for id in duplicate_ids(&scene.entities) {
        issues.push(Issue::error(
            IssueCategory::Scene,
            Some(id),
            format!("Id de entidad duplicado: #{id}"),
        ));
    }
    for prefab in &scene.prefabs {
        for id in duplicate_ids(&prefab.entities) {
            issues.push(Issue::error(
                IssueCategory::Prefab,
                None,
                format!("Plantilla «{}»: id duplicado #{id}", prefab.name),
            ));
        }
        for entity in &prefab.entities {
            for component in &entity.components {
                let Some(asset) = component
                    .asset_path()
                    .filter(|path| !path.is_empty() && !asset_exists(path, entries, guids))
                else {
                    continue;
                };
                issues.push(Issue::warn(
                    IssueCategory::Prefab,
                    None,
                    format!(
                        "Plantilla «{}»: asset no encontrado «{}»",
                        prefab.name, asset
                    ),
                ));
            }
        }
    }

    for entity in &scene.entities {
        for component in &entity.components {
            let asset = match component {
                Component::Mesh { asset, .. }
                | Component::Image { asset }
                | Component::Sprite { asset, .. }
                | Component::Audio { asset, .. } => Some(asset.as_str()),
                Component::Collider2D { shape, .. } => {
                    if !crate::colliders::valid_half(&crate::colliders::half2(*shape)) {
                        issues.push(Issue::error(
                            IssueCategory::Entity,
                            Some(entity.id),
                            format!(
                                "Entidad #{}: colisionador 2D con dimensiones inválidas",
                                entity.id
                            ),
                        ));
                    }
                    None
                }
                Component::Collider3D { shape, .. } => {
                    if !crate::colliders::valid_half(&crate::colliders::half3(*shape)) {
                        issues.push(Issue::error(
                            IssueCategory::Entity,
                            Some(entity.id),
                            format!(
                                "Entidad #{}: colisionador 3D con dimensiones inválidas",
                                entity.id
                            ),
                        ));
                    }
                    None
                }
                Component::PrefabRef { name } => {
                    if !scene.prefabs.iter().any(|prefab| prefab.name == *name) {
                        issues.push(Issue::warn(
                            IssueCategory::Prefab,
                            Some(entity.id),
                            format!("Entidad #{}: plantilla desconocida «{}»", entity.id, name),
                        ));
                    }
                    None
                }
            };
            if let Some(asset) =
                asset.filter(|path| !path.is_empty() && !asset_exists(path, entries, guids))
            {
                issues.push(Issue::warn(
                    IssueCategory::Asset,
                    Some(entity.id),
                    format!("Entidad #{}: asset no encontrado «{}»", entity.id, asset),
                ));
            }
            if let Component::Sprite {
                meta, animations, ..
            } = component
            {
                for clip in animations {
                    if !crate::timeline::valid_clip(clip, *meta) {
                        issues.push(Issue::warn(
                            IssueCategory::Sprite,
                            Some(entity.id),
                            format!(
                                "Entidad #{}: el clip «{}» tiene celdas fuera de la hoja",
                                entity.id, clip.name
                            ),
                        ));
                    }
                }
            }
        }
    }

    for id in scripts.ids() {
        if !scene.entities.iter().any(|entity| entity.id == id) {
            issues.push(Issue::warn(
                IssueCategory::Script,
                Some(id),
                format!("scripts.map.txt: comportamiento sin entidad #{id}"),
            ));
        }
    }
    for diagnostic in crate::scripts::diagnostics(diagnostics_text) {
        issues.push(Issue::error(
            IssueCategory::Script,
            None,
            format!("Scripts: {diagnostic}"),
        ));
    }
    issues.extend(ui.issues(guids));

    issues
}

fn duplicate_ids(entities: &[lunar_scenes::SceneEntity]) -> Vec<u64> {
    let mut seen = HashSet::new();
    let mut duplicates = Vec::new();
    for entity in entities {
        if !seen.insert(entity.id) {
            duplicates.push(entity.id);
        }
    }
    duplicates.sort_unstable();
    duplicates.dedup();
    duplicates
}

fn asset_exists(asset: &str, entries: &[AssetEntry], guids: &GuidIndex) -> bool {
    if crate::guids::is_guid(asset) {
        return entries
            .iter()
            .any(|entry| guids.guid_for(&entry.path) == Some(asset));
    }
    let resolved = guids.resolve(asset).unwrap_or_else(|| asset.to_owned());
    entries.iter().any(|entry| entry.path == resolved)
}

/// Aplica los filtros de la ventana sin recalcular ni mutar el informe.
#[must_use]
pub(crate) fn filter_issues<'a>(issues: &'a [Issue], filter: &ValidationFilter) -> Vec<&'a Issue> {
    let query = filter.query.trim().to_lowercase();
    issues
        .iter()
        .filter(|issue| {
            let severity_ok = match issue.severity {
                Severity::Error => filter.errors,
                Severity::Warn => filter.warnings,
            };
            let category_ok = filter
                .category
                .is_none_or(|wanted| wanted == issue.category);
            let text_ok = query.is_empty()
                || format!("{} {}", issue.category.label(), issue.message)
                    .to_lowercase()
                    .contains(&query);
            severity_ok && category_ok && text_ok
        })
        .collect()
}

/// Incidencias por categoría sobre el conjunto recibido (E75, ADR-087).
#[must_use]
pub(crate) fn category_counts(issues: &[&Issue]) -> [(IssueCategory, usize); 8] {
    std::array::from_fn(|index| {
        let category = IssueCategory::ALL[index];
        let count = issues
            .iter()
            .filter(|issue| issue.category == category)
            .count();
        (category, count)
    })
}

/// Texto estable del informe completo; no incluye marcas de tiempo.
#[must_use]
pub(crate) fn report_text(scene: &Path, issues: &[Issue]) -> String {
    let errors = issues
        .iter()
        .filter(|issue| issue.severity == Severity::Error)
        .count();
    let warnings = issues.len() - errors;
    let mut text = String::new();
    text.push_str("Validación de escena\n");
    text.push_str(&format!("Escena: {}\n", scene.display()));
    text.push_str(&format!(
        "Problemas: {} · {errors} error(es) · {warnings} aviso(s)\n",
        issues.len()
    ));
    for issue in issues {
        text.push_str(&format!(
            "[{}] {}: {}\n",
            issue.severity.label(),
            issue.category.label(),
            issue.message
        ));
    }
    text
}

/// Destino nuevo junto a la escena, con sufijo si el nombre ya existe (E76).
#[must_use]
pub(crate) fn report_path(scene: &Path) -> PathBuf {
    let stem = scene
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("validacion");
    let parent = scene
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    crate::preview_io::unique_path(parent.join(format!("{stem}.validation.txt")))
}

/// Destino del informe: derivado de la escena o normalizado desde una ruta (E76).
#[must_use]
pub(crate) fn report_destination(scene: &Path, path: Option<&str>) -> PathBuf {
    let Some(text) = path else {
        return report_path(scene);
    };
    let raw = PathBuf::from(text);
    let name = raw
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("validacion");
    let lower = name.to_ascii_lowercase();
    let base = if lower.contains(".validation") {
        name
    } else if lower.ends_with(".txt") {
        &name[..name.len() - 4]
    } else {
        name
    };
    crate::preview_io::unique_path(raw.with_file_name(format!("{base}.validation.txt")))
}

/// Exporta el informe completo a texto plano, sin tocar la escena ni sidecars.
pub(crate) fn export_report(app: &EditorApp, path: Option<&str>) -> Result<PathBuf, String> {
    let destination = report_destination(&app.path, path);
    let text = report_text(&app.path, &app.validation_issues);
    crate::scripts::atomic_write(&destination, &text)
        .map(|()| destination)
        .map_err(|error| format!("No se pudo exportar el informe: {error}"))
}

/// Dibuja el informe, sus filtros y la exportación (E46/E55).
pub(crate) fn validation_ui(app: &mut EditorApp, ui: &mut Ui) {
    ui.heading("Validación de escena");
    ui.horizontal(|ui| {
        if ui.button("Comprobar").clicked() {
            app.run_validation();
        }
        if ui.button("Exportar informe").clicked() {
            let _ = app.export_validation_report(None);
        }
    });

    let filter = &mut app.validation_filter;
    ui.horizontal(|ui| {
        ui.checkbox(&mut filter.errors, "Errores");
        ui.checkbox(&mut filter.warnings, "Avisos");
    });
    ui.horizontal(|ui| {
        ui.label("Buscar:");
        ui.text_edit_singleline(&mut filter.query);
    });
    ui.horizontal(|ui| {
        egui::ComboBox::from_label("Categoría")
            .selected_text(filter.category.map_or("Todas", IssueCategory::label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut filter.category, None, "Todas");
                for &category in &IssueCategory::ALL {
                    ui.selectable_value(&mut filter.category, Some(category), category.label());
                }
            });
    });

    let errors = app
        .validation_issues
        .iter()
        .filter(|issue| issue.severity == Severity::Error)
        .count();
    let warnings = app.validation_issues.len() - errors;
    let visible = filter_issues(&app.validation_issues, &app.validation_filter);
    ui.label(format!(
        "{} problema(s) · {errors} error(es) · {warnings} aviso(s) · {} visible(s)",
        app.validation_issues.len(),
        visible.len()
    ));
    let counted: Vec<String> = category_counts(&visible)
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(category, count)| format!("{} {count}", category.label()))
        .collect();
    if !counted.is_empty() {
        ui.label(format!("Categorías: {}", counted.join(" · ")));
    }
    ui.separator();
    crate::repair::dependencies_ui(app, ui);
    ui.separator();
    let visible = filter_issues(&app.validation_issues, &app.validation_filter);
    egui::ScrollArea::vertical().show(ui, |ui| {
        if app.validation_issues.is_empty() {
            ui.label("Sin problemas. Pulsa «Comprobar» para analizar la escena.");
        } else if visible.is_empty() {
            ui.label("Ningún problema pasa el filtro.");
        }
        for issue in visible {
            let (label, color) = match issue.severity {
                Severity::Error => ("Error", Color32::from_rgb(230, 90, 90)),
                Severity::Warn => ("Aviso", Color32::YELLOW),
            };
            ui.horizontal(|ui| {
                ui.colored_label(color, label);
                ui.colored_label(Color32::GRAY, format!("[{}]", issue.category.label()));
                if let Some(id) = issue.entity {
                    ui.monospace(format!("#{id}"));
                }
                ui.label(&issue.message);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::Binding;
    use crate::ui::UiDocument;
    use lunar_scenes::{
        AnimationClip, BodyType, Prefab, SceneEntity, Shape2D, Shape3D, SpriteMeta,
    };
    use std::collections::HashMap;

    fn meta() -> SpriteMeta {
        SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 1,
            fps: 8.0,
            looping: true,
        }
    }

    #[test]
    fn a_clean_scene_has_no_issues() {
        let mut scene = Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Image {
            asset: "hero.png".to_owned(),
        });
        scene.entities.push(entity);
        let entries = vec![AssetEntry {
            path: "hero.png".to_owned(),
            kind: crate::assets::AssetKind::Image,
        }];
        assert!(
            validate(
                &scene,
                &entries,
                &GuidIndex::default(),
                &ScriptMap::default(),
                "",
                &UiDocument::default(),
            )
            .is_empty()
        );
    }

    #[test]
    fn prefab_template_assets_are_reported_without_an_entity_id() {
        let mut scene = Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Image {
            asset: "falta.png".to_owned(),
        });
        scene.prefabs.push(Prefab {
            name: "enemigo".to_owned(),
            entities: vec![entity],
        });

        let issues = validate(
            &scene,
            &[],
            &GuidIndex::default(),
            &ScriptMap::default(),
            "",
            &UiDocument::default(),
        );

        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Prefab
                && issue.entity.is_none()
                && issue.message.contains("Plantilla «enemigo»")
                && issue.message.contains("falta.png")
        }));
    }

    #[test]
    fn ui_warnings_reach_the_validation_report() {
        let document = UiDocument::decode("campo_sin_igual\n");
        let issues = validate(
            &Scene::new(),
            &[],
            &GuidIndex::default(),
            &ScriptMap::default(),
            "",
            &document,
        );
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].category, IssueCategory::Ui);
        assert_eq!(issues[0].entity, None);
        assert!(issues[0].message.contains("ui.map.txt"));
    }

    #[test]
    fn broken_references_clips_and_diagnostics_are_reported() {
        let mut scene = Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Audio {
            asset: "falta.wav".to_owned(),
            volume: 1.0,
            autoplay: false,
        });
        entity.components.push(Component::PrefabRef {
            name: "inexistente".to_owned(),
        });
        entity.components.push(Component::Sprite {
            asset: "hero.png".to_owned(),
            meta: meta(),
            animations: vec![AnimationClip {
                name: "caminar".to_owned(),
                frames: vec![9],
                fps: 4.0,
                looping: true,
            }],
        });
        scene.entities.push(entity);
        let entries = vec![AssetEntry {
            path: "hero.png".to_owned(),
            kind: crate::assets::AssetKind::Image,
        }];
        let mut scripts = ScriptMap::default();
        scripts.set(99, Some(Binding::new(crate::scripts::Behavior::Spin)));

        let issues = validate(
            &scene,
            &entries,
            &GuidIndex::default(),
            &scripts,
            "1=Patrol;target=999\n",
            &UiDocument::default(),
        );

        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("falta.wav"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("inexistente"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("celdas fuera"))
        );
        assert!(issues.iter().any(|issue| issue.message.contains("#99")));
        assert!(issues.iter().any(|issue| issue.severity == Severity::Error));
        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Asset
                && issue.entity == Some(1)
                && issue.message.contains("falta.wav")
        }));
        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Prefab && issue.message.contains("inexistente")
        }));
        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Sprite && issue.message.contains("celdas fuera")
        }));
        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Script
                && issue.entity == Some(99)
                && issue.message.contains("#99")
        }));
        assert!(issues.iter().any(|issue| {
            issue.category == IssueCategory::Script
                && issue.entity.is_none()
                && issue.message.starts_with("Scripts:")
        }));
    }

    #[test]
    fn invalid_collider_dimensions_are_reported() {
        let mut scene = Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.extend([
            Component::Collider2D {
                shape: Shape2D::Ball { radius: -1.0 },
                body: BodyType::Fixed,
            },
            Component::Collider3D {
                shape: Shape3D::Cuboid {
                    half_extents: [f32::NAN, 1.0, 1.0],
                },
                body: BodyType::Sensor,
            },
        ]);
        scene.entities.push(entity);
        let issues = validate(
            &scene,
            &[],
            &GuidIndex::default(),
            &ScriptMap::default(),
            "",
            &UiDocument::default(),
        );
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().all(|issue| issue.severity == Severity::Error));
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("colisionador 2D"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("colisionador 3D"))
        );
    }

    #[test]
    fn aliases_and_guids_resolve_existing_assets() {
        let mut scene = Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Image {
            asset: "viejo.png".to_owned(),
        });
        scene.entities.push(entity);
        let guid = "0123456789abcdef0123456789abcdef".to_owned();
        let previous =
            GuidIndex::from_previous(HashMap::from([(guid.clone(), "viejo.png".to_owned())]));
        let guids = GuidIndex::from_pairs(&[("nuevo.png".to_owned(), guid.clone())], &previous);
        let entries = vec![AssetEntry {
            path: "nuevo.png".to_owned(),
            kind: crate::assets::AssetKind::Image,
        }];

        assert!(
            validate(
                &scene,
                &entries,
                &guids,
                &ScriptMap::default(),
                "",
                &UiDocument::default(),
            )
            .is_empty()
        );
        if let Component::Image { asset } = &mut scene.entities[0].components[0] {
            *asset = guid;
        }
        assert!(
            validate(
                &scene,
                &entries,
                &guids,
                &ScriptMap::default(),
                "",
                &UiDocument::default(),
            )
            .is_empty()
        );
    }

    #[test]
    fn filters_cut_by_severity_category_and_text() {
        let issues = vec![
            Issue::error(IssueCategory::Entity, Some(1), "Entidad #1: rota"),
            Issue::warn(IssueCategory::Asset, Some(2), "Asset falta.png"),
            Issue::error(IssueCategory::Script, None, "Scripts: fallo"),
        ];
        assert_eq!(
            filter_issues(&issues, &ValidationFilter::default()).len(),
            3
        );

        let errors_only = ValidationFilter {
            warnings: false,
            ..ValidationFilter::default()
        };
        assert_eq!(filter_issues(&issues, &errors_only).len(), 2);

        let assets_only = ValidationFilter {
            category: Some(IssueCategory::Asset),
            ..ValidationFilter::default()
        };
        let visible = filter_issues(&issues, &assets_only);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].entity, Some(2));

        let searched = ValidationFilter {
            query: "FALTA".to_owned(),
            ..ValidationFilter::default()
        };
        assert_eq!(filter_issues(&issues, &searched).len(), 1);

        let nothing = ValidationFilter {
            errors: false,
            warnings: false,
            ..ValidationFilter::default()
        };
        assert!(filter_issues(&issues, &nothing).is_empty());
    }

    #[test]
    fn category_counts_follow_the_active_filter() {
        let issues = vec![
            Issue::error(IssueCategory::Entity, Some(1), "uno"),
            Issue::error(IssueCategory::Entity, Some(2), "dos"),
            Issue::warn(IssueCategory::Asset, Some(3), "tres"),
        ];
        let all: Vec<_> = issues.iter().collect();
        let counts = category_counts(&all);
        assert_eq!(counts[0].1, 0);
        assert_eq!(counts[1].1, 2);
        assert_eq!(counts[3].1, 1);
        assert_eq!(counts.iter().map(|(_, count)| *count).sum::<usize>(), 3);

        let assets_only = ValidationFilter {
            category: Some(IssueCategory::Asset),
            ..ValidationFilter::default()
        };
        let visible = filter_issues(&issues, &assets_only);
        let counts = category_counts(&visible);
        assert_eq!(counts[1].1, 0);
        assert_eq!(counts[3].1, 1);
    }

    #[test]
    fn validation_ui_shows_counts_for_the_visible_categories() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.validation_issues = vec![
            Issue::error(IssueCategory::Entity, Some(1), "Entidad rota"),
            Issue::warn(IssueCategory::Preview, None, "Replay divergente"),
        ];
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 700.0),
            )),
            ..Default::default()
        };
        let mut first = ctx.run_pass(input.clone(), |ctx| {
            egui::Window::new("Validación").show(ctx, |ui| validation_ui(&mut app, ui));
        });
        first.textures_delta.clear();
        let mut output = ctx.run_pass(input, |ctx| {
            egui::Window::new("Validación").show(ctx, |ui| validation_ui(&mut app, ui));
        });
        output.textures_delta.clear();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|text| text.contains("Categorías:")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("Entidad 1")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("Preview 1")),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("Dependencias rotas")),
            "{texts:?}"
        );
    }

    #[test]
    fn preview_issues_are_filterable_and_exportable() {
        let path = Path::new("demo.scene.preview.txt");
        let errors = vec!["línea 2: se esperaban 7 campos".to_owned()];
        let issues = crate::preview_io::issues(path, &errors, false);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(issues[0].category, IssueCategory::Preview);
        assert!(
            issues[0]
                .message
                .contains("demo.scene.preview.txt: línea 2")
        );

        let preview_only = ValidationFilter {
            category: Some(IssueCategory::Preview),
            ..ValidationFilter::default()
        };
        assert_eq!(filter_issues(&issues, &preview_only).len(), 1);
        let scene_only = ValidationFilter {
            category: Some(IssueCategory::Scene),
            ..ValidationFilter::default()
        };
        assert!(filter_issues(&issues, &scene_only).is_empty());
        assert!(report_text(Path::new("demo.scene.json"), &issues).contains("[Error] Preview:"));
        assert_eq!(IssueCategory::ALL.len(), 8);
    }

    #[test]
    fn report_text_is_deterministic_and_complete() {
        let issues = vec![
            Issue::error(IssueCategory::Entity, Some(1), "Entidad #1: rota"),
            Issue::warn(IssueCategory::Asset, Some(2), "Asset falta.png"),
            Issue::error(IssueCategory::Script, None, "Scripts: fallo"),
        ];
        let text = report_text(Path::new("demo.scene.json"), &issues);
        assert!(text.starts_with("Validación de escena\nEscena: demo.scene.json\n"));
        assert!(text.contains("Problemas: 3 · 2 error(es) · 1 aviso(s)"));
        assert!(text.contains("[Error] Entidad: Entidad #1: rota"));
        assert!(text.contains("[Aviso] Asset: Asset falta.png"));
        assert!(text.contains("[Error] Script: Scripts: fallo"));
        assert!(!text.contains("2026-"));
        assert_eq!(text, report_text(Path::new("demo.scene.json"), &issues));
    }

    #[test]
    fn export_uses_a_fresh_name_and_never_overwrites() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar_validation_e55_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let scene = root.join("demo.scene.json");
        let first = root.join("demo.scene.validation.txt");
        std::fs::write(&first, "previo").expect("fichero previo");

        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.path = scene;
        app.validation_issues = vec![Issue::error(
            IssueCategory::Entity,
            Some(1),
            "Entidad #1: rota",
        )];

        let written = export_report(&app, None).expect("export");
        assert_eq!(written, root.join("demo.scene.validation-1.txt"));

        assert_eq!(std::fs::read_to_string(&first).expect("previo"), "previo");
        let exported =
            std::fs::read_to_string(root.join("demo.scene.validation-1.txt")).expect("export");
        assert!(exported.contains("Entidad #1: rota"));
        assert_eq!(
            report_path(&root.join("demo.scene.json")),
            root.join("demo.scene.validation-2.txt")
        );

        let explicit = root.join("copia.txt");
        let destination = export_report(&app, Some(&explicit.to_string_lossy())).expect("export");
        assert_eq!(destination, root.join("copia.validation.txt"));
        assert!(destination.exists());
        assert!(!root.join("copia.txt").exists());

        std::fs::remove_dir_all(&root).expect("limpieza");
    }
}
