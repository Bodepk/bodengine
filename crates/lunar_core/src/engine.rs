//! Estado mínimo del motor y bucle de paso fijo (ADR-005, ADR-054).

use std::time::Duration;

use lunar_ecs::{Mut, Schedule, World};

use crate::clock::{Clock, FIXED_DT, FixedStepClock, Tick};
use crate::input::InputState;
use crate::time::Time;

/// Configuración del motor. `title` es Rust-side: la firma FFI se valida en H3 (ADR-004).
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl EngineConfig {
    /// Crea una configuración.
    #[must_use]
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
        }
    }
}

/// Motor mínimo: mundo ECS, planificación de sistemas, input y reloj.
pub struct Engine {
    pub config: EngineConfig,
    pub world: World,
    pub schedule: Schedule,
    step: Option<FixedStepClock>,
    pub tick_count: u64,
    pub frame_count: u64,
}

impl Engine {
    /// Crea un motor con la configuración dada.
    #[must_use]
    pub fn new(config: EngineConfig) -> Self {
        let mut world = World::new();
        world.insert_resource(InputState::default());
        world.insert_resource(Time::default());
        Self {
            config,
            world,
            schedule: Schedule::new(),
            step: None,
            tick_count: 0,
            frame_count: 0,
        }
    }

    /// Procesa un frame usando el reloj inyectado.
    ///
    /// Los flancos de entrada se entregan al primer substep del frame y se
    /// conservan si no hay substeps (ADR-054).
    pub fn update<C: Clock>(&mut self, clock: &C) -> Tick {
        let now = clock.elapsed();
        let tick = match &mut self.step {
            Some(step) => step.tick(now),
            None => {
                self.step = Some(FixedStepClock::new(now));
                Tick {
                    substeps: 0,
                    alpha: 0.0,
                    dropped_time: Duration::ZERO,
                }
            }
        };

        {
            let mut time = self
                .world
                .get_resource_mut::<Time>()
                .expect("el motor inserta Time en new");
            time.substep = 0;
            time.alpha = tick.alpha;
        }

        let mut first_substep = true;
        for index in 0..tick.substeps {
            {
                let mut time = self
                    .world
                    .get_resource_mut::<Time>()
                    .expect("el motor inserta Time en new");
                time.substep = index;
                time.elapsed += FIXED_DT;
            }
            self.schedule.run(&mut self.world);
            if first_substep {
                self.world
                    .get_resource_mut::<InputState>()
                    .expect("el motor inserta InputState en new")
                    .clear_edges();
                first_substep = false;
            }
            self.tick_count += 1;
        }
        self.frame_count += 1;
        tick
    }

    /// Estado de entrada mutable para la capa de plataforma.
    pub fn input_mut(&mut self) -> Mut<'_, InputState> {
        self.world
            .get_resource_mut::<InputState>()
            .expect("el motor inserta InputState en new")
    }

    /// Estado de entrada de solo lectura.
    #[must_use]
    pub fn input(&self) -> &InputState {
        self.world
            .get_resource::<InputState>()
            .expect("el motor inserta InputState en new")
    }

    /// Reinicia el reloj de paso fijo y los contadores (ADR-028).
    ///
    /// No toca el mundo ECS ni el input: el replay se encarga de reaplicar el
    /// estado de entrada de cada frame desde una escena equivalente.
    pub fn reset_timing(&mut self) {
        self.step = None;
        self.tick_count = 0;
        self.frame_count = 0;
        *self
            .world
            .get_resource_mut::<Time>()
            .expect("el motor inserta Time en new") = Time::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{FIXED_DT, MAX_SUBSTEPS, ManualClock};
    use crate::input::Key;
    use lunar_ecs::{Query, Res};

    // El derive de bevy necesita el crate presente; es solo dev-dependency (ADR-002).
    #[derive(bevy_ecs::component::Component)]
    struct Counter(u32);

    fn increment(mut counters: Query<&mut Counter>) {
        for mut counter in &mut counters {
            counter.0 += 1;
        }
    }

    #[test]
    fn engine_counts_sixty_ticks_from_injected_clock() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        engine.schedule.add_system(increment);
        let entity = engine.world.spawn(Counter(0));
        let mut clock = ManualClock::default();

        // El primer frame solo inicializa el reloj con el tiempo inyectado.
        engine.update(&clock);
        for _ in 0..60 {
            clock.advance(FIXED_DT);
            engine.update(&clock);
        }

        assert_eq!(engine.tick_count, 60);
        assert_eq!(engine.frame_count, 61);
        assert_eq!(engine.world.get::<Counter>(entity).unwrap().0, 60);
    }

    #[test]
    fn engine_caps_long_frames() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        let mut clock = ManualClock::default();
        engine.update(&clock);
        clock.advance(Duration::from_secs(2));

        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, MAX_SUBSTEPS);
        assert_eq!(engine.tick_count, u64::from(MAX_SUBSTEPS));
        assert!(!tick.dropped_time.is_zero());
    }

    #[test]
    fn first_frame_initializes_clock_without_ticks() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        let mut clock = ManualClock::default();
        clock.advance(Duration::from_secs(10));

        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 0);
        assert_eq!(engine.tick_count, 0);
    }

    #[test]
    fn input_edges_survive_frames_without_substeps() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        let mut clock = ManualClock::default();
        engine.update(&clock);

        engine.input_mut().press(Key::W);
        clock.advance(Duration::from_millis(7));
        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 0);
        assert!(engine.input().was_pressed(Key::W));

        clock.advance(Duration::from_millis(10));
        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 1);
        assert!(!engine.input().was_pressed(Key::W));
        assert!(engine.input().is_down(Key::W));
    }

    #[test]
    fn multiple_substeps_do_not_repeat_the_same_edge() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        let mut clock = ManualClock::default();
        engine.update(&clock);

        engine.input_mut().press(Key::W);
        let epoch = engine.input().edge_epoch();
        clock.advance(Duration::from_millis(34));
        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 2);
        assert!(!engine.input().was_pressed(Key::W));
        assert_eq!(engine.input().edge_epoch(), epoch);
    }

    #[test]
    fn reset_timing_clears_counters_and_step() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        let mut clock = ManualClock::default();
        engine.update(&clock);
        clock.advance(FIXED_DT);
        engine.update(&clock);
        assert_eq!(engine.tick_count, 1);
        assert_eq!(engine.frame_count, 2);

        engine.reset_timing();
        assert_eq!(engine.tick_count, 0);
        assert_eq!(engine.frame_count, 0);
        assert_eq!(engine.world.get_resource::<Time>(), Some(&Time::default()));
        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 0);
        assert_eq!(engine.frame_count, 1);
    }

    #[derive(bevy_ecs::component::Component)]
    struct Observed {
        presses: u32,
        elapsed: Duration,
        substep: u32,
    }

    fn observe(input: Res<InputState>, time: Res<Time>, mut observed: Query<&mut Observed>) {
        for mut entry in &mut observed {
            if input.was_pressed(Key::W) {
                entry.presses += 1;
            }
            entry.elapsed = time.elapsed;
            entry.substep = time.substep;
        }
    }

    #[test]
    fn systems_can_read_input_and_time_resources() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        engine.schedule.add_system(observe);
        let entity = engine.world.spawn(Observed {
            presses: 0,
            elapsed: Duration::ZERO,
            substep: 0,
        });
        let mut clock = ManualClock::default();

        engine.update(&clock);
        assert_eq!(
            engine.world.get::<Observed>(entity).unwrap().elapsed,
            Duration::ZERO
        );

        engine.input_mut().press(Key::W);
        clock.advance(FIXED_DT * 2);
        let tick = engine.update(&clock);
        assert_eq!(tick.substeps, 2);

        let observed = engine.world.get::<Observed>(entity).unwrap();
        assert_eq!(observed.presses, 1);
        assert_eq!(observed.elapsed, FIXED_DT * 2);
        assert_eq!(observed.substep, 1);
    }
}
