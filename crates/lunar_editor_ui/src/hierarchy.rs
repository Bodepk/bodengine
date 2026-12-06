use std::collections::{HashMap, HashSet};

use egui::{Button, Color32, DragAndDrop, Sense, Ui, Vec2};
use lunar_editor::EditorCommand;
use lunar_scenes::Scene;

use crate::app::EditorApp;
use crate::assets::ENTITY_PAYLOAD_PREFIX;
use crate::file_picker::PickerMode;
use crate::helpers::{child_ids, root_ids};
use crate::tools::EntityTemplate;

/// Etiqueta de una entrada de «Abrir reciente»; las rutas ausentes se marcan
/// sin podarse para que el usuario decida cuándo quitarlas (E93).
fn recent_label(path: &str) -> String {
    if std::path::Path::new(path).exists() {
        path.to_owned()
    } else {
        format!("{path} (no encontrada)")
    }
}

pub(crate) fn toolbar_ui(app: &mut EditorApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.menu_button("Archivo", |ui| {
            if ui.button("Nuevo").clicked() {
                app.request_new();
                ui.close();
            }
            ui.separator();
            if ui.button("Abrir…").clicked() {
                app.request_open();
                ui.close();
            }
            let recent = app.recent.clone();
            ui.menu_button("Abrir reciente", |ui| {
                if recent.is_empty() {
                    ui.label("Sin escenas recientes");
                }
                let mut forget = None;
                for path in &recent {
                    ui.horizontal(|ui| {
                        let label = recent_label(path);
                        if ui.selectable_label(false, label).clicked() {
                            app.open_recent(path.clone());
                            ui.close();
                        }
                        if ui.small_button("Quitar").clicked() {
                            forget = Some(path.clone());
                        }
                    });
                }
                if let Some(path) = forget {
                    app.forget_recent(&path);
                }
                if !recent.is_empty() {
                    ui.separator();
                    if ui.button("Limpiar recientes").clicked() {
                        app.clear_recent();
                        ui.close();
                    }
                }
            });
            if ui.button("Elegir ruta…").clicked() {
                app.begin_picker(PickerMode::Open);
                ui.close();
            }
            ui.separator();
            if ui.button("Recargar desde disco").clicked() {
                app.request_reload();
                ui.close();
            }
            ui.separator();
            if ui.button("Guardar").clicked() {
                app.save();
                ui.close();
            }
            if ui.button("Guardar como…").clicked() {
                app.begin_save_as();
                ui.close();
            }
            ui.separator();
            ui.label("Ruta de escena");
            ui.add(
                egui::TextEdit::singleline(&mut app.path_text)
                    .hint_text("scene.json")
                    .desired_width(260.0),
            );
        });
        let has_selection = !app.document.selection().is_empty();
        ui.menu_button("Editar", |ui| {
            if ui
                .add_enabled(app.document.can_undo(), Button::new("Deshacer (Ctrl+Z)"))
                .clicked()
            {
                app.undo();
                ui.close();
            }
            if ui
                .add_enabled(app.document.can_redo(), Button::new("Rehacer (Ctrl+Y)"))
                .clicked()
            {
                app.redo();
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_selection, Button::new("Duplicar (Ctrl+D)"))
                .clicked()
            {
                app.duplicate_selected();
                ui.close();
            }
            if ui
                .add_enabled(has_selection, Button::new("Borrar (Supr)"))
                .clicked()
            {
                app.delete_selected();
                ui.close();
            }
        });
        ui.menu_button("Ver", |ui| {
            if ui.button("Historial").clicked() {
                app.show_history = !app.show_history;
                ui.close();
            }
            if ui.button("Validación de escena").clicked() {
                app.show_validation = !app.show_validation;
                app.run_validation();
                ui.close();
            }
            if ui.button("Entorno 3D").clicked() {
                app.show_environment = !app.show_environment;
                ui.close();
            }
            if ui.button("Timeline de animación").clicked() {
                app.show_timeline = !app.show_timeline;
                ui.close();
            }
            if ui.button("Editor de UI").clicked() {
                app.show_ui_editor = !app.show_ui_editor;
                ui.close();
            }
            if ui.button("Autoguardado y recuperación").clicked() {
                app.show_recovery = !app.show_recovery;
                ui.close();
            }
        });
        ui.separator();
        crate::canvas::view_mode_switch(app, ui);
        ui.separator();
        let scene_name = app.path.file_name().map_or_else(
            || "Sin escena".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        ui.label(scene_name)
            .on_hover_text(app.path.display().to_string());
        if app.document.is_dirty() {
            ui.colored_label(Color32::YELLOW, "●")
                .on_hover_text("Cambios sin guardar");
        }
        if app.scene_changed_on_disk() {
            let label = if app.document.is_dirty() {
                "⟳ Recargar desde disco (cambios sin guardar)"
            } else {
                "⟳ Recargar desde disco"
            };
            let warning = ui
                .button(label)
                .on_hover_text("El archivo de escena cambió fuera del editor; recarga para verlo");
            if warning.clicked() {
                app.request_reload();
            }
        }
    });
}

/// Ids visibles al filtrar: coincidencias y todos sus ancestros (E73).
/// `None` significa «sin filtro», que conserva el árbol completo.
#[must_use]
fn visible_hierarchy_ids(scene: &Scene, query: &str) -> Option<HashSet<u64>> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return None;
    }
    let parents: HashMap<u64, Option<u64>> = scene
        .entities
        .iter()
        .map(|entity| (entity.id, entity.parent))
        .collect();
    let mut visible = HashSet::new();
    for entity in &scene.entities {
        let name = entity.name.as_deref().unwrap_or("");
        let matches = name.to_ascii_lowercase().contains(&needle)
            || entity.id.to_string().contains(needle.as_str());
        if !matches {
            continue;
        }
        let mut current = Some(entity.id);
        while let Some(id) = current {
            // El guardia también evita bucles en escenas con padres corruptos.
            if !visible.insert(id) {
                break;
            }
            current = parents.get(&id).copied().flatten();
        }
    }
    Some(visible)
}

pub(crate) fn hierarchy_ui(app: &mut EditorApp, ui: &mut Ui) {
    ui.heading("Jerarquía");
    ui.add(
        egui::TextEdit::singleline(&mut app.hierarchy_query)
            .hint_text("Buscar…")
            .desired_width(160.0),
    );
    let has_selection = !app.document.selection().is_empty();
    ui.horizontal(|ui| {
        ui.menu_button("+ Crear", |ui| {
            ui.horizontal(|ui| {
                ui.label("Instancias:");
                ui.add(
                    egui::DragValue::new(&mut app.prefab_instance_count)
                        .range(1..=crate::prefabs::MAX_INSTANCE_COUNT),
                );
            });
            ui.separator();
            for template in EntityTemplate::ALL {
                if EntityTemplate::PRIMITIVES.contains(&template) {
                    continue;
                }
                if ui.button(template.label()).clicked() {
                    app.create_from_template(template);
                    ui.close();
                }
            }
            ui.menu_button("Primitivas 3D", |ui| {
                for template in EntityTemplate::PRIMITIVES {
                    if ui.button(template.label()).clicked() {
                        app.create_from_template(template);
                        ui.close();
                    }
                }
            });
            let prefabs = crate::prefabs::prefab_names(app.document.scene());
            if !prefabs.is_empty() {
                ui.separator();
                for name in prefabs {
                    let size = crate::prefabs::prefab_entity_count(app.document.scene(), &name);
                    ui.horizontal(|ui| {
                        if ui.button(format!("Instanciar: {name} ({size})")).clicked() {
                            app.instantiate_prefab(&name);
                            ui.close();
                        }
                        if ui.button("Aplicar").clicked() {
                            app.apply_prefab(&name);
                            ui.close();
                        }
                        if ui.button("Actualizar").clicked() {
                            app.update_prefab(&name);
                            ui.close();
                        }
                        if ui.button("Reconciliar").clicked() {
                            app.reconcile_prefab(&name);
                            ui.close();
                        }
                        if ui.button("×").clicked() {
                            app.delete_prefab(&name);
                            ui.close();
                        }
                    });
                }
            }
        });
        let can_paste = app.has_clipboard();
        ui.menu_button("Editar", |ui| {
            if ui
                .add_enabled(has_selection, Button::new("Duplicar (Ctrl+D)"))
                .clicked()
            {
                app.duplicate_selected();
                ui.close();
            }
            if ui
                .add_enabled(has_selection, Button::new("Copiar (Ctrl+C)"))
                .clicked()
            {
                app.copy_selected();
                ui.close();
            }
            if ui
                .add_enabled(has_selection, Button::new("Cortar (Ctrl+X)"))
                .clicked()
            {
                app.cut_selected();
                ui.close();
            }
            if ui
                .add_enabled(can_paste, Button::new("Pegar (Ctrl+V)"))
                .clicked()
            {
                app.paste_clipboard();
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_selection, Button::new("Borrar (Supr)"))
                .clicked()
            {
                app.delete_selected();
                ui.close();
            }
        });
    });
    egui::CollapsingHeader::new("Prefabs")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.prefab_name_buffer)
                        .hint_text("Nombre del prefab")
                        .desired_width(110.0),
                );
                if ui
                    .add_enabled(
                        has_selection && !app.prefab_name_buffer.trim().is_empty(),
                        Button::new("Guardar prefab"),
                    )
                    .clicked()
                {
                    let name = app.prefab_name_buffer.clone();
                    app.save_prefab(&name);
                }
            });
        });
    ui.separator();

    let visible = visible_hierarchy_ids(app.document.scene(), &app.hierarchy_query);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for id in root_ids(app.document.scene()) {
            entity_row(app, ui, id, 0, visible.as_ref());
        }
        let (root_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        handle_root_drop(app, ui, root_rect);
    });
}

fn entity_row(
    app: &mut EditorApp,
    ui: &mut Ui,
    id: u64,
    depth: usize,
    visible: Option<&HashSet<u64>>,
) {
    if visible.is_some_and(|ids| !ids.contains(&id)) {
        return;
    }
    let Some(entity) = app
        .document
        .scene()
        .entities
        .iter()
        .find(|entity| entity.id == id)
        .cloned()
    else {
        return;
    };
    let selected = app.document.selection().contains(&id);
    let hidden = app.entity_hidden(id);
    let locked = app.entity_locked(id);
    let indent = "    ".repeat(depth);
    let label = format!(
        "{indent}{}  #{id}",
        entity.name.unwrap_or_else(|| "—".to_owned())
    );
    ui.horizontal(|ui| {
        let text = if hidden {
            egui::RichText::new(label)
                .color(Color32::from_gray(130))
                .italics()
        } else {
            egui::RichText::new(label)
        };
        let response = ui.selectable_label(selected, text);

        if response.clicked() {
            let (ctrl, shift) = ui.input(|input| (input.modifiers.ctrl, input.modifiers.shift));
            app.select_clicked(id, ctrl, shift);
        }
        if response.drag_started() {
            DragAndDrop::set_payload(ui.ctx(), format!("{ENTITY_PAYLOAD_PREFIX}{id}"));
        }
        handle_entity_drop(app, ui, response.rect, id);

        let hide_label = if hidden { "Mostrar" } else { "Ocultar" };
        if ui
            .small_button(hide_label)
            .on_hover_text("Oculta la entidad en los viewports y en el encuadre")
            .clicked()
        {
            app.toggle_entity_hidden(id);
        }
        let lock_label = if locked { "Desbloquear" } else { "Bloquear" };
        if ui
            .small_button(lock_label)
            .on_hover_text("Impide editar la entidad desde comandos y gizmos")
            .clicked()
        {
            app.toggle_entity_locked(id);
        }
    });

    for child in child_ids(app.document.scene(), id) {
        entity_row(app, ui, child, depth + 1, visible);
    }
}

fn payload_source(ui: &Ui) -> Option<u64> {
    let payload = DragAndDrop::payload::<String>(ui.ctx())?;
    let source = payload.strip_prefix(ENTITY_PAYLOAD_PREFIX)?;
    let id = source.parse::<u64>().ok()?;
    DragAndDrop::clear_payload(ui.ctx());
    Some(id)
}

fn handle_entity_drop(app: &mut EditorApp, ui: &Ui, rect: egui::Rect, target: u64) {
    if !ui.input(|input| input.pointer.any_released()) {
        return;
    }
    let Some(pointer) = ui.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    if !rect.contains(pointer) {
        return;
    }
    let Some(source) = payload_source(ui) else {
        return;
    };
    if source == target {
        return;
    }
    let relative = (pointer.y - rect.min.y) / rect.height();
    if relative < 0.25 || relative > 0.75 {
        let index = app
            .document
            .scene()
            .entities
            .iter()
            .position(|entity| entity.id == target)
            .unwrap_or(0);
        let destination = if relative < 0.25 { index } else { index + 1 };
        app.apply(EditorCommand::MoveEntity {
            id: source,
            to: destination,
        });
    } else {
        app.apply(EditorCommand::SetParent {
            id: source,
            parent: Some(target),
        });
    }
}

fn handle_root_drop(app: &mut EditorApp, ui: &Ui, rect: egui::Rect) {
    if !ui.input(|input| input.pointer.any_released()) {
        return;
    }
    let Some(pointer) = ui.input(|input| input.pointer.latest_pos()) else {
        return;
    };
    if !rect.contains(pointer) {
        return;
    }
    let Some(source) = payload_source(ui) else {
        return;
    };
    app.apply(EditorCommand::SetParent {
        id: source,
        parent: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};
    use lunar_editor::EditorDocument;

    #[test]
    fn the_hierarchy_exposes_the_edit_menu() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            ..Default::default()
        };
        let mut first = ctx.run_pass(input.clone(), |ctx| {
            egui::Window::new("Jerarquía").show(ctx, |ui| hierarchy_ui(&mut app, ui));
        });
        first.textures_delta.clear();
        let mut output = ctx.run_pass(input, |ctx| {
            egui::Window::new("Jerarquía").show(ctx, |ui| hierarchy_ui(&mut app, ui));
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
        assert!(texts.iter().any(|text| text == "Editar"), "{texts:?}");
        assert!(texts.iter().any(|text| text == "Prefabs"), "{texts:?}");
    }

    fn hierarchy_app() -> EditorApp {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        for (id, name) in [(1, "Raíz"), (2, "Héroe"), (3, "Enemigo")] {
            app.document
                .apply(EditorCommand::CreateEntity {
                    id,
                    name: Some(name.to_owned()),
                })
                .expect("crear entidad");
        }
        for child in [2, 3] {
            app.document
                .apply(EditorCommand::SetParent {
                    id: child,
                    parent: Some(1),
                })
                .expect("fijar padre");
        }
        app
    }

    #[test]
    fn recent_labels_mark_missing_paths_without_hiding_them() {
        let existing = std::env::temp_dir().join("lunar-recent-label.json");
        std::fs::write(&existing, "{}").unwrap();
        let text = existing.to_string_lossy().into_owned();
        assert_eq!(recent_label(&text), text);
        let missing = format!("{text}.missing");
        assert_eq!(recent_label(&missing), format!("{missing} (no encontrada)"));
        let _ = std::fs::remove_file(&existing);
    }

    #[test]
    fn hierarchy_filter_keeps_ancestors_of_matches() {
        let app = hierarchy_app();
        assert!(visible_hierarchy_ids(app.document.scene(), "").is_none());

        let by_name = visible_hierarchy_ids(app.document.scene(), "ROE").expect("filtro");
        assert!(by_name.contains(&1));
        assert!(by_name.contains(&2));
        assert!(!by_name.contains(&3));

        let by_id = visible_hierarchy_ids(app.document.scene(), "3").expect("filtro");
        assert!(by_id.contains(&1));
        assert!(by_id.contains(&3));
        assert!(!by_id.contains(&2));
    }

    #[test]
    fn hierarchy_search_hides_non_matching_rows_without_mutating_the_document() {
        let ctx = egui::Context::default();
        let mut app = hierarchy_app();
        app.hierarchy_query = "héroe".to_owned();
        let before = app.document.scene().clone();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            ..Default::default()
        };
        let mut first = ctx.run_pass(input.clone(), |ctx| {
            egui::Window::new("Jerarquía").show(ctx, |ui| hierarchy_ui(&mut app, ui));
        });
        first.textures_delta.clear();
        let mut output = ctx.run_pass(input, |ctx| {
            egui::Window::new("Jerarquía").show(ctx, |ui| hierarchy_ui(&mut app, ui));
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
        assert!(texts.iter().any(|text| text.contains("Raíz")), "{texts:?}");
        assert!(texts.iter().any(|text| text.contains("Héroe")), "{texts:?}");
        assert!(
            !texts.iter().any(|text| text.contains("Enemigo")),
            "{texts:?}"
        );
        assert_eq!(app.document.scene(), &before);
    }
}
