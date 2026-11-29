//! Smoke del H2: ventana 800x600, render `wgpu`, contador de ticks y ESC.
//!
//! H-04: un sistema ECS consume `InputState` y `Time` como recursos.

use std::time::Duration;

use lunar::core::{Engine, EngineConfig, InputState, Key, SystemClock, Time};
use lunar::ecs::{Component, Query, Res};
use lunar::platform::{PlatformApp, WindowConfig, run};

/// Estado de ejemplo acumulado por el sistema ECS (ADR-056).
#[derive(Component)]
struct Tracker {
    presses: u32,
    simulated: Duration,
}

/// Lee entrada y tiempo sin acceder a la plataforma ni a `Engine`.
fn track_input_and_time(
    input: Res<InputState>,
    time: Res<Time>,
    mut trackers: Query<&mut Tracker>,
) {
    for mut tracker in &mut trackers {
        if input.was_pressed(Key::W) {
            tracker.presses += 1;
        }
        tracker.simulated = time.elapsed;
    }
}

struct Smoke {
    engine: Engine,
    clock: SystemClock,
}

impl PlatformApp for Smoke {
    fn on_key(&mut self, key: Key, pressed: bool) {
        let mut input = self.engine.input_mut();
        if pressed {
            input.press(key);
        } else {
            input.release(key);
        }
    }

    fn on_resize(&mut self, _width: u32, _height: u32) {
        // La plataforma ya reconfiguró el renderer; 0x0 se omite sin panic.
    }

    fn on_frame(&mut self) -> bool {
        let tick = self.engine.update(&self.clock);
        if self.engine.frame_count.is_multiple_of(60) {
            println!(
                "frame {} | ticks {} | substeps {} | alpha {:.3}",
                self.engine.frame_count, self.engine.tick_count, tick.substeps, tick.alpha
            );
        }
        true
    }
}

fn main() {
    let window = WindowConfig::new("Lunar H2 smoke", 800, 600);
    let mut engine = Engine::new(EngineConfig::new("Lunar H2 smoke", 800, 600));
    engine.schedule.add_system(track_input_and_time);
    engine.world.spawn(Tracker {
        presses: 0,
        simulated: Duration::ZERO,
    });
    let mut app = Smoke {
        engine,
        clock: SystemClock::new(),
    };

    if let Err(error) = run(window, &mut app) {
        eprintln!("error en el bucle de eventos: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar::core::{FIXED_DT, ManualClock};

    #[test]
    fn ecs_system_observes_input_and_time_resources() {
        let mut engine = Engine::new(EngineConfig::new("test", 800, 600));
        engine.schedule.add_system(track_input_and_time);
        let entity = engine.world.spawn(Tracker {
            presses: 0,
            simulated: Duration::ZERO,
        });
        let mut clock = ManualClock::default();

        engine.update(&clock);
        engine.input_mut().press(Key::W);
        clock.advance(FIXED_DT);
        engine.update(&clock);

        let tracker = engine.world.get::<Tracker>(entity).expect("tracker");
        assert_eq!(tracker.presses, 1);
        assert_eq!(tracker.simulated, FIXED_DT);
    }
}
