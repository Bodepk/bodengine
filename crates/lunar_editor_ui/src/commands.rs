//! Selección y comandos básicos de entidades (E12/E13, ADR-092).
//!
//! Son operaciones del frente: delegan siempre en `EditorApp::apply` para que
//! la mutación pase por validación, historial y sincronización. No contienen
//! preferencias, GPU ni acceso a la bridge.

use lunar_editor::EditorCommand;

use crate::app::EditorApp;
use crate::helpers::{
    duplicate_pairs, hierarchy_ids, range_ids, remap_for_paste, selection_entities,
    toggle_selection, union_selection,
};

/// Selección compartida por jerarquía, lienzo 2D y vista 3D (E12): el clic
/// normal reemplaza, Ctrl alterna y Shift amplía el rango desde el ancla.
pub(crate) fn select_clicked(app: &mut EditorApp, id: u64, ctrl: bool, shift: bool) {
    if shift {
        let range = app
            .selection_anchor
            .and_then(|anchor| {
                let ordered = hierarchy_ids(app.document.scene());
                let range = range_ids(&ordered, anchor, id);
                (!range.is_empty()).then_some(range)
            })
            .unwrap_or_else(|| vec![id]);
        let next = union_selection(app.document.selection(), &range);
        app.document.select(&next);
        return;
    }
    if ctrl {
        let next = toggle_selection(app.document.selection(), id, true);
        app.document.select(&next);
    } else {
        app.document.select(&[id]);
    }
    app.selection_anchor = Some(id);
}

/// Limpia la selección y su ancla para que un Shift posterior no herede un
/// rango de otra escena.
pub(crate) fn clear_selection(app: &mut EditorApp) {
    app.document.select(&[]);
    app.selection_anchor = None;
}

pub(crate) fn delete_selected(app: &mut EditorApp) {
    if !app.ensure_editable() {
        return;
    }
    let ids = app.document.selection().to_vec();
    if !ids.is_empty() {
        app.apply(EditorCommand::DeleteEntities { ids });
    }
}

/// Duplica toda la selección en un único comando atómico (E13).
pub(crate) fn duplicate_selected(app: &mut EditorApp) {
    if !app.ensure_editable() {
        return;
    }
    let ids = app.document.selection().to_vec();
    if ids.is_empty() {
        app.set_status("Selecciona una entidad para duplicar");
        return;
    }
    let copies = duplicate_pairs(app.document.scene(), &ids);
    let count = copies.len();
    let history = app.document.undo_len();
    app.apply(EditorCommand::DuplicateEntities {
        copies,
        suffix: " copia".to_owned(),
    });
    if app.document.undo_len() > history {
        app.set_status(format!("Duplicadas {count} entidad(es)"));
    }
}

/// Copia la selección al portapapeles sin tocar el documento ni el historial.
pub(crate) fn copy_selected(app: &mut EditorApp) {
    if !app.ensure_editable() {
        return;
    }
    let ids = app.document.selection().to_vec();
    if ids.is_empty() {
        app.set_status("Selecciona una entidad para copiar");
        return;
    }
    app.clipboard = selection_entities(app.document.scene(), &ids);
    app.set_status(format!("Copiadas {} entidad(es)", app.clipboard.len()));
}

/// Copia y borra en un solo paso de undo (E13).
pub(crate) fn cut_selected(app: &mut EditorApp) {
    if !app.ensure_editable() {
        return;
    }
    let ids = app.document.selection().to_vec();
    if ids.is_empty() {
        app.set_status("Selecciona una entidad para cortar");
        return;
    }
    app.clipboard = selection_entities(app.document.scene(), &ids);
    let count = app.clipboard.len();
    let history = app.document.undo_len();
    app.apply(EditorCommand::DeleteEntities { ids });
    if app.document.undo_len() > history {
        app.set_status(format!("Cortadas {count} entidad(es)"));
    }
}

/// Pega el portapapeles con ids nuevos en un solo paso de undo (E13).
pub(crate) fn paste_clipboard(app: &mut EditorApp) {
    if !app.ensure_editable() {
        return;
    }
    if app.clipboard.is_empty() {
        app.set_status("Portapapeles vacío");
        return;
    }
    let entities = remap_for_paste(&app.clipboard, app.document.scene());
    let count = entities.len();
    let history = app.document.undo_len();
    app.apply(EditorCommand::PasteEntities { entities });
    if app.document.undo_len() > history {
        app.set_status(format!("Pegadas {count} entidad(es)"));
    }
}

#[must_use]
pub(crate) fn has_clipboard(app: &EditorApp) -> bool {
    !app.clipboard.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;
    use lunar_editor::EditorDocument;

    fn app_with_entities() -> EditorApp {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::new();
        for id in 1..=3 {
            app.document
                .apply(EditorCommand::CreateEntity {
                    id,
                    name: Some(format!("E{id}")),
                })
                .expect("crear entidad");
        }
        app
    }

    #[test]
    fn selection_keeps_anchor_and_shift_range() {
        let mut app = app_with_entities();
        select_clicked(&mut app, 1, false, false);
        assert_eq!(app.document.selection(), &[1]);
        assert_eq!(app.selection_anchor, Some(1));

        select_clicked(&mut app, 3, false, true);
        assert_eq!(app.document.selection(), &[1, 2, 3]);
        assert_eq!(app.selection_anchor, Some(1));

        clear_selection(&mut app);
        assert!(app.document.selection().is_empty());
        assert_eq!(app.selection_anchor, None);
    }

    #[test]
    fn clipboard_round_trip_uses_new_ids() {
        let mut app = app_with_entities();
        select_clicked(&mut app, 2, false, false);
        select_clicked(&mut app, 3, true, false);
        let before = app.document.scene().clone();
        copy_selected(&mut app);
        assert_eq!(app.document.scene(), &before);
        assert!(has_clipboard(&app));
        assert_eq!(app.clipboard.len(), 2);

        clear_selection(&mut app);
        paste_clipboard(&mut app);
        let scene = app.document.scene();
        assert_eq!(scene.entities.len(), 5);
        assert!(scene.entities.iter().skip(3).all(|entity| entity.id > 3));
        assert!(has_clipboard(&app));
    }
}
