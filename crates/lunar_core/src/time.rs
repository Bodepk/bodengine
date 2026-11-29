//! Recurso de tiempo para sistemas ECS (ADR-056).

use std::time::Duration;

use lunar_ecs::Resource;

use crate::clock::FIXED_DT;

/// Tiempo de simulación entregado a los sistemas en cada substep.
#[derive(Debug, Clone, Copy, PartialEq, Resource)]
pub struct Time {
    /// Duración fija de un substep.
    pub delta: Duration,
    /// Tiempo simulado acumulado, independiente del reloj de pared.
    pub elapsed: Duration,
    /// Índice del substep dentro del frame actual.
    pub substep: u32,
    /// Factor de interpolación entre el penúltimo y el último tick.
    pub alpha: f32,
}

impl Default for Time {
    fn default() -> Self {
        Self {
            delta: FIXED_DT,
            elapsed: Duration::ZERO,
            substep: 0,
            alpha: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_starts_at_the_fixed_step() {
        let time = Time::default();
        assert_eq!(time.delta, FIXED_DT);
        assert_eq!(time.elapsed, Duration::ZERO);
        assert_eq!(time.substep, 0);
        assert_eq!(time.alpha, 0.0);
    }
}
