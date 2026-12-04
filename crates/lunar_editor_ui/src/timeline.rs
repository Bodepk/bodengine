//! Timeline de clips de sprites del editor (E42, ADR-042; edición en ADR-060).
//!
//! La selección del fotograma es pura: recibe un clip y un tiempo, y no toca la
//! escena ni el reloj del runtime. La GUI muestra y edita el estado en memoria
//! de [`TimelineState`], pero toda escritura en la escena pasa por
//! `EditorApp::apply` y su historial.

use egui::{Button, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use lunar_editor::EditorCommand;
use lunar_scenes::{AnimationClip, Component, Scene, SpriteMeta};

use crate::app::EditorApp;

/// Estado de la ventana de timeline. El clip y el tiempo se persisten al
/// pausar (E94, ADR-105); la reproducción y el borrador son transitorios.
#[derive(Debug, Clone)]
pub(crate) struct TimelineState {
    pub(crate) clip: usize,
    pub(crate) elapsed: f32,
    pub(crate) playing: bool,
    /// Texto del nombre mientras se edita; se consume al perder el foco.
    pub(crate) draft_name: String,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            clip: 0,
            elapsed: 0.0,
            playing: false,
            draft_name: String::new(),
        }
    }
}

/// Duración de un clip. Sin fotogramas o con `fps` inválido, es cero.
#[must_use]
pub(crate) fn duration(clip: &AnimationClip) -> f32 {
    if clip.frames.is_empty() || !clip.fps.is_finite() || clip.fps <= 0.0 {
        0.0
    } else {
        clip.frames.len() as f32 / clip.fps
    }
}

/// Posición dentro de `clip.frames` para un instante dado.
#[must_use]
pub(crate) fn position(clip: &AnimationClip, elapsed: f32) -> usize {
    let length = clip.frames.len();
    if length == 0 || !elapsed.is_finite() || elapsed <= 0.0 || duration(clip) <= 0.0 {
        return 0;
    }
    let frame = (elapsed * clip.fps) as usize;
    if clip.looping {
        frame % length
    } else {
        frame.min(length - 1)
    }
}

/// Índice de celda de la hoja que corresponde al instante dado.
#[must_use]
pub(crate) fn frame_at(clip: &AnimationClip, elapsed: f32) -> usize {
    clip.frames
        .get(position(clip, elapsed))
        .map_or(0, |frame| (*frame) as usize)
}

/// Avanza el reloj de la timeline con el delta de la GUI.
pub(crate) fn advance(state: &mut TimelineState, dt: f32, clip: &AnimationClip) {
    if !state.playing || !dt.is_finite() || dt <= 0.0 {
        return;
    }
    let total = duration(clip);
    if total <= 0.0 {
        return;
    }
    state.elapsed += dt;
    if !state.elapsed.is_finite() || state.elapsed < 0.0 {
        state.elapsed = 0.0;
    } else if clip.looping {
        state.elapsed %= total;
    } else {
        state.elapsed = state.elapsed.min(total);
    }
}

/// Indica si todos los fotogramas del clip caben en la hoja.
#[must_use]
pub(crate) fn valid_clip(clip: &AnimationClip, meta: SpriteMeta) -> bool {
    meta.frame_count() > 0 && clip.frames.iter().all(|frame| *frame < meta.frame_count())
}

/// Sprite de la entidad seleccionada, con el índice de su componente (ADR-060).
#[must_use]
pub(crate) fn selected_sprite(
    scene: &Scene,
    id: u64,
) -> Option<(usize, SpriteMeta, Vec<AnimationClip>)> {
    let entity = scene.entities.iter().find(|entity| entity.id == id)?;
    entity
        .components
        .iter()
        .enumerate()
        .find_map(|(index, component)| match component {
            Component::Sprite {
                meta, animations, ..
            } => Some((index, *meta, animations.clone())),
            _ => None,
        })
}

/// Clips de la entidad seleccionada. Un sprite sin clips también cuenta, para
/// poder crear el primero desde la timeline (ADR-060).
#[must_use]
pub(crate) fn selected_clips(scene: &Scene, id: u64) -> Option<(SpriteMeta, Vec<AnimationClip>)> {
    selected_sprite(scene, id).map(|(_, meta, animations)| (meta, animations))
}

/// Clip inicial con nombre único y valores válidos para el esquema v2.
#[must_use]
pub(crate) fn new_clip(meta: SpriteMeta, animations: &[AnimationClip]) -> AnimationClip {
    let mut ordinal = animations.len() + 1;
    let name = loop {
        let candidate = format!("clip {ordinal}");
        if animations.iter().all(|clip| clip.name != candidate) {
            break candidate;
        }
        ordinal += 1;
    };
    let fps = if meta.fps.is_finite() && meta.fps > 0.0 {
        meta.fps
    } else {
        8.0
    };
    AnimationClip {
        name,
        frames: vec![0],
        fps,
        looping: true,
    }
}

/// Sustituye un clip conservando el orden de los demás.
#[must_use]
pub(crate) fn replace_clip(
    animations: &[AnimationClip],
    index: usize,
    clip: AnimationClip,
) -> Vec<AnimationClip> {
    let mut next = animations.to_vec();
    if let Some(slot) = next.get_mut(index) {
        *slot = clip;
    }
    next
}

/// Copia un clip con nombre único dentro de `clips` (E95, ADR-106).
///
/// Conserva fotogramas, `fps` y bucle. Los nombres candidatos son
/// «<nombre> copia», «<nombre> copia 2», etc.; un nombre vacío usa «clip».
#[must_use]
pub(crate) fn duplicate_clip(clip: &AnimationClip, clips: &[AnimationClip]) -> AnimationClip {
    let base = if clip.name.trim().is_empty() {
        "clip"
    } else {
        clip.name.trim()
    };
    let mut ordinal = 1;
    let name = loop {
        let candidate = if ordinal == 1 {
            format!("{base} copia")
        } else {
            format!("{base} copia {ordinal}")
        };
        if clips.iter().all(|entry| entry.name != candidate) {
            break candidate;
        }
        ordinal += 1;
    };
    AnimationClip {
        name,
        ..clip.clone()
    }
}

/// Copia un clip para pegarlo en otro sprite con nombre único (E99, ADR-111).
///
/// Reutiliza el esquema de nombres de [`duplicate_clip`] y no consume ni muta
/// el portapapeles.
#[must_use]
pub(crate) fn pasted_clip(clip: &AnimationClip, clips: &[AnimationClip]) -> AnimationClip {
    duplicate_clip(clip, clips)
}

/// Indica si un clip se puede pegar en una hoja con este `SpriteMeta`: debe
/// tener fotogramas y todos deben caber en la rejilla (E99, ADR-111).
#[must_use]
pub(crate) fn can_paste(clip: &AnimationClip, meta: SpriteMeta) -> bool {
    !clip.frames.is_empty() && valid_clip(clip, meta)
}

/// Reordena un clip; índices fuera de rango o iguales no cambian nada
/// (E95, ADR-106). No muta la escena.
#[must_use]
pub(crate) fn move_clip(clips: &[AnimationClip], from: usize, to: usize) -> Vec<AnimationClip> {
    let mut next = clips.to_vec();
    if from == to || from >= next.len() || to >= next.len() {
        return next;
    }
    let clip = next.remove(from);
    next.insert(to, clip);
    next
}

/// Alterna una celda en el clip. Nunca devuelve un clip sin fotogramas.
#[must_use]
pub(crate) fn toggle_frame(clip: &AnimationClip, cell: u32) -> Option<AnimationClip> {
    let mut next = clip.clone();
    if let Some(position) = next.frames.iter().position(|frame| *frame == cell) {
        if next.frames.len() == 1 {
            return None;
        }
        next.frames.remove(position);
    } else {
        next.frames.push(cell);
    }
    Some(next)
}

/// Instante en el que empieza una celda dentro del clip, si aparece en él.
#[must_use]
pub(crate) fn elapsed_for_cell(clip: &AnimationClip, cell: u32) -> Option<f32> {
    if !clip.fps.is_finite() || clip.fps <= 0.0 {
        return None;
    }
    clip.frames
        .iter()
        .position(|frame| *frame == cell)
        .map(|position| position as f32 / clip.fps)
}

/// Celda de la hoja bajo el puntero dentro de la rejilla de la timeline.
#[must_use]
pub(crate) fn cell_at(rect: Rect, columns: u32, rows: u32, pointer: Pos2) -> Option<u32> {
    if !rect.contains(pointer) || columns == 0 || rows == 0 {
        return None;
    }
    let column = ((pointer.x - rect.min.x) / rect.width() * columns as f32) as u32;
    let row = ((pointer.y - rect.min.y) / rect.height() * rows as f32) as u32;
    if column < columns && row < rows {
        Some(row * columns + column)
    } else {
        None
    }
}

/// Envía una edición al documento con etiqueta de historial estable (ADR-060).
fn apply_animations(
    app: &mut EditorApp,
    id: u64,
    index: usize,
    animations: Vec<AnimationClip>,
) -> bool {
    app.timeline_state.playing = false;
    match app.try_apply(EditorCommand::SetAnimationClips {
        id,
        index,
        animations,
    }) {
        Ok(()) => true,
        Err(error) => {
            app.set_status(format!("No se pudo editar la animación: {error}"));
            false
        }
    }
}

/// Envía una edición de la hoja al documento con etiqueta de historial estable
/// (E91, ADR-101).
fn apply_meta(app: &mut EditorApp, id: u64, index: usize, meta: SpriteMeta) -> bool {
    app.timeline_state.playing = false;
    match app.try_apply(EditorCommand::SetSpriteMeta { id, index, meta }) {
        Ok(()) => true,
        Err(error) => {
            app.set_status(format!("No se pudo editar la hoja de sprites: {error}"));
            false
        }
    }
}

impl EditorApp {
    /// Copia el clip seleccionado al portapapeles transitorio (E99, ADR-111).
    pub(crate) fn copy_selected_clip(&mut self) -> bool {
        let Some(id) = self.document.selection().first().copied() else {
            self.set_status("Selecciona una entidad con un sprite animado");
            return false;
        };
        let Some((_, _, clips)) = selected_sprite(self.document.scene(), id) else {
            self.set_status("La entidad seleccionada no tiene un sprite");
            return false;
        };
        let Some(clip) = clips.get(self.timeline_state.clip).cloned() else {
            self.set_status("No hay ningún clip seleccionado");
            return false;
        };
        self.set_status(format!("Clip «{}» copiado", clip.name));
        self.clipboard_clip = Some(clip);
        true
    }

    /// Pega el clip copiado después del seleccionado en el sprite actual.
    /// Rechaza clips que no caben en la hoja de destino (E99, ADR-111).
    pub(crate) fn paste_clip(&mut self) -> bool {
        let Some(source) = self.clipboard_clip.clone() else {
            self.set_status("No hay ningún clip copiado");
            return false;
        };
        let Some(id) = self.document.selection().first().copied() else {
            self.set_status("Selecciona una entidad con un sprite animado");
            return false;
        };
        let Some((component_index, meta, clips)) = selected_sprite(self.document.scene(), id)
        else {
            self.set_status("La entidad seleccionada no tiene un sprite");
            return false;
        };
        let pasted = pasted_clip(&source, &clips);
        if !can_paste(&pasted, meta) {
            self.set_status("El clip pegado no cabe en la hoja de sprites de esta entidad");
            return false;
        }
        let selected = self.timeline_state.clip.min(clips.len().saturating_sub(1));
        let insert = if clips.is_empty() { 0 } else { selected + 1 };
        let mut next = clips;
        next.insert(insert, pasted.clone());
        if apply_animations(self, id, component_index, next) {
            self.timeline_state.clip = insert;
            self.timeline_state.elapsed = 0.0;
            self.timeline_state.draft_name.clear();
            self.set_status(format!("Clip «{}» pegado", pasted.name));
            true
        } else {
            false
        }
    }
}

/// Dibuja la ventana de timeline y envía las ediciones al historial.
pub(crate) fn timeline_ui(app: &mut EditorApp, ui: &mut Ui) {
    ui.heading("Timeline de animación");
    let Some(id) = app.document.selection().first().copied() else {
        ui.label("Selecciona una entidad con un sprite animado.");
        return;
    };
    let Some((component_index, meta, clips)) = selected_sprite(app.document.scene(), id) else {
        ui.label("La entidad seleccionada no tiene un sprite.");
        return;
    };

    let mut meta_draft = meta;
    let mut meta_changed = false;
    ui.horizontal(|ui| {
        ui.label("Hoja");
        meta_changed |= ui
            .add(
                egui::DragValue::new(&mut meta_draft.frame_width)
                    .range(1..=4096)
                    .prefix("ancho ")
                    .update_while_editing(false),
            )
            .changed();
        meta_changed |= ui
            .add(
                egui::DragValue::new(&mut meta_draft.frame_height)
                    .range(1..=4096)
                    .prefix("alto ")
                    .update_while_editing(false),
            )
            .changed();
    });
    ui.horizontal(|ui| {
        meta_changed |= ui
            .add(
                egui::DragValue::new(&mut meta_draft.columns)
                    .range(1..=256)
                    .prefix("cols ")
                    .update_while_editing(false),
            )
            .changed();
        meta_changed |= ui
            .add(
                egui::DragValue::new(&mut meta_draft.rows)
                    .range(1..=256)
                    .prefix("filas ")
                    .update_while_editing(false),
            )
            .changed();
        meta_changed |= ui
            .add(
                egui::DragValue::new(&mut meta_draft.fps)
                    .speed(0.1)
                    .range(0.0..=60.0)
                    .prefix("fps hoja ")
                    .update_while_editing(false),
            )
            .changed();
    });
    if meta_changed {
        let next = SpriteMeta {
            frame_width: meta_draft.frame_width.max(1),
            frame_height: meta_draft.frame_height.max(1),
            columns: meta_draft.columns.max(1),
            rows: meta_draft.rows.max(1),
            fps: meta_draft.fps.max(0.0),
            looping: meta.looping,
        };
        if apply_meta(app, id, component_index, next) {
            return;
        }
    }
    if !clips.is_empty() && app.timeline_state.clip >= clips.len() {
        app.timeline_state.clip = 0;
        app.timeline_state.elapsed = 0.0;
        app.timeline_state.draft_name.clear();
    }

    let mut edited = false;
    ui.horizontal(|ui| {
        if ui.button("+ Clip").clicked() {
            let mut next = clips.clone();
            next.push(new_clip(meta, &next));
            if apply_animations(app, id, component_index, next) {
                app.timeline_state.clip = clips.len();
                app.timeline_state.elapsed = 0.0;
                app.timeline_state.draft_name.clear();
                edited = true;
            }
        }
        if ui.button("- Clip").clicked() && !clips.is_empty() {
            let removing = app.timeline_state.clip.min(clips.len() - 1);
            let mut next = clips.clone();
            next.remove(removing);
            let selected = removing.min(next.len().saturating_sub(1));
            if apply_animations(app, id, component_index, next) {
                app.timeline_state.clip = selected;
                app.timeline_state.elapsed = 0.0;
                app.timeline_state.draft_name.clear();
                edited = true;
            }
        }
        let selected = app.timeline_state.clip.min(clips.len().saturating_sub(1));
        let has_clip = !clips.is_empty();
        if ui.add_enabled(has_clip, Button::new("Duplicar")).clicked() {
            let copy = duplicate_clip(&clips[selected], &clips);
            let mut next = clips.clone();
            next.insert(selected + 1, copy);
            if apply_animations(app, id, component_index, next) {
                app.timeline_state.clip = selected + 1;
                app.timeline_state.elapsed = 0.0;
                app.timeline_state.draft_name.clear();
                edited = true;
            }
        }
        if ui.add_enabled(selected > 0, Button::new("Subir")).clicked() {
            let next = move_clip(&clips, selected, selected - 1);
            if apply_animations(app, id, component_index, next) {
                app.timeline_state.clip = selected - 1;
                app.timeline_state.elapsed = 0.0;
                app.timeline_state.draft_name.clear();
                edited = true;
            }
        }
        if ui
            .add_enabled(selected + 1 < clips.len(), Button::new("Bajar"))
            .clicked()
        {
            let next = move_clip(&clips, selected, selected + 1);
            if apply_animations(app, id, component_index, next) {
                app.timeline_state.clip = selected + 1;
                app.timeline_state.elapsed = 0.0;
                app.timeline_state.draft_name.clear();
                edited = true;
            }
        }
        if ui.add_enabled(has_clip, Button::new("Copiar")).clicked() {
            app.copy_selected_clip();
        }
        if ui
            .add_enabled(app.clipboard_clip.is_some(), Button::new("Pegar"))
            .clicked()
        {
            edited = app.paste_clip();
        }
    });
    if edited {
        return;
    }

    let clip_index = app.timeline_state.clip;
    let Some(clip) = clips.get(clip_index).cloned() else {
        ui.label("Sin clips. Pulsa «+ Clip» para crear el primero.");
        return;
    };
    if app.timeline_state.draft_name.is_empty() {
        app.timeline_state.draft_name = clip.name.clone();
    }

    egui::ComboBox::from_label("Clip")
        .selected_text(clip.name.clone())
        .show_ui(ui, |ui| {
            for (index, candidate) in clips.iter().enumerate() {
                if ui
                    .selectable_label(index == clip_index, candidate.name.clone())
                    .clicked()
                {
                    app.timeline_state.clip = index;
                    app.timeline_state.elapsed = 0.0;
                    app.timeline_state.playing = false;
                    app.timeline_state.draft_name.clear();
                }
            }
        });
    if app.timeline_state.clip != clip_index {
        return;
    }

    let mut name_focused = false;
    ui.horizontal(|ui| {
        ui.label("Nombre");
        let response = ui.add(
            egui::TextEdit::singleline(&mut app.timeline_state.draft_name).desired_width(160.0),
        );
        name_focused = response.has_focus();
        let enter = name_focused && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if response.lost_focus() || enter {
            let next_name = app.timeline_state.draft_name.trim().to_owned();
            if next_name.is_empty() {
                app.set_status("El nombre del clip no puede estar vacío");
                app.timeline_state.draft_name = clip.name.clone();
            } else if next_name != clip.name {
                let next_clip = AnimationClip {
                    name: next_name.clone(),
                    ..clip.clone()
                };
                if apply_animations(
                    app,
                    id,
                    component_index,
                    replace_clip(&clips, clip_index, next_clip),
                ) {
                    app.timeline_state.draft_name = next_name;
                    edited = true;
                } else {
                    app.timeline_state.draft_name = clip.name.clone();
                }
            }
        }
    });
    if edited {
        return;
    }

    ui.horizontal(|ui| {
        let mut fps = clip.fps;
        if !edited
            && ui
                .add(
                    egui::DragValue::new(&mut fps)
                        .speed(0.1)
                        .range(0.0..=60.0)
                        .prefix("fps "),
                )
                .changed()
        {
            let next_clip = AnimationClip {
                fps,
                ..clip.clone()
            };
            edited = apply_animations(
                app,
                id,
                component_index,
                replace_clip(&clips, clip_index, next_clip),
            );
        }
        if !edited {
            let mut looping = clip.looping;
            if ui.checkbox(&mut looping, "Bucle").changed() {
                let next_clip = AnimationClip {
                    looping,
                    ..clip.clone()
                };
                edited = apply_animations(
                    app,
                    id,
                    component_index,
                    replace_clip(&clips, clip_index, next_clip),
                );
            }
        }
    });
    if edited {
        return;
    }

    ui.horizontal(|ui| {
        let label = if app.timeline_state.playing {
            "⏸ Pausa"
        } else {
            "▶ Reproducir"
        };
        if ui.button(label).clicked() && duration(&clip) > 0.0 {
            app.timeline_state.playing = !app.timeline_state.playing;
        }
        if ui.button("Reiniciar").clicked() {
            app.timeline_state.elapsed = 0.0;
            app.timeline_state.playing = false;
        }
    });
    let total = duration(&clip);
    if ui
        .add(
            egui::Slider::new(&mut app.timeline_state.elapsed, 0.0..=total.max(0.0))
                .text("Tiempo (s)"),
        )
        .changed()
    {
        app.timeline_state.playing = false;
    }
    let frame = frame_at(&clip, app.timeline_state.elapsed);
    ui.label(format!(
        "Fotograma {frame} · celda {} de {} · posición {}/{}",
        frame + 1,
        meta.frame_count(),
        position(&clip, app.timeline_state.elapsed) + 1,
        clip.frames.len()
    ));
    if !valid_clip(&clip, meta) {
        ui.colored_label(Color32::YELLOW, "Hay fotogramas fuera de la hoja");
    }
    ui.label("Clic: alternar celda · arrastrar: mover el tiempo");

    let columns = meta.columns.max(1);
    let rows = meta.rows.max(1);
    let width = ui.available_width().min(260.0);
    let height = (width * rows as f32 / columns as f32).clamp(24.0, 260.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    if let Some(pointer) = response.hover_pos().filter(|point| rect.contains(*point))
        && let Some(cell) = cell_at(rect, columns, rows, pointer)
        && cell < meta.frame_count()
    {
        if response.dragged() {
            if let Some(elapsed) = elapsed_for_cell(&clip, cell) {
                app.timeline_state.elapsed = elapsed;
                app.timeline_state.playing = false;
            }
        } else if response.clicked() {
            match toggle_frame(&clip, cell) {
                Some(next_clip) => {
                    edited = apply_animations(
                        app,
                        id,
                        component_index,
                        replace_clip(&clips, clip_index, next_clip),
                    );
                }
                None => app.set_status("Un clip necesita al menos un fotograma"),
            }
        }
    }
    if edited {
        return;
    }

    for index in 0..meta.frame_count() {
        let column = index % columns;
        let row = index / columns;
        let cell = Rect::from_min_size(
            Pos2::new(
                rect.min.x + column as f32 * rect.width() / columns as f32,
                rect.min.y + row as f32 * rect.height() / rows as f32,
            ),
            Vec2::new(rect.width() / columns as f32, rect.height() / rows as f32),
        );
        let color = if index as usize == frame {
            Color32::from_rgb(60, 140, 80)
        } else if clip.frames.contains(&index) {
            Color32::from_rgb(40, 90, 55)
        } else {
            Color32::from_gray(48)
        };
        ui.painter().rect_filled(cell, 0.0, color);
        ui.painter().rect_stroke(
            cell,
            0.0,
            Stroke::new(1.0, Color32::GRAY),
            egui::StrokeKind::Middle,
        );
    }

    if !name_focused && app.timeline_state.draft_name != clip.name {
        app.timeline_state.draft_name = clip.name.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};
    use lunar_editor::EditorDocument;
    use lunar_scenes::SceneEntity;

    fn clip(frames: &[u32], fps: f32, looping: bool) -> AnimationClip {
        AnimationClip {
            name: "caminar".to_owned(),
            frames: frames.to_vec(),
            fps,
            looping,
        }
    }

    #[test]
    fn frame_selection_loops_and_clamps() {
        let looping = clip(&[1, 2, 3], 4.0, true);
        assert_eq!(position(&looping, 0.0), 0);
        assert_eq!(frame_at(&looping, 0.3), 2);
        assert_eq!(frame_at(&looping, 0.9), 1);
        let once = clip(&[4, 5], 2.0, false);
        assert_eq!(frame_at(&once, 2.0), 5);
        assert_eq!(frame_at(&once, f32::INFINITY), 4);
    }

    #[test]
    fn degenerate_clips_are_inert() {
        let empty = clip(&[], 8.0, true);
        assert_eq!(duration(&empty), 0.0);
        assert_eq!(frame_at(&empty, 3.0), 0);
        let stopped = clip(&[1], 0.0, true);
        assert_eq!(duration(&stopped), 0.0);
        let mut state = TimelineState {
            clip: 0,
            elapsed: 1.0,
            playing: true,
            draft_name: "caminar".to_owned(),
        };
        advance(&mut state, 0.5, &stopped);
        assert_eq!(state.elapsed, 1.0);
    }

    #[test]
    fn advance_wraps_or_clamps_the_elapsed_time() {
        let looping = clip(&[0, 1, 2], 3.0, true);
        let mut state = TimelineState {
            clip: 0,
            elapsed: 0.9,
            playing: true,
            draft_name: "caminar".to_owned(),
        };
        advance(&mut state, 0.2, &looping);
        assert!((state.elapsed - 0.1).abs() < 1e-6, "{}", state.elapsed);
        state.playing = false;
        advance(&mut state, 1.0, &looping);
        assert!((state.elapsed - 0.1).abs() < 1e-6);
        let once = clip(&[0, 1], 2.0, false);
        state.playing = true;
        advance(&mut state, 9.0, &once);
        assert_eq!(state.elapsed, 1.0);
    }

    #[test]
    fn clips_are_validated_against_the_sheet() {
        let meta = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 4,
            rows: 2,
            fps: 8.0,
            looping: true,
        };
        assert!(valid_clip(&clip(&[0, 7], 8.0, true), meta));
        assert!(!valid_clip(&clip(&[8], 8.0, true), meta));
    }

    #[test]
    fn editing_helpers_keep_clips_valid() {
        let meta = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 2,
            fps: 5.0,
            looping: true,
        };
        let first = new_clip(meta, &[]);
        assert_eq!(first.name, "clip 1");
        assert_eq!(first.frames, vec![0]);
        assert_eq!(first.fps, 5.0);
        let second = new_clip(meta, std::slice::from_ref(&first));
        assert_eq!(second.name, "clip 2");

        let added = toggle_frame(&first, 3).expect("añadir celda");
        assert_eq!(added.frames, vec![0, 3]);
        let removed = toggle_frame(&added, 0).expect("quitar celda");
        assert_eq!(removed.frames, vec![3]);
        assert!(toggle_frame(&first, 0).is_none());

        let renamed = replace_clip(
            std::slice::from_ref(&first),
            0,
            AnimationClip {
                name: "idle".to_owned(),
                ..first.clone()
            },
        );
        assert_eq!(renamed[0].name, "idle");
        assert_eq!(elapsed_for_cell(&added, 3), Some(0.2));
        assert_eq!(elapsed_for_cell(&added, 2), None);

        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(100.0, 50.0));
        assert_eq!(cell_at(rect, 2, 2, Pos2::new(60.0, 30.0)), Some(1));
        assert_eq!(cell_at(rect, 2, 2, Pos2::new(25.0, 50.0)), Some(2));
        assert_eq!(cell_at(rect, 2, 2, Pos2::new(5.0, 30.0)), None);
    }

    #[test]
    fn duplicate_clips_copy_data_and_pick_unique_names() {
        let original = clip(&[1, 2], 6.0, false);
        let copy = duplicate_clip(&original, std::slice::from_ref(&original));
        assert_eq!(copy.name, "caminar copia");
        assert_eq!(copy.frames, original.frames);
        assert_eq!(copy.fps, original.fps);
        assert_eq!(copy.looping, original.looping);

        let existing = vec![
            original.clone(),
            AnimationClip {
                name: "caminar copia".to_owned(),
                ..original.clone()
            },
        ];
        assert_eq!(duplicate_clip(&original, &existing).name, "caminar copia 2");

        let unnamed = AnimationClip {
            name: "  ".to_owned(),
            ..original.clone()
        };
        assert_eq!(duplicate_clip(&unnamed, &[]).name, "clip copia");
    }

    #[test]
    fn pasted_clips_reuse_copy_naming_without_mutating_the_source() {
        let original = clip(&[2, 3], 7.0, true);
        let existing = vec![
            original.clone(),
            AnimationClip {
                name: "caminar copia".to_owned(),
                ..original.clone()
            },
        ];
        let pasted = pasted_clip(&original, &existing);
        assert_eq!(pasted.name, "caminar copia 2");
        assert_eq!(pasted.frames, original.frames);
        assert_eq!(pasted.fps, original.fps);
        assert_eq!(pasted.looping, original.looping);
        assert_eq!(original.name, "caminar");

        let meta = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 2,
            fps: 8.0,
            looping: true,
        };
        assert!(can_paste(&original, meta));
        assert!(!can_paste(
            &original,
            SpriteMeta {
                columns: 1,
                rows: 1,
                ..meta
            }
        ));
        let empty = AnimationClip {
            frames: Vec::new(),
            ..original.clone()
        };
        assert!(!can_paste(&empty, meta));
    }

    #[test]
    fn copy_and_paste_move_a_clip_between_sprites() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let meta = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 1,
            fps: 4.0,
            looping: true,
        };
        let mut source = SceneEntity::new(1);
        source.components.push(Component::Sprite {
            asset: "origen.png".to_owned(),
            meta,
            animations: vec![clip(&[0, 1], 4.0, true)],
        });
        let mut target = SceneEntity::new(2);
        target.components.push(Component::Sprite {
            asset: "destino.png".to_owned(),
            meta,
            animations: Vec::new(),
        });
        let mut scene = lunar_scenes::Scene::new();
        scene.entities.push(source);
        scene.entities.push(target);
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.document.select(&[1]);
        app.timeline_state.clip = 0;

        assert!(app.copy_selected_clip());
        assert_eq!(
            app.clipboard_clip.as_ref().map(|clip| clip.name.as_str()),
            Some("caminar")
        );

        app.document.select(&[2]);
        assert!(app.paste_clip());
        let Some(Component::Sprite { animations, .. }) =
            app.document.scene().entities[1].components.first()
        else {
            panic!("el destino sigue siendo un sprite");
        };
        assert_eq!(animations.len(), 1);
        assert_eq!(animations[0].name, "caminar copia");
        assert_eq!(animations[0].frames, vec![0, 1]);
        assert_eq!(app.timeline_state.clip, 0);

        app.undo();
        let Some(Component::Sprite { animations, .. }) =
            app.document.scene().entities[1].components.first()
        else {
            panic!("el destino sigue siendo un sprite");
        };
        assert!(animations.is_empty());
    }

    #[test]
    fn paste_rejects_clips_that_do_not_fit_the_target_sheet() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let wide = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 1,
            fps: 4.0,
            looping: true,
        };
        let tiny = SpriteMeta {
            columns: 1,
            rows: 1,
            ..wide
        };
        let mut source = SceneEntity::new(1);
        source.components.push(Component::Sprite {
            asset: "origen.png".to_owned(),
            meta: wide,
            animations: vec![clip(&[0, 1], 4.0, true)],
        });
        let mut target = SceneEntity::new(2);
        target.components.push(Component::Sprite {
            asset: "destino.png".to_owned(),
            meta: tiny,
            animations: Vec::new(),
        });
        let mut scene = lunar_scenes::Scene::new();
        scene.entities.push(source);
        scene.entities.push(target);
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.document.select(&[1]);
        assert!(app.copy_selected_clip());

        app.document.select(&[2]);
        assert!(!app.paste_clip());
        let Some(Component::Sprite { animations, .. }) =
            app.document.scene().entities[1].components.first()
        else {
            panic!("el destino sigue siendo un sprite");
        };
        assert!(animations.is_empty());
        assert!(app.status_text().contains("no cabe"));
    }

    #[test]
    fn move_clip_reorders_only_valid_indices() {
        let clips = vec![
            AnimationClip {
                name: "a".to_owned(),
                ..clip(&[0], 4.0, true)
            },
            AnimationClip {
                name: "b".to_owned(),
                ..clip(&[1], 4.0, true)
            },
            AnimationClip {
                name: "c".to_owned(),
                ..clip(&[2], 4.0, true)
            },
        ];
        let names = |entries: &[AnimationClip]| {
            entries
                .iter()
                .map(|entry| entry.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&move_clip(&clips, 0, 2)), vec!["b", "c", "a"]);
        assert_eq!(names(&move_clip(&clips, 2, 0)), vec!["c", "a", "b"]);
        assert_eq!(names(&move_clip(&clips, 1, 1)), vec!["a", "b", "c"]);
        assert_eq!(names(&move_clip(&clips, 3, 0)), vec!["a", "b", "c"]);
        assert_eq!(names(&move_clip(&clips, 0, 3)), vec!["a", "b", "c"]);
    }

    #[test]
    fn a_sprite_without_clips_can_be_selected() {
        let mut scene = lunar_scenes::Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Sprite {
            asset: "hero.png".to_owned(),
            meta: SpriteMeta::single_cell(),
            animations: Vec::new(),
        });
        scene.entities.push(entity);
        let (index, _, animations) = selected_sprite(&scene, 1).expect("sprite");
        assert_eq!(index, 0);
        assert!(animations.is_empty());
        assert!(selected_sprite(&scene, 9).is_none());
    }

    #[test]
    fn edits_go_through_the_document_history() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let mut scene = lunar_scenes::Scene::new();
        let mut entity = SceneEntity::new(1);
        entity.components.push(Component::Sprite {
            asset: "hero.png".to_owned(),
            meta: SpriteMeta::single_cell(),
            animations: Vec::new(),
        });
        scene.entities.push(entity);
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.select_clicked(1, false, false);

        let next = vec![clip(&[0], 4.0, true)];
        assert!(apply_animations(&mut app, 1, 0, next.clone()));
        assert_eq!(
            app.document.undo_labels().last().map(String::as_str),
            Some("Editar clips de animación")
        );
        let Component::Sprite { animations, .. } = &app.document.scene().entities[0].components[0]
        else {
            panic!("sprite esperado");
        };
        assert_eq!(animations, &next);
        assert!(app.document.undo());
        let Component::Sprite { animations, .. } = &app.document.scene().entities[0].components[0]
        else {
            panic!("sprite esperado");
        };
        assert!(animations.is_empty());
    }

    #[test]
    fn sprite_meta_edits_are_undoable_and_validated() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let mut scene = lunar_scenes::Scene::new();
        let mut entity = SceneEntity::new(1);
        let initial = SpriteMeta {
            frame_width: 16,
            frame_height: 16,
            columns: 2,
            rows: 1,
            fps: 4.0,
            looping: false,
        };
        entity.components.push(Component::Sprite {
            asset: "hero.png".to_owned(),
            meta: initial,
            animations: vec![clip(&[0, 1], 4.0, true)],
        });
        scene.entities.push(entity);
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.select_clicked(1, false, false);

        let edited = SpriteMeta {
            frame_width: 12,
            frame_height: 8,
            columns: 4,
            rows: 2,
            fps: 9.0,
            looping: false,
        };
        assert!(apply_meta(&mut app, 1, 0, edited));
        assert_eq!(
            app.document.undo_labels().last().map(String::as_str),
            Some("Editar hoja de sprites")
        );
        let Component::Sprite { meta, .. } = &app.document.scene().entities[0].components[0] else {
            panic!("sprite esperado");
        };
        assert_eq!(*meta, edited);

        let invalid = SpriteMeta {
            columns: 1,
            rows: 1,
            ..edited
        };
        assert!(!apply_meta(&mut app, 1, 0, invalid));
        assert!(app.status_text().contains("No se pudo editar la hoja"));
        let Component::Sprite { meta, .. } = &app.document.scene().entities[0].components[0] else {
            panic!("sprite esperado");
        };
        assert_eq!(*meta, edited);

        assert!(app.document.undo());
        let Component::Sprite { meta, .. } = &app.document.scene().entities[0].components[0] else {
            panic!("sprite esperado");
        };
        assert_eq!(*meta, initial);
    }

    #[test]
    fn the_window_draws_the_selected_clip() {
        let ctx = egui::Context::default();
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
            animations: vec![clip(&[0, 1], 4.0, true)],
        });
        let mut scene = lunar_scenes::Scene::new();
        scene.entities.push(entity);
        let mut app = EditorApp::new(None, &ctx);
        app.document = EditorDocument::from_scene(scene).expect("document");
        app.select_clicked(1, false, false);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            ..Default::default()
        };
        for _ in 0..2 {
            let mut warmup = ctx.run_pass(input.clone(), |ctx| {
                egui::Window::new("Timeline").show(ctx, |ui| timeline_ui(&mut app, ui));
            });
            warmup.textures_delta.clear();
        }
        let mut output = ctx.run_pass(input, |ctx| {
            egui::Window::new("Timeline").show(ctx, |ui| timeline_ui(&mut app, ui));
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
            texts
                .iter()
                .any(|text| text.contains("Timeline de animación")),
            "{texts:?}"
        );
        assert!(texts.iter().any(|text| text.contains("caminar")));
        assert!(texts.iter().any(|text| text.contains("Fotograma")));
        assert!(texts.iter().any(|text| text.contains("+ Clip")));
        assert!(texts.iter().any(|text| text.contains("Duplicar")));
        assert!(
            texts
                .iter()
                .any(|text| text.contains("Subir") || text.contains("Bajar"))
        );
        assert!(texts.iter().any(|text| text.contains("Bucle")));
        assert!(texts.iter().any(|text| text.contains("Hoja")));
        assert!(texts.iter().any(|text| text.contains("fps hoja")));
    }
}
