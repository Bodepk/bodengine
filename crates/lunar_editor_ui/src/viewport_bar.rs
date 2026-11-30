//! Barra de los viewports y ayuda contextual (ADR-063).
//!
//! Los botones conservan sus etiquetas originales. Solo el texto de guía se
//! traslada al panel de la esquina superior derecha del viewport mientras el
//! cursor está sobre el control. No se persiste: es estado de sesión.

use egui::{Color32, Rect, RichText, Stroke, Ui, Vec2};
use lunar_editor::preview::PreviewSession;

use crate::app::EditorApp;
use crate::file_picker::PickerMode;
use crate::play::{PlayState, PreviewVerification};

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

/// Texto del HUD de diagnóstico del Play (ADR-068).
#[must_use]
pub(crate) fn preview_hud_text(
    state: PlayState,
    session: &PreviewSession,
    verification: PreviewVerification,
) -> String {
    let input = session.input();
    let keys = input.keys();
    let mouse = input.mouse();
    format!(
        "{}\n{:.2}s · frames {} · ticks {}\nsubsteps {} · drop {}ns · bodies {}\ngrab {} · frames {} · replay {}\nkeys {:08b} · mouse {:08b}\nhash {:016x}\n{}",
        state.label(),
        session.play_time(),
        session.frame_count(),
        session.tick_count(),
        session.last_substeps(),
        session.dropped_ns(),
        session.body_count(),
        if session.is_recording() { "on" } else { "off" },
        session.recorded_frames().len(),
        if session.is_replay_playing() {
            "on"
        } else {
            "off"
        },
        keys,
        mouse,
        session.state_hash(),
        verification.label(),
    )
}

/// Panel de diagnóstico del Play, en la esquina superior izquierda (ADR-068).
pub(crate) fn preview_hud(
    ui: &mut Ui,
    rect: Rect,
    state: PlayState,
    session: Option<&PreviewSession>,
    verification: PreviewVerification,
) {
    let Some(session) = session else {
        return;
    };
    let width = 360.0f32.min(rect.width().max(80.0));
    let height = 126.0f32.min(rect.height().max(48.0));
    let panel = Rect::from_min_size(
        rect.left_top() + Vec2::new(8.0, 8.0),
        Vec2::new(width, height),
    );
    ui.painter().rect_filled(
        panel,
        4.0,
        Color32::from_rgba_premultiplied(14, 17, 23, 225),
    );
    ui.painter().rect_stroke(
        panel,
        4.0,
        Stroke::new(1.0, Color32::from_gray(110)),
        egui::StrokeKind::Inside,
    );
    ui.put(
        panel.shrink(8.0),
        egui::Label::new(
            RichText::new(preview_hud_text(state, session, verification))
                .small()
                .color(Color32::from_gray(235)),
        )
        .wrap(),
    );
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
    let recorded = app
        .preview_session()
        .map_or(0, |session| session.recorded_frames().len());
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if app.play_state != PlayState::Stopped && recorded > 0 {
            let save = ui.button("⬇ Guardar replay");
            app.viewport_hint.hover(
                &save,
                format!("Exportar {recorded} frame(s) a un fichero .preview.txt"),
            );
            if save.clicked() {
                crate::preview_io::export_replay(app);
            }
        }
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
                let load = ui.button("Cargar replay");
                let replay_path = app.preview_path_text.clone();
                app.viewport_hint.hover(
                    &load,
                    format!("Reproducir {replay_path} desde la escena actual"),
                );
                if load.clicked() {
                    app.begin_picker(PickerMode::OpenPreview);
                }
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
    use lunar_scenes::Scene;

    fn hud_texts(
        session: Option<&PreviewSession>,
        verification: PreviewVerification,
    ) -> Vec<String> {
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0));
        let input = RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |ctx| {
            let builder = egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min));
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::unique("preview-hud"), builder);
            preview_hud(&mut ui, rect, PlayState::Playing, session, verification);
        });
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn preview_hud_text_exposes_diagnostics() {
        let session = PreviewSession::start(&Scene::new());
        let text = preview_hud_text(PlayState::Paused, &session, PreviewVerification::Pending);
        assert!(text.starts_with("En pausa\n"), "{text}");
        assert!(text.contains("frames 0"), "{text}");
        assert!(text.contains("ticks 0"), "{text}");
        assert!(text.contains(&format!("hash {:016x}", session.state_hash())));
        assert!(text.contains("verificación pendiente"), "{text}");

        let verified = preview_hud_text(
            PlayState::Playing,
            &session,
            PreviewVerification::Verified {
                expected: 0x1234,
                actual: 0x1234,
            },
        );
        assert!(verified.contains("replay verificado"), "{verified}");
        let divergent = preview_hud_text(
            PlayState::Playing,
            &session,
            PreviewVerification::Divergent {
                expected: 0x1234,
                actual: 0x5678,
            },
        );
        assert!(divergent.contains("replay divergente"), "{divergent}");
    }

    #[test]
    fn preview_hud_is_painted_only_with_a_session() {
        let session = PreviewSession::start(&Scene::new());
        let texts = hud_texts(Some(&session), PreviewVerification::Pending);
        assert!(
            texts.iter().any(|text| text.contains("En juego")),
            "{texts:?}"
        );
        assert!(
            !hud_texts(None, PreviewVerification::Pending)
                .iter()
                .any(|text| text.contains("En juego"))
        );
    }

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
