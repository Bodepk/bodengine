//! Reparación explícita de dependencias de assets y GUIDs (E106/E108, ADR-119/122).
//!
//! La detección es pura y no modifica nada: la GUI decide qué reemplazo usar y
//! cada reparación se envía como un comando atómico con undo.

use std::collections::{BTreeMap, BTreeSet};

use egui::Ui;
use lunar_editor::EditorCommand;
use lunar_scenes::{Component, Scene};

use crate::app::EditorApp;
use crate::assets::{AssetEntry, AssetKind};
use crate::guids::{self, GuidIndex};
use crate::ui::UiDocument;

/// Origen de una dependencia rota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DependencyTarget {
    Scene,
    Ui,
    Prefab(String),
}

impl DependencyTarget {
    fn is_ui(&self) -> bool {
        matches!(self, Self::Ui)
    }

    fn scope_label(&self) -> String {
        match self {
            Self::Scene => "Escena".to_owned(),
            Self::Ui => "UI".to_owned(),
            Self::Prefab(name) => format!("Plantilla «{name}»"),
        }
    }

    fn place(&self) -> &'static str {
        match self {
            Self::Scene => "entidad(es)",
            Self::Ui => "widget(s)",
            Self::Prefab(_) => "referencia(s) de plantilla",
        }
    }
}

/// Grupo de referencias rotas que comparten reemplazo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BrokenDependency {
    /// Clave estable para conservar la elección entre frames.
    pub(crate) key: String,
    pub(crate) target: DependencyTarget,
    /// Ruta rota o GUID de asset roto.
    pub(crate) reference: String,
    /// Tipo de asset que espera el componente o el widget.
    pub(crate) expected: AssetKind,
    /// Descripción para la ventana de validación.
    pub(crate) label: String,
}

/// Referencias rotas de la escena principal, las plantillas de prefab y el
/// documento de UI, agrupadas por destino, tipo y referencia. No edita nada.
#[must_use]
pub(crate) fn broken_dependencies(
    scene: &Scene,
    entries: &[AssetEntry],
    guids: &GuidIndex,
    ui: &UiDocument,
) -> Vec<BrokenDependency> {
    let mut grouped: BTreeMap<String, (DependencyTarget, String, AssetKind, BTreeSet<String>)> =
        BTreeMap::new();

    for entity in &scene.entities {
        for component in &entity.components {
            let Some(path) = component.asset_path() else {
                continue;
            };
            let Some(expected) = component_kind(component) else {
                continue;
            };
            if path.is_empty() || asset_exists(path, entries, guids) {
                continue;
            }
            let key = format!("scene:{}:{path}", kind_key(expected));
            grouped
                .entry(key)
                .or_insert_with(|| {
                    (
                        DependencyTarget::Scene,
                        path.to_owned(),
                        expected,
                        BTreeSet::new(),
                    )
                })
                .3
                .insert(format!("#{}", entity.id));
        }
    }

    for prefab in &scene.prefabs {
        for entity in &prefab.entities {
            for component in &entity.components {
                let Some(path) = component.asset_path() else {
                    continue;
                };
                let Some(expected) = component_kind(component) else {
                    continue;
                };
                if path.is_empty() || asset_exists(path, entries, guids) {
                    continue;
                }
                let key = format!("prefab:{}:{}:{path}", prefab.name, kind_key(expected));
                grouped
                    .entry(key)
                    .or_insert_with(|| {
                        (
                            DependencyTarget::Prefab(prefab.name.clone()),
                            path.to_owned(),
                            expected,
                            BTreeSet::new(),
                        )
                    })
                    .3
                    .insert(format!("#{}", entity.id));
            }
        }
    }

    if !guids.is_empty() {
        for widget in &ui.widgets {
            let Some(asset) = widget.asset_guid.as_deref() else {
                continue;
            };
            if asset.is_empty() || guids.has_guid(asset) {
                continue;
            }
            let key = format!("ui:{asset}");
            grouped
                .entry(key)
                .or_insert_with(|| {
                    (
                        DependencyTarget::Ui,
                        asset.to_owned(),
                        AssetKind::Image,
                        BTreeSet::new(),
                    )
                })
                .3
                .insert(widget.guid.clone());
        }
    }

    grouped
        .into_iter()
        .map(|(key, (target, reference, expected, usages))| {
            let usages: Vec<&str> = usages.iter().map(String::as_str).collect();
            let label = format!(
                "{} · {} «{}» · {} {}: {}",
                target.scope_label(),
                kind_label(expected),
                reference,
                usages.len(),
                target.place(),
                usages.join(", "),
            );
            BrokenDependency {
                key,
                target,
                reference,
                expected,
                label,
            }
        })
        .collect()
}

/// Rutas de assets de la biblioteca compatibles con una dependencia. Para UI
/// solo se ofrecen assets con GUID conocido porque el sidecar guarda GUIDs.
#[must_use]
pub(crate) fn candidates(
    entries: &[AssetEntry],
    guids: &GuidIndex,
    dependency: &BrokenDependency,
) -> Vec<String> {
    entries
        .iter()
        .filter(|entry| entry.kind == dependency.expected)
        .filter(|entry| !dependency.target.is_ui() || guids.guid_for(&entry.path).is_some())
        .map(|entry| entry.path.clone())
        .collect()
}

/// Aplica una reparación como un único comando atómico. Devuelve el número de
/// referencias actualizadas; no toca nada si la elección no es válida.
pub(crate) fn apply_dependency(
    app: &mut EditorApp,
    dependency: &BrokenDependency,
    replacement: &str,
) -> Result<usize, String> {
    let Some(entry) = app
        .assets
        .entries
        .iter()
        .find(|entry| entry.path == replacement)
    else {
        return Err(format!(
            "El asset «{replacement}» ya no está en la biblioteca"
        ));
    };
    if entry.kind != dependency.expected {
        return Err(format!(
            "«{replacement}» no es un asset de tipo {}",
            kind_label(dependency.expected)
        ));
    }

    match &dependency.target {
        DependencyTarget::Scene => {
            let changes = scene_changes(app.document.scene(), dependency, replacement);
            if changes.is_empty() {
                return Err("La referencia ya no existe en la escena".to_owned());
            }
            let count = changes.len();
            app.try_apply(EditorCommand::SetComponents { changes })?;
            app.repair_choices.remove(&dependency.key);
            Ok(count)
        }
        DependencyTarget::Prefab(name) => {
            let (entities, count) =
                prefab_changes(app.document.scene(), name, dependency, replacement)
                    .ok_or_else(|| format!("La plantilla «{name}» ya no existe"))?;
            if count == 0 {
                return Err(format!(
                    "La referencia ya no existe en la plantilla «{name}»"
                ));
            }
            app.try_apply(EditorCommand::UpdatePrefab {
                name: name.clone(),
                entities,
            })?;
            app.repair_choices.remove(&dependency.key);
            Ok(count)
        }
        DependencyTarget::Ui => {
            let Some(guid) = app.guid_index.guid_for(replacement).map(str::to_owned) else {
                return Err(format!(
                    "«{replacement}» no tiene GUID; pulsa «Revisar GUIDs» primero"
                ));
            };
            let before = app.ui_document.clone();
            let mut next = before.clone();
            let mut count = 0;
            for widget in &mut next.widgets {
                if widget.asset_guid.as_deref() == Some(dependency.reference.as_str()) {
                    widget.asset_guid = Some(guid.clone());
                    count += 1;
                }
            }
            if count == 0 {
                return Err("La referencia ya no existe en la UI".to_owned());
            }
            app.commit_ui(next);
            if app.ui_document == before {
                return Err("No se pudo actualizar la UI".to_owned());
            }
            app.repair_choices.remove(&dependency.key);
            Ok(count)
        }
    }
}

/// Escanea los assets, crea los `.meta` ausentes, reescribe el índice y aplica
/// los alias de rutas movidas. No borra metadatos ni reasigna GUIDs.
pub(crate) fn reindex_guids(app: &mut EditorApp) -> bool {
    if let Some(error) = app.assets.error.clone() {
        app.set_status_level(
            crate::status::Level::Error,
            format!("No se pueden revisar GUIDs: {error}"),
        );
        return false;
    }
    guids::rebuild_for(app);
    let pending = guids::path_changes(app.document.scene(), &app.guid_index).len();
    let (rewritten, broken) = guids::rewrite_paths(app);
    let suffix = guids::describe_guid_changes(rewritten, &broken);
    app.repair_choices.clear();
    app.run_validation();
    let message = format!(
        "GUIDs revisados: {} asset(s) indexado(s){suffix}",
        app.guid_index.len()
    );
    if pending > 0 && rewritten == 0 {
        app.set_status_level(
            crate::status::Level::Warn,
            format!("{message}; {pending} ruta(s) sin aplicar (¿entidad bloqueada?)"),
        );
    } else {
        app.set_status(message);
    }
    true
}

/// Sección de la ventana de validación con las dependencias rotas y sus
/// reemplazos. Sin elección válida no se envía ningún comando.
pub(crate) fn dependencies_ui(app: &mut EditorApp, ui: &mut Ui) {
    let dependencies = broken_dependencies(
        app.document.scene(),
        &app.assets.entries,
        &app.guid_index,
        &app.ui_document,
    );
    let live: BTreeSet<String> = dependencies
        .iter()
        .map(|dependency| dependency.key.clone())
        .collect();
    app.repair_choices.retain(|key, _| live.contains(key));

    egui::CollapsingHeader::new(format!("Dependencias rotas ({})", dependencies.len()))
        .default_open(!dependencies.is_empty())
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .small_button("Revisar GUIDs")
                    .on_hover_text(
                        "Crear .meta ausentes, reescribir guid_index.txt y aplicar alias",
                    )
                    .clicked()
                {
                    reindex_guids(app);
                }
                let any_choice = dependencies.iter().any(|dependency| {
                    app.repair_choices
                        .get(&dependency.key)
                        .is_some_and(|choice| valid_choice(app, dependency, choice))
                });
                if ui
                    .add_enabled(any_choice, egui::Button::new("Reparar todas"))
                    .clicked()
                {
                    repair_all(app, &dependencies);
                }
            });

            if dependencies.is_empty() {
                ui.label("Sin dependencias rotas.");
                return;
            }
            ui.label("Elige un asset por referencia; nada se repara sin confirmación.");

            let mut single: Option<(BrokenDependency, String)> = None;
            for dependency in &dependencies {
                let choices = candidates(&app.assets.entries, &app.guid_index, dependency);
                if choices.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(&dependency.label);
                        ui.colored_label(
                            egui::Color32::from_rgb(230, 90, 90),
                            "sin candidatos del mismo tipo",
                        );
                    });
                    continue;
                }
                if app
                    .repair_choices
                    .get(&dependency.key)
                    .is_some_and(|choice| !choices.iter().any(|candidate| candidate == choice))
                {
                    app.repair_choices.remove(&dependency.key);
                }
                ui.group(|ui| {
                    ui.label(&dependency.label);
                    ui.horizontal(|ui| {
                        let mut choice = app
                            .repair_choices
                            .get(&dependency.key)
                            .cloned()
                            .unwrap_or_default();
                        egui::ComboBox::from_id_salt(format!("repair-{}", dependency.key))
                            .selected_text(if choice.is_empty() {
                                "Selecciona un asset"
                            } else {
                                choice.as_str()
                            })
                            .width(210.0)
                            .show_ui(ui, |ui| {
                                for candidate in &choices {
                                    ui.selectable_value(
                                        &mut choice,
                                        candidate.clone(),
                                        candidate.as_str(),
                                    );
                                }
                            });
                        if choice.is_empty() {
                            app.repair_choices.remove(&dependency.key);
                        } else {
                            app.repair_choices
                                .insert(dependency.key.clone(), choice.clone());
                        }
                        if ui
                            .add_enabled(!choice.is_empty(), egui::Button::new("Reparar"))
                            .clicked()
                        {
                            single = Some((dependency.clone(), choice));
                        }
                    });
                });
            }

            if let Some((dependency, replacement)) = single {
                match apply_dependency(app, &dependency, &replacement) {
                    Ok(count) => {
                        app.run_validation();
                        app.set_status(format!(
                            "Reparada(s) {count} referencia(s): {} → {replacement}",
                            dependency.reference
                        ));
                    }
                    Err(error) => {
                        app.set_status_level(crate::status::Level::Error, error);
                    }
                }
            }
        });
}

fn repair_all(app: &mut EditorApp, dependencies: &[BrokenDependency]) {
    let actions: Vec<(BrokenDependency, String)> = dependencies
        .iter()
        .filter_map(|dependency| {
            let choice = app.repair_choices.get(&dependency.key)?;
            valid_choice(app, dependency, choice).then(|| (dependency.clone(), choice.clone()))
        })
        .collect();
    let mut repaired = 0;
    let mut failures = Vec::new();
    for (dependency, replacement) in actions {
        match apply_dependency(app, &dependency, &replacement) {
            Ok(count) => repaired += count,
            Err(error) => failures.push(error),
        }
    }
    if repaired > 0 {
        app.run_validation();
    }
    if failures.is_empty() {
        app.set_status(format!("Reparadas {repaired} referencia(s)"));
    } else {
        app.set_status_level(
            crate::status::Level::Warn,
            format!(
                "Reparadas {repaired} referencia(s); {} grupo(s) fallido(s): {}",
                failures.len(),
                failures.join("; ")
            ),
        );
    }
}

fn valid_choice(app: &EditorApp, dependency: &BrokenDependency, choice: &str) -> bool {
    app.assets
        .entries
        .iter()
        .find(|entry| entry.path == choice)
        .is_some_and(|entry| {
            entry.kind == dependency.expected
                && (!dependency.target.is_ui() || app.guid_index.guid_for(&entry.path).is_some())
        })
}

fn scene_changes(
    scene: &Scene,
    dependency: &BrokenDependency,
    replacement: &str,
) -> Vec<(u64, usize, Component)> {
    let mut changes = Vec::new();
    for entity in &scene.entities {
        for (index, component) in entity.components.iter().enumerate() {
            if component.asset_path() == Some(dependency.reference.as_str())
                && component_kind(component) == Some(dependency.expected)
            {
                changes.push((
                    entity.id,
                    index,
                    guids::with_asset_path(component, replacement),
                ));
            }
        }
    }
    changes
}

fn prefab_changes(
    scene: &Scene,
    name: &str,
    dependency: &BrokenDependency,
    replacement: &str,
) -> Option<(Vec<lunar_scenes::SceneEntity>, usize)> {
    let prefab = scene.prefabs.iter().find(|prefab| prefab.name == name)?;
    let mut entities = prefab.entities.clone();
    let mut count = 0;
    for entity in &mut entities {
        for component in &mut entity.components {
            if component.asset_path() == Some(dependency.reference.as_str())
                && component_kind(component) == Some(dependency.expected)
            {
                *component = guids::with_asset_path(component, replacement);
                count += 1;
            }
        }
    }
    Some((entities, count))
}

fn asset_exists(asset: &str, entries: &[AssetEntry], guids: &GuidIndex) -> bool {
    if guids::is_guid(asset) {
        return entries
            .iter()
            .any(|entry| guids.guid_for(&entry.path) == Some(asset));
    }
    let resolved = guids.resolve(asset).unwrap_or_else(|| asset.to_owned());
    entries.iter().any(|entry| entry.path == resolved)
}

fn component_kind(component: &Component) -> Option<AssetKind> {
    match component {
        Component::Image { .. } | Component::Sprite { .. } => Some(AssetKind::Image),
        Component::Audio { .. } => Some(AssetKind::Audio),
        Component::Mesh { .. } => Some(AssetKind::Mesh),
        Component::Collider2D { .. }
        | Component::Collider3D { .. }
        | Component::PrefabRef { .. } => None,
    }
}

fn kind_key(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Image => "image",
        AssetKind::Audio => "audio",
        AssetKind::Mesh => "mesh",
        AssetKind::Material => "material",
    }
}

fn kind_label(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Image => "imagen",
        AssetKind::Audio => "audio",
        AssetKind::Mesh => "malla",
        AssetKind::Material => "material",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;
    use lunar_editor::EditorDocument;
    use lunar_scenes::{Prefab, SceneEntity, SpriteMeta};
    use std::fs;

    fn entry(path: &str, kind: AssetKind) -> AssetEntry {
        AssetEntry {
            path: path.to_owned(),
            kind,
        }
    }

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

    fn app_with_document() -> EditorApp {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        app.assets.error = None;
        app.guid_index = GuidIndex::default();
        app
    }

    #[test]
    fn broken_dependencies_group_scene_references_by_kind_and_reference() {
        let mut scene = Scene::new();
        let mut first = SceneEntity::new(1);
        first.components.push(Component::Image {
            asset: "perdido.png".to_owned(),
        });
        let mut second = SceneEntity::new(2);
        second.components.push(Component::Sprite {
            asset: "perdido.png".to_owned(),
            meta: meta(),
            animations: Vec::new(),
        });
        second.components.push(Component::Audio {
            asset: "perdido.png".to_owned(),
            volume: 1.0,
            autoplay: false,
        });
        scene.entities.push(first);
        scene.entities.push(second);

        let dependencies = broken_dependencies(
            &scene,
            &[entry("ok.png", AssetKind::Image)],
            &GuidIndex::default(),
            &UiDocument::default(),
        );

        assert_eq!(dependencies.len(), 2);
        let image = dependencies
            .iter()
            .find(|dependency| dependency.expected == AssetKind::Image)
            .expect("grupo de imágenes");
        assert_eq!(image.reference, "perdido.png");
        assert!(image.label.contains("#1, #2"), "{}", image.label);
        let audio = dependencies
            .iter()
            .find(|dependency| dependency.expected == AssetKind::Audio)
            .expect("grupo de audio");
        assert!(audio.label.contains("#2"), "{}", audio.label);
    }

    #[test]
    fn broken_prefab_templates_form_their_own_groups() {
        let mut scene = Scene::new();
        for name in ["enemigo", "torre"] {
            let mut entity = SceneEntity::new(1);
            entity.components.push(Component::Image {
                asset: "perdido.png".to_owned(),
            });
            scene.prefabs.push(Prefab {
                name: name.to_owned(),
                entities: vec![entity],
            });
        }

        let dependencies = broken_dependencies(
            &scene,
            &[entry("ok.png", AssetKind::Image)],
            &GuidIndex::default(),
            &UiDocument::default(),
        );

        assert_eq!(dependencies.len(), 2);
        assert!(dependencies.iter().all(|dependency| {
            matches!(&dependency.target, DependencyTarget::Prefab(name) if name == "enemigo" || name == "torre")
        }));
        assert!(dependencies.iter().all(|dependency| {
            dependency.key.starts_with("prefab:")
                && dependency.label.contains("Plantilla «")
                && dependency.label.contains("referencia(s) de plantilla")
        }));
    }

    #[test]
    fn repairing_a_prefab_group_is_one_undo_step_and_leaves_scene_entities_alone() {
        let mut app = app_with_document();
        app.assets.entries = vec![entry("ok.png", AssetKind::Image)];
        let mut template = SceneEntity::new(1);
        template.components.push(Component::Image {
            asset: "perdido.png".to_owned(),
        });
        app.document
            .apply(EditorCommand::SavePrefab {
                name: "enemigo".to_owned(),
                entities: vec![template],
            })
            .expect("guardar plantilla");
        app.document
            .apply(EditorCommand::CreateEntity { id: 7, name: None })
            .expect("crear entidad");
        app.document
            .apply(EditorCommand::AddComponent {
                id: 7,
                component: Component::Image {
                    asset: "perdido.png".to_owned(),
                },
            })
            .expect("añadir imagen");

        let dependencies = broken_dependencies(
            app.document.scene(),
            &app.assets.entries,
            &app.guid_index,
            &app.ui_document,
        );
        assert_eq!(dependencies.len(), 2);
        let prefab = dependencies
            .iter()
            .find(|dependency| {
                matches!(&dependency.target, DependencyTarget::Prefab(name) if name == "enemigo")
            })
            .expect("grupo de plantilla");
        let history = app.document.undo_len();

        let count = apply_dependency(&mut app, prefab, "ok.png").expect("reparar plantilla");

        assert_eq!(count, 1);
        assert_eq!(app.document.undo_len(), history + 1);
        assert_eq!(
            app.document.scene().prefabs[0].entities[0].components[0].asset_path(),
            Some("ok.png")
        );
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("perdido.png")
        );
    }

    #[test]
    fn a_missing_prefab_fails_without_touching_the_scene() {
        let mut app = app_with_document();
        app.assets.entries = vec![entry("ok.png", AssetKind::Image)];
        let mut template = SceneEntity::new(1);
        template.components.push(Component::Image {
            asset: "perdido.png".to_owned(),
        });
        app.document
            .apply(EditorCommand::SavePrefab {
                name: "enemigo".to_owned(),
                entities: vec![template],
            })
            .expect("guardar plantilla");
        let dependencies = broken_dependencies(
            app.document.scene(),
            &app.assets.entries,
            &app.guid_index,
            &app.ui_document,
        );
        app.document
            .apply(EditorCommand::DeletePrefab {
                name: "enemigo".to_owned(),
            })
            .expect("borrar plantilla");
        let before = app.document.scene().clone();
        let history = app.document.undo_len();

        let error =
            apply_dependency(&mut app, &dependencies[0], "ok.png").expect_err("sin plantilla");

        assert!(error.contains("ya no existe"));
        assert_eq!(app.document.scene(), &before);
        assert_eq!(app.document.undo_len(), history);
    }

    #[test]
    fn broken_ui_guids_need_a_loaded_index_and_group_widgets() {
        let id = guids::generate_guid(1);
        let broken = guids::generate_guid(2);
        let mut document = UiDocument::default();
        document.add(crate::ui::UiKind::Image);
        document.add(crate::ui::UiKind::Image);
        document.widgets[0].asset_guid = Some(broken.clone());
        document.widgets[1].asset_guid = Some(broken.clone());

        assert!(
            broken_dependencies(&Scene::new(), &[], &GuidIndex::default(), &document).is_empty()
        );

        let index = GuidIndex::from_pairs(&[("ok.png".to_owned(), id)], &GuidIndex::default());
        let dependencies = broken_dependencies(&Scene::new(), &[], &index, &document);
        assert_eq!(dependencies.len(), 1);
        assert_eq!(dependencies[0].target, DependencyTarget::Ui);
        assert_eq!(dependencies[0].expected, AssetKind::Image);
        assert_eq!(dependencies[0].reference, broken);
    }

    #[test]
    fn repairing_a_scene_group_is_one_undo_step_and_preserves_sprite_fields() {
        let mut app = app_with_document();
        app.assets.entries = vec![entry("ok.png", AssetKind::Image)];
        for id in [1, 2] {
            app.document
                .apply(EditorCommand::CreateEntity { id, name: None })
                .expect("crear entidad");
            app.document
                .apply(EditorCommand::AddComponent {
                    id,
                    component: Component::Sprite {
                        asset: "perdido.png".to_owned(),
                        meta: meta(),
                        animations: Vec::new(),
                    },
                })
                .expect("añadir sprite");
        }
        let dependencies = broken_dependencies(
            app.document.scene(),
            &app.assets.entries,
            &app.guid_index,
            &app.ui_document,
        );
        assert_eq!(dependencies.len(), 1);
        app.repair_choices
            .insert(dependencies[0].key.clone(), "ok.png".to_owned());
        let history = app.document.undo_len();

        let count = apply_dependency(&mut app, &dependencies[0], "ok.png").expect("reparar");

        assert_eq!(count, 2);
        assert_eq!(app.document.undo_len(), history + 1);
        assert!(app.repair_choices.is_empty());
        for entity in &app.document.scene().entities {
            let Component::Sprite { asset, meta, .. } = &entity.components[0] else {
                panic!("se esperaba un sprite");
            };
            assert_eq!(asset, "ok.png");
            assert_eq!(meta.frame_width, 16);
        }
    }

    #[test]
    fn a_locked_entity_cancels_the_whole_scene_repair() {
        let mut app = app_with_document();
        app.assets.entries = vec![entry("ok.png", AssetKind::Image)];
        app.document
            .apply(EditorCommand::CreateEntity { id: 1, name: None })
            .expect("crear entidad");
        app.document
            .apply(EditorCommand::AddComponent {
                id: 1,
                component: Component::Image {
                    asset: "perdido.png".to_owned(),
                },
            })
            .expect("añadir imagen");
        crate::editor_flags::set_locked(&mut app.entity_flags, 1, true);
        let dependencies = broken_dependencies(
            app.document.scene(),
            &app.assets.entries,
            &app.guid_index,
            &app.ui_document,
        );

        let error = apply_dependency(&mut app, &dependencies[0], "ok.png").expect_err("bloqueado");

        assert!(error.contains("bloqueada"));
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("perdido.png")
        );
    }

    #[test]
    fn repairing_ui_updates_every_widget_and_writes_the_sidecar() {
        let root = std::env::temp_dir().join(format!(
            "lunar_repair_ui_{}_{}",
            std::process::id(),
            guids::fresh_seed()
        ));
        fs::create_dir_all(&root).expect("temporal");
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.path = root.join("scene.json");
        app.assets.error = None;
        app.assets.entries = vec![entry("ok.png", AssetKind::Image)];
        let good = guids::generate_guid(10);
        let broken = guids::generate_guid(11);
        app.guid_index = GuidIndex::from_pairs(
            &[("ok.png".to_owned(), good.clone())],
            &GuidIndex::default(),
        );
        let mut document = UiDocument::default();
        document.add(crate::ui::UiKind::Image);
        document.add(crate::ui::UiKind::Image);
        document.widgets[0].asset_guid = Some(broken.clone());
        document.widgets[1].asset_guid = Some(broken.clone());
        app.ui_document = document;
        let dependencies = broken_dependencies(
            app.document.scene(),
            &app.assets.entries,
            &app.guid_index,
            &app.ui_document,
        );
        assert_eq!(dependencies.len(), 1);
        let undo = app.ui_undo.len();

        let count = apply_dependency(&mut app, &dependencies[0], "ok.png").expect("reparar UI");

        assert_eq!(count, 2);
        assert_eq!(app.ui_undo.len(), undo + 1);
        assert!(
            app.ui_document
                .widgets
                .iter()
                .all(|widget| widget.asset_guid.as_deref() == Some(good.as_str()))
        );
        let sidecar = crate::scripts::sidecar_path(&root.join("scene.json"), crate::ui::MAP_FILE);
        assert!(sidecar.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reindexing_guids_creates_meta_and_applies_the_old_path_alias() {
        let root = std::env::temp_dir().join(format!(
            "lunar_repair_guids_{}_{}",
            std::process::id(),
            guids::fresh_seed()
        ));
        fs::create_dir_all(&root).expect("temporal");
        let previous = guids::generate_guid(20);
        fs::write(root.join("new.png.meta"), guids::encode_meta(&previous)).expect("meta previo");
        fs::write(
            root.join(guids::INDEX_FILE),
            format!("{previous}=old.png\n"),
        )
        .expect("índice previo");
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.assets.root = root.clone();
        app.assets.error = None;
        app.assets.entries = vec![
            entry("new.png", AssetKind::Image),
            entry("other.png", AssetKind::Image),
        ];
        app.guid_index = GuidIndex::default();
        app.document = EditorDocument::new();
        app.document
            .apply(EditorCommand::CreateEntity { id: 1, name: None })
            .expect("crear entidad");
        app.document
            .apply(EditorCommand::AddComponent {
                id: 1,
                component: Component::Image {
                    asset: "old.png".to_owned(),
                },
            })
            .expect("añadir imagen");

        assert!(reindex_guids(&mut app));

        assert!(root.join("other.png.meta").exists());
        assert_eq!(app.guid_index.guid_for("new.png"), Some(previous.as_str()));
        let index = fs::read_to_string(root.join(guids::INDEX_FILE)).expect("índice");
        assert_eq!(
            guids::parse_index(&index)
                .get(&previous)
                .map(String::as_str),
            Some("new.png")
        );
        assert_eq!(
            app.document.scene().entities[0].components[0].asset_path(),
            Some("new.png")
        );
        assert!(app.status.contains("GUIDs revisados"));
        let _ = fs::remove_dir_all(&root);
    }
}
