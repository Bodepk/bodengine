//! Estado de entrada independiente de la ventana (ADR-006, ADR-054).

use std::collections::HashSet;

use lunar_ecs::Resource;

/// Teclas que el motor expone a la lógica de juego.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Key {
    Escape,
    W,
    A,
    S,
    D,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    #[default]
    Other,
}

/// Estado de teclado en el frame actual.
#[derive(Debug, Clone, Default, Resource)]
pub struct InputState {
    down: HashSet<Key>,
    just_pressed: HashSet<Key>,
    just_released: HashSet<Key>,
    /// Cambia cuando aparece un flanco real; permite detectar eventos nuevos
    /// aunque los flancos se conserven entre frames sin substeps (ADR-054).
    edge_epoch: u64,
}

impl InputState {
    /// Registra una pulsación.
    pub fn press(&mut self, key: Key) {
        if self.down.insert(key) {
            self.just_pressed.insert(key);
            self.edge_epoch = self.edge_epoch.wrapping_add(1);
        }
    }

    /// Registra una liberación.
    pub fn release(&mut self, key: Key) {
        if self.down.remove(&key) {
            self.just_released.insert(key);
            self.edge_epoch = self.edge_epoch.wrapping_add(1);
        }
    }

    /// Comprueba si la tecla está pulsada.
    #[must_use]
    pub fn is_down(&self, key: Key) -> bool {
        self.down.contains(&key)
    }

    /// Comprueba si la tecla se pulsó en este frame.
    #[must_use]
    pub fn was_pressed(&self, key: Key) -> bool {
        self.just_pressed.contains(&key)
    }

    /// Comprueba si la tecla se liberó en este frame.
    #[must_use]
    pub fn was_released(&self, key: Key) -> bool {
        self.just_released.contains(&key)
    }

    /// Generación de los flancos pendientes (ADR-054).
    #[must_use]
    pub const fn edge_epoch(&self) -> u64 {
        self.edge_epoch
    }

    /// Borra los eventos transitorios sin alterar `edge_epoch`.
    pub fn clear_edges(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
    }

    /// Borra los eventos transitorios al final del frame.
    pub fn end_frame(&mut self) {
        self.clear_edges();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_and_release_transitions() {
        let mut input = InputState::default();
        assert!(!input.is_down(Key::Escape));

        input.press(Key::Escape);
        assert!(input.is_down(Key::Escape));
        assert!(input.was_pressed(Key::Escape));

        input.end_frame();
        assert!(!input.was_pressed(Key::Escape));
        assert!(input.is_down(Key::Escape));

        input.release(Key::Escape);
        assert!(!input.is_down(Key::Escape));
        assert!(input.was_released(Key::Escape));
    }

    #[test]
    fn repeated_press_does_not_duplicate_transition() {
        let mut input = InputState::default();
        input.press(Key::W);
        input.press(Key::W);
        assert!(input.was_pressed(Key::W));
        input.end_frame();
        assert!(!input.was_pressed(Key::W));
    }

    #[test]
    fn edge_epoch_tracks_new_events_not_frame_boundaries() {
        let mut input = InputState::default();
        let initial = input.edge_epoch();
        input.press(Key::W);
        input.press(Key::W);
        assert_eq!(input.edge_epoch(), initial + 1);
        input.clear_edges();
        assert_eq!(input.edge_epoch(), initial + 1);
        input.release(Key::W);
        assert_eq!(input.edge_epoch(), initial + 2);
    }
}
