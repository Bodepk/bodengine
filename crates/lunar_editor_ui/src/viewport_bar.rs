//! Barra de los viewports y ayuda contextual (ADR-063).
//!
//! Los botones conservan sus etiquetas originales. Solo el texto de guía se
//! traslada al panel de la esquina superior derecha del viewport mientras el
//! cursor está sobre el control. No se persiste: es estado de sesión.

use egui::{Color32, Rect, RichText, Stroke, Ui, Vec2};

use crate::app::EditorApp;
use crate::play::PlayState;

/// Texto de ayuda del control actualmente bajo el cursor.
#[derive(Debug, Default)]
pub(crate) struct ViewportHint {
    text: Option<String>,
}

impl ViewportHint {
    /// Fija la ayuda directamente (útil en pruebas headless).
    #[cfg(test)]
    pub(crate) fn set(&mut self, text: impl Into<String>) {
        self.text = Some(text.into());
    }

    /// Registra la ayuda si el puntero está sobre el control.
    pub(crate) fn hover(&mut self, response: &egui::Response, text: impl Into<String>) {
        if response.hovered() {
            self.text = Some(text.into());
        }
    }

    /// Dibuja el panel en la esquina del viewport y lo vacía cada frame.
    pub(crate) fn paint(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(text) = self.text.take() else {
            return;
        };
        let width = 320.0f32.min(rect.width().max(60.0));
        let height = 64.0f32.min(rect.height().max(32.0));
        let panel = Rect::from_min_size(
            rect.right_top() - Vec2::new(width + 8.0, 0.0),
            Vec2::new(width, height),
        );
        ui.painter().rect_filled(
            panel,
            4.0,
            Color32::from_rgba_premultiplied(18, 20, 26, 230),
        );
        ui.painter().rect_stroke(
            panel,
            4.0,
            Stroke::new(1.0, Color32::from_gray(110)),
            egui::StrokeKind::Inside,
        );
        ui.put(
            panel.shrink(8.0),
            egui::Label::new(RichText::new(text).small().color(Color32::from_gray(235))).wrap(),
        );
    }
}

/// Botón de ayuda: el texto solo se ve en el panel mientras se pasa el cursor.
pub(crate) fn help(app: &mut EditorApp, ui: &mut Ui, text: impl Into<String>) {
    let response = ui.button("?");
    app.viewport_hint.hover(&response, text);
}

/// Controles de Play compartidos por los dos viewports (ADR-063).
///
/// Las etiquetas visibles son las originales del viewport 2D; el estado y el
/// tiempo se añaden al panel de ayuda.
pub(crate) fn play_controls(app: &mut EditorApp, ui: &mut Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if app.play_state != PlayState::Stopped {
            let stop = ui.button("■ Stop");
            app.viewport_hint.hover(
                &stop,
                format!(
                    "Detener (Esc) · {} · {:.2}s",
                    app.play_state.label(),
                    app.play_time
                ),
            );
            if stop.clicked() {
                app.stop_play();
            }
        }
        match app.play_state {
            PlayState::Stopped => {
                let play = ui.button("▶ Play");
                app.viewport_hint
                    .hover(&play, "Reproducir la escena (Espacio)");
                if play.clicked() {
                    app.play();
                }
            }
            PlayState::Playing => {
                let pause = ui.button("⏸ Pausa");
                app.viewport_hint
                    .hover(&pause, format!("Pausar (Espacio) · {:.2}s", app.play_time));
                if pause.clicked() {
                    app.toggle_pause();
                }
            }
            PlayState::Paused => {
                let resume = ui.button("▶ Reanudar");
                app.viewport_hint.hover(
                    &resume,
                    format!("Reanudar (Espacio) · en pausa · {:.2}s", app.play_time),
                );
                if resume.clicked() {
                    app.toggle_pause();
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Pos2, RawInput};

    #[test]
    fn hint_panel_is_drawn_only_while_there_is_a_hover() {
        let ctx = Context::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            ..Default::default()
        };
        let mut hint = ViewportHint {
            text: Some("Rejilla 2D".to_owned()),
        };
        let mut output = ctx.run_pass(input.clone(), |ctx| {
            let builder = egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0)))
                .layout(egui::Layout::top_down(egui::Align::Min));
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::unique("hint"), builder);
            let rect = ui.available_rect_before_wrap();
            hint.paint(&mut ui, rect);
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
        assert!(texts.iter().any(|text| text == "Rejilla 2D"), "{texts:?}");

        let mut output = ctx.run_pass(input, |ctx| {
            let builder = egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0)))
                .layout(egui::Layout::top_down(egui::Align::Min));
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::unique("hint"), builder);
            let rect = ui.available_rect_before_wrap();
            hint.paint(&mut ui, rect);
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
        assert!(!texts.iter().any(|text| text == "Rejilla 2D"), "{texts:?}");
        assert!(hint.text.is_none());
    }
}
