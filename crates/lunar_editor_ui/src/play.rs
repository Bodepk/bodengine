//! Adaptador de `egui` al contrato de vista previa de `lunar_editor` (ADR-065).
//!
//! `PlayState` y sus etiquetas siguen viviendo aquí para la barra del viewport;
//! la simulación la hace `PreviewSession`, con frames del mismo esquema que la
//! bridge. No se abre ventana, dispositivo ni hilo, y la escena no se muta.

use egui::{Context, Key, PointerButton};
use lunar_editor::preview::PreviewInput;

/// Estado de la reproducción que muestra la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PlayState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl PlayState {
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Stopped => "Detenido",
            Self::Playing => "En juego",
            Self::Paused => "En pausa",
        }
    }
}

/// Resultado de la última comparación de huellas de un replay (E71, ADR-082).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PreviewVerification {
    #[default]
    Pending,
    Verified {
        expected: u64,
        actual: u64,
    },
    Divergent {
        expected: u64,
        actual: u64,
    },
}

impl PreviewVerification {
    #[must_use]
    pub(crate) fn label(self) -> String {
        match self {
            Self::Pending => "verificación pendiente".to_owned(),
            Self::Verified { expected, actual } => {
                format!("replay verificado · {expected:016x} = {actual:016x}")
            }
            Self::Divergent { expected, actual } => {
                format!("replay divergente · esperado {expected:016x}, obtenido {actual:016x}")
            }
        }
    }
}

/// Traduce el input de `egui` a los códigos estables de la bridge.
pub(crate) fn input_from_ctx(ctx: &Context) -> PreviewInput {
    ctx.input(|input| {
        let pointer = input.pointer.latest_pos();
        let (cursor_x, cursor_y) = pointer.map_or((0.0, 0.0), |point| (point.x, point.y));
        let scroll = input.smooth_scroll_delta;
        let mut translated = PreviewInput::default()
            .with_cursor(cursor_x, cursor_y)
            .with_scroll(scroll.x, scroll.y);
        for (code, key) in [
            (1, Key::Escape),
            (2, Key::W),
            (3, Key::A),
            (4, Key::S),
            (5, Key::D),
            (6, Key::ArrowUp),
            (7, Key::ArrowDown),
            (8, Key::ArrowLeft),
            (9, Key::ArrowRight),
        ] {
            translated = translated.with_key(code, input.key_down(key));
        }
        for (button, code) in [
            (PointerButton::Primary, 1),
            (PointerButton::Secondary, 2),
            (PointerButton::Middle, 3),
        ] {
            translated = translated.with_mouse(code, input.pointer.button_down(button));
        }
        translated
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_editor::preview::PREVIEW_MAX_STEP;

    #[test]
    fn play_labels_are_stable() {
        assert_eq!(PlayState::Stopped.label(), "Detenido");
        assert_eq!(PlayState::Playing.label(), "En juego");
        assert_eq!(PlayState::Paused.label(), "En pausa");
    }

    #[test]
    fn input_from_a_context_is_finite() {
        let ctx = Context::default();
        assert!(
            input_from_ctx(&ctx)
                .frame(PREVIEW_MAX_STEP as u64)
                .is_finite()
        );
    }
}
