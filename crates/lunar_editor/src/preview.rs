//! Contrato determinista de vista previa compatible con la bridge (ADR-065).
//!
//! Vive en `lunar_editor` para que `editor_ui` no gane dependencias y para que
//! la bridge pueda reutilizarlo sin cambiar su ABI. No abre ventanas, no crea
//! hilos y no toca el documento: solo entrega transformaciones de vista
//! previa a partir de frames con el mismo esquema que `ReplayFrameCpp`.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use lunar_scenes::{BodyType, Component, Scene, Transform};

/// Duración de un substep, igual que `lunar_core::FIXED_DT` y `kFixedDtNs`.
pub const PREVIEW_FIXED_DT_NS: u64 = 16_666_667;
/// Tope de substeps por frame, igual que `lunar_core::MAX_SUBSTEPS`.
pub const PREVIEW_MAX_SUBSTEPS: u32 = 5;
/// Tope de `dt` que acepta el editor para evitar tirones.
pub const PREVIEW_MAX_STEP: f32 = 1.0 / 15.0;
/// Gravedad de la integración vertical acotada del editor.
pub const PREVIEW_GRAVITY: f32 = -9.81;
/// Margen bajo el colisionador más bajo para situar el suelo.
pub const PREVIEW_FLOOR_MARGIN: f32 = 1.0;
/// Tope de frames grabados por sesión; evita crecimiento sin límite.
pub const MAX_PREVIEW_FRAMES: usize = 600;

const HASH_SEED: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Error del contrato de vista previa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewError {
    /// El frame tiene cursor o scroll no finito.
    InvalidFrame,
}

impl fmt::Display for PreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrame => write!(f, "frame de vista previa no finito"),
        }
    }
}

impl Error for PreviewError {}

/// Input actual de un frame, con la codificación de la bridge.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PreviewInput {
    keys: u32,
    mouse: u32,
    cursor_x: f32,
    cursor_y: f32,
    scroll_x: f32,
    scroll_y: f32,
}

impl PreviewInput {
    /// Marca o libera un código de teclado (`1..=9`).
    #[must_use]
    pub fn with_key(mut self, code: u32, pressed: bool) -> Self {
        if (1..=9).contains(&code) {
            let bit = 1_u32 << (code - 1);
            if pressed {
                self.keys |= bit;
            } else {
                self.keys &= !bit;
            }
        }
        self
    }

    /// Marca o libera un botón de ratón (`1..=5`).
    #[must_use]
    pub fn with_mouse(mut self, button: u32, pressed: bool) -> Self {
        if (1..=5).contains(&button) {
            let bit = 1_u32 << (button - 1);
            if pressed {
                self.mouse |= bit;
            } else {
                self.mouse &= !bit;
            }
        }
        self
    }

    /// Fija el cursor del frame.
    #[must_use]
    pub fn with_cursor(mut self, x: f32, y: f32) -> Self {
        self.cursor_x = x;
        self.cursor_y = y;
        self
    }

    /// Fija el scroll del frame.
    #[must_use]
    pub fn with_scroll(mut self, x: f32, y: f32) -> Self {
        self.scroll_x = x;
        self.scroll_y = y;
        self
    }

    /// Envuelve el input en un frame con el tiempo dado.
    #[must_use]
    pub fn frame(self, elapsed_ns: u64) -> PreviewFrame {
        PreviewFrame::new(elapsed_ns, self)
    }

    /// Máscara de teclado.
    #[must_use]
    pub const fn keys(self) -> u32 {
        self.keys
    }

    /// Máscara de ratón.
    #[must_use]
    pub const fn mouse(self) -> u32 {
        self.mouse
    }
}

/// POD equivalente a `ReplayFrameCpp`, sin exponer la FFI.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PreviewFrame {
    elapsed_ns: u64,
    keys: u32,
    mouse: u32,
    cursor_x: f32,
    cursor_y: f32,
    scroll_x: f32,
    scroll_y: f32,
}

impl PreviewFrame {
    /// Construye un frame a partir del input y del reloj manual.
    #[must_use]
    pub fn new(elapsed_ns: u64, input: PreviewInput) -> Self {
        Self {
            elapsed_ns,
            keys: input.keys,
            mouse: input.mouse,
            cursor_x: input.cursor_x,
            cursor_y: input.cursor_y,
            scroll_x: input.scroll_x,
            scroll_y: input.scroll_y,
        }
    }

    /// Reconstruye un frame a partir de sus siete campos, sin normalizar bits.
    #[must_use]
    pub const fn from_parts(
        elapsed_ns: u64,
        keys: u32,
        mouse: u32,
        cursor_x: f32,
        cursor_y: f32,
        scroll_x: f32,
        scroll_y: f32,
    ) -> Self {
        Self {
            elapsed_ns,
            keys,
            mouse,
            cursor_x,
            cursor_y,
            scroll_x,
            scroll_y,
        }
    }

    /// Comprueba que cursor y scroll sean finitos, como `load_replay_frames`.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.cursor_x.is_finite()
            && self.cursor_y.is_finite()
            && self.scroll_x.is_finite()
            && self.scroll_y.is_finite()
    }

    /// Indica si un código de teclado está pulsado.
    #[must_use]
    pub fn key_down(&self, code: u32) -> bool {
        (1..=9).contains(&code) && self.keys & (1_u32 << (code - 1)) != 0
    }

    /// Indica si un botón de ratón está pulsado.
    #[must_use]
    pub fn mouse_down(&self, button: u32) -> bool {
        (1..=5).contains(&button) && self.mouse & (1_u32 << (button - 1)) != 0
    }

    /// Tiempo absoluto del frame en nanosegundos.
    #[must_use]
    pub const fn elapsed_ns(&self) -> u64 {
        self.elapsed_ns
    }

    /// Máscara de teclado.
    #[must_use]
    pub const fn keys(&self) -> u32 {
        self.keys
    }

    /// Máscara de ratón.
    #[must_use]
    pub const fn mouse(&self) -> u32 {
        self.mouse
    }

    /// Coordenada X del cursor.
    #[must_use]
    pub const fn cursor_x(&self) -> f32 {
        self.cursor_x
    }

    /// Coordenada Y del cursor.
    #[must_use]
    pub const fn cursor_y(&self) -> f32 {
        self.cursor_y
    }

    /// Desplazamiento horizontal del scroll.
    #[must_use]
    pub const fn scroll_x(&self) -> f32 {
        self.scroll_x
    }

    /// Desplazamiento vertical del scroll.
    #[must_use]
    pub const fn scroll_y(&self) -> f32 {
        self.scroll_y
    }
}

impl From<PreviewFrame> for PreviewInput {
    fn from(frame: PreviewFrame) -> Self {
        Self {
            keys: frame.keys,
            mouse: frame.mouse,
            cursor_x: frame.cursor_x,
            cursor_y: frame.cursor_y,
            scroll_x: frame.scroll_x,
            scroll_y: frame.scroll_y,
        }
    }
}

/// Resultado de avanzar una sesión un frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PreviewStep {
    /// Transformaciones resultantes, en orden de id.
    pub transforms: Vec<(u64, Transform)>,
    /// Substeps ejecutados en este frame.
    pub substeps: u32,
    /// Fracción de substep pendiente, en `[0, 1)`.
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PreviewBody {
    velocity: f32,
}

/// Sesión de vista previa determinista e independiente del documento.
#[derive(Debug, Clone)]
pub struct PreviewSession {
    snapshot: Scene,
    floor: f32,
    bodies: BTreeMap<u64, PreviewBody>,
    transforms: BTreeMap<u64, Transform>,
    elapsed_ns: u64,
    accumulator_ns: u128,
    tick_count: u64,
    frame_count: u64,
    last_substeps: u32,
    last_alpha: f32,
    dropped_ns: u64,
    input: PreviewInput,
    frames: Vec<PreviewFrame>,
    recording: bool,
    replay_index: Option<usize>,
}

impl PreviewSession {
    /// Crea una sesión a partir de la escena y captura su instantánea.
    #[must_use]
    pub fn start(scene: &Scene) -> Self {
        let floor = floor_y(scene);
        let mut bodies = BTreeMap::new();
        let mut transforms = BTreeMap::new();
        for entity in &scene.entities {
            let dynamic = entity.components.iter().any(|component| {
                matches!(
                    component,
                    Component::Collider2D {
                        body: BodyType::Dynamic,
                        ..
                    }
                )
            });
            if dynamic {
                bodies.insert(entity.id, PreviewBody { velocity: 0.0 });
                transforms.insert(entity.id, entity.transform);
            }
        }
        Self {
            snapshot: scene.clone(),
            floor,
            bodies,
            transforms,
            elapsed_ns: 0,
            accumulator_ns: 0,
            tick_count: 0,
            frame_count: 0,
            last_substeps: 0,
            last_alpha: 0.0,
            dropped_ns: 0,
            input: PreviewInput::default(),
            frames: Vec::new(),
            recording: false,
            replay_index: None,
        }
    }

    /// Instantánea de la escena capturada al empezar.
    #[must_use]
    pub const fn snapshot(&self) -> &Scene {
        &self.snapshot
    }

    /// Número de cuerpos dinámicos de la sesión.
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    /// Transformaciones actuales, ordenadas por id.
    #[must_use]
    pub const fn transforms(&self) -> &BTreeMap<u64, Transform> {
        &self.transforms
    }

    /// Tiempo de simulación en segundos.
    #[must_use]
    pub fn play_time(&self) -> f32 {
        self.elapsed_ns as f32 * 1e-9
    }

    /// Tiempo de simulación en nanosegundos.
    #[must_use]
    pub const fn elapsed_ns(&self) -> u64 {
        self.elapsed_ns
    }

    /// Frames procesados.
    #[must_use]
    pub const fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Substeps procesados.
    #[must_use]
    pub const fn tick_count(&self) -> u64 {
        self.tick_count
    }

    /// Substeps del último frame.
    #[must_use]
    pub const fn last_substeps(&self) -> u32 {
        self.last_substeps
    }

    /// Tiempo descartado por exceder el tope de substeps.
    #[must_use]
    pub const fn dropped_ns(&self) -> u64 {
        self.dropped_ns
    }

    /// Input aplicado en el último frame.
    #[must_use]
    pub const fn input(&self) -> PreviewInput {
        self.input
    }

    /// Frames grabados por la sesión.
    #[must_use]
    pub fn recorded_frames(&self) -> &[PreviewFrame] {
        &self.frames
    }

    /// Indica si la sesión está grabando frames.
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    /// Empieza una grabación, descartando la anterior.
    pub fn begin_recording(&mut self) {
        self.frames.clear();
        self.recording = true;
    }

    /// Termina la grabación y devuelve el número de frames guardados.
    pub fn end_recording(&mut self) -> usize {
        self.recording = false;
        self.frames.len()
    }

    /// Indica si la sesión está reproduciendo frames grabados.
    #[must_use]
    pub const fn is_replay_playing(&self) -> bool {
        self.replay_index.is_some()
    }

    /// Carga frames externos y reinicia la sesión desde la instantánea.
    pub fn load_frames(&mut self, frames: &[PreviewFrame]) -> Result<usize, PreviewError> {
        if frames.iter().any(|frame| !frame.is_finite()) {
            return Err(PreviewError::InvalidFrame);
        }
        self.reset_runtime();
        self.frames.clear();
        self.frames.extend_from_slice(frames);
        Ok(self.frames.len())
    }

    /// Reproduce los frames grabados desde un estado equivalente al inicial.
    pub fn start_replay(&mut self) -> bool {
        if self.frames.is_empty() || self.replay_index.is_some() {
            return false;
        }
        self.reset_runtime();
        self.recording = false;
        self.replay_index = Some(0);
        true
    }

    /// Devuelve el control del reloj a quien llama a `step`.
    pub fn stop_replay(&mut self) -> bool {
        if self.replay_index.is_none() {
            return false;
        }
        self.replay_index = None;
        true
    }

    /// Avanza un frame y devuelve las transformaciones que debe dibujar la GUI.
    pub fn step(&mut self, frame: PreviewFrame) -> Result<PreviewStep, PreviewError> {
        let replaying = self.replay_index.is_some();
        let frame = if let Some(index) = self.replay_index {
            if let Some(recorded) = self.frames.get(index).copied() {
                if index + 1 >= self.frames.len() {
                    self.replay_index = None;
                } else {
                    self.replay_index = Some(index + 1);
                }
                recorded
            } else {
                self.replay_index = None;
                frame
            }
        } else {
            frame
        };
        if !frame.is_finite() {
            return Err(PreviewError::InvalidFrame);
        }
        if self.recording && !replaying {
            if self.frames.len() == MAX_PREVIEW_FRAMES {
                self.frames.remove(0);
            }
            self.frames.push(frame);
        }
        self.input = frame.into();
        let delta_ns = frame.elapsed_ns.saturating_sub(self.elapsed_ns);
        self.elapsed_ns = frame.elapsed_ns;
        self.accumulator_ns += u128::from(delta_ns);

        let mut substeps = 0;
        while self.accumulator_ns >= u128::from(PREVIEW_FIXED_DT_NS)
            && substeps < PREVIEW_MAX_SUBSTEPS
        {
            self.accumulator_ns -= u128::from(PREVIEW_FIXED_DT_NS);
            self.integrate(PREVIEW_FIXED_DT_NS as f32 * 1e-9);
            self.tick_count += 1;
            substeps += 1;
        }
        self.dropped_ns = if substeps == PREVIEW_MAX_SUBSTEPS
            && self.accumulator_ns >= u128::from(PREVIEW_FIXED_DT_NS)
        {
            let dropped = self.accumulator_ns as u64;
            self.accumulator_ns = 0;
            dropped
        } else {
            0
        };
        self.frame_count += 1;
        self.last_substeps = substeps;
        self.last_alpha = self.accumulator_ns as f32 / PREVIEW_FIXED_DT_NS as f32;

        Ok(PreviewStep {
            transforms: self
                .transforms
                .iter()
                .map(|(&id, transform)| (id, *transform))
                .collect(),
            substeps,
            alpha: self.last_alpha,
        })
    }

    /// Huella determinista de contadores, input y estados ordenados.
    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut hash = HASH_SEED;
        hash_u64(&mut hash, self.tick_count);
        hash_u64(&mut hash, self.frame_count);
        hash_u64(&mut hash, u64::from(self.last_substeps));
        hash_u64(&mut hash, self.dropped_ns);
        hash_u64(&mut hash, u64::from(self.input.keys));
        hash_u64(&mut hash, u64::from(self.input.mouse));
        hash_f32(&mut hash, self.input.cursor_x);
        hash_f32(&mut hash, self.input.cursor_y);
        hash_f32(&mut hash, self.input.scroll_x);
        hash_f32(&mut hash, self.input.scroll_y);
        for (id, transform) in &self.transforms {
            hash_u64(&mut hash, *id);
            for value in transform.translation {
                hash_f32(&mut hash, value);
            }
            for value in transform.rotation {
                hash_f32(&mut hash, value);
            }
            for value in transform.scale {
                hash_f32(&mut hash, value);
            }
            if let Some(body) = self.bodies.get(id) {
                hash_f32(&mut hash, body.velocity);
            }
        }
        if let Ok(json) = self.snapshot.to_json() {
            hash_str(&mut hash, &json);
        }
        hash
    }

    fn integrate(&mut self, dt: f32) {
        let floor = self.floor;
        for (&id, body) in self.bodies.iter_mut() {
            if let Some(transform) = self.transforms.get_mut(&id) {
                let mut velocity = body.velocity + PREVIEW_GRAVITY * dt;
                let mut y = transform.translation[1] + velocity * dt;
                if !y.is_finite() || y <= floor {
                    y = floor;
                    velocity = 0.0;
                }
                transform.translation[1] = y;
                body.velocity = velocity;
            }
        }
    }

    fn reset_runtime(&mut self) {
        self.elapsed_ns = 0;
        self.accumulator_ns = 0;
        self.tick_count = 0;
        self.frame_count = 0;
        self.last_substeps = 0;
        self.last_alpha = 0.0;
        self.dropped_ns = 0;
        self.input = PreviewInput::default();
        self.transforms.clear();
        for (id, body) in &mut self.bodies {
            *body = PreviewBody { velocity: 0.0 };
            if let Some(entity) = self
                .snapshot
                .entities
                .iter()
                .find(|entity| entity.id == *id)
            {
                self.transforms.insert(*id, entity.transform);
            }
        }
    }
}

/// Suelo derivado de la escena, igual que en el Play anterior.
#[must_use]
pub fn floor_y(scene: &Scene) -> f32 {
    let lowest = scene
        .entities
        .iter()
        .filter(|entity| {
            entity
                .components
                .iter()
                .any(|component| matches!(component, Component::Collider2D { .. }))
        })
        .map(|entity| entity.transform.translation[1])
        .fold(f32::INFINITY, f32::min);
    if lowest.is_finite() {
        lowest - PREVIEW_FLOOR_MARGIN
    } else {
        0.0
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(HASH_PRIME);
}

fn hash_f32(hash: &mut u64, value: f32) {
    hash_u64(hash, value.to_bits().into());
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    hash_u64(hash, bytes.len() as u64);
    for byte in bytes {
        hash_u64(hash, u64::from(*byte));
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_bytes(hash, value.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_scenes::{SceneEntity, Shape2D};

    fn scene_with_dynamic(id: u64, y: f32) -> Scene {
        let mut entity = SceneEntity::new(id);
        entity.transform.translation = [0.0, y, 0.0];
        entity.components.push(Component::Collider2D {
            shape: Shape2D::Ball { radius: 0.5 },
            body: BodyType::Dynamic,
        });
        let mut scene = Scene::new();
        scene.entities.push(entity);
        scene
    }

    fn frame(step: u64, input: PreviewInput) -> PreviewFrame {
        input.frame(step * PREVIEW_FIXED_DT_NS)
    }

    #[test]
    fn input_uses_the_bridge_bit_layout() {
        let input = PreviewInput::default()
            .with_key(1, true)
            .with_key(9, true)
            .with_mouse(3, true);
        assert_eq!(input.keys(), 1 | (1 << 8));
        assert_eq!(input.mouse(), 1 << 2);
        let frame = input.frame(PREVIEW_FIXED_DT_NS);
        assert!(frame.key_down(1));
        assert!(frame.key_down(9));
        assert!(!frame.key_down(2));
        assert!(frame.mouse_down(3));
        assert!(!frame.mouse_down(2));
        assert_eq!(
            PreviewInput::default().with_key(10, true).keys(),
            0,
            "códigos fuera de 1..=9 se ignoran"
        );
    }

    #[test]
    fn invalid_frames_are_rejected() {
        let scene = scene_with_dynamic(1, 4.0);
        let mut session = PreviewSession::start(&scene);
        let bad = PreviewInput::default()
            .with_cursor(f32::NAN, 0.0)
            .frame(PREVIEW_FIXED_DT_NS);
        assert_eq!(session.step(bad), Err(PreviewError::InvalidFrame));
        assert_eq!(session.frame_count(), 0);
    }

    #[test]
    fn fixed_steps_are_deterministic_and_do_not_touch_the_scene() {
        let scene = scene_with_dynamic(1, 4.0);
        let mut first = PreviewSession::start(&scene);
        let mut second = PreviewSession::start(&scene);
        let frames: Vec<_> = (1..=6).map(|n| frame(n, PreviewInput::default())).collect();
        for frame in frames {
            let one = first.step(frame).unwrap();
            let two = second.step(frame).unwrap();
            assert_eq!(one, two);
        }
        assert_eq!(first.tick_count(), 6);
        assert_eq!(first.last_substeps(), 1);
        assert!(first.transforms()[&1].translation[1] < 4.0);
        assert_eq!(first.state_hash(), second.state_hash());
        assert_eq!(scene.entities[0].transform.translation[1], 4.0);
        assert_eq!(first.snapshot(), &scene);
    }

    #[test]
    fn recorded_frames_reproduce_the_same_hash() {
        let scene = scene_with_dynamic(7, 3.0);
        let mut session = PreviewSession::start(&scene);
        session.begin_recording();
        for n in 1..=12 {
            let input = PreviewInput::default().with_key(3, n % 2 == 0);
            session.step(frame(n, input)).unwrap();
        }
        assert_eq!(session.end_recording(), 12);
        let expected = session.state_hash();
        let frames = session.recorded_frames().to_vec();
        assert!(session.start_replay());
        assert!(session.input().keys() == 0);
        for _ in 0..12 {
            session.step(frame(999, PreviewInput::default())).unwrap();
        }
        assert!(!session.is_replay_playing());
        assert_eq!(session.state_hash(), expected);
        assert_ne!(frames[0].keys(), frames[1].keys());
    }

    #[test]
    fn external_frames_are_validated() {
        let scene = scene_with_dynamic(1, 2.0);
        let mut session = PreviewSession::start(&scene);
        let bad = PreviewInput::default()
            .with_scroll(f32::INFINITY, 0.0)
            .frame(1);
        assert_eq!(session.load_frames(&[bad]), Err(PreviewError::InvalidFrame));
        let good = frame(1, PreviewInput::default());
        assert_eq!(session.load_frames(&[good]), Ok(1));
        assert!(session.start_replay());
        assert!(
            !session.start_replay(),
            "no puede iniciar dos reproducciones"
        );
    }

    #[test]
    fn floor_comes_from_the_lowest_collider() {
        let mut scene = scene_with_dynamic(1, 3.0);
        let mut fixed = SceneEntity::new(2);
        fixed.transform.translation = [0.0, -11.9, 0.0];
        fixed.components.push(Component::Collider2D {
            shape: Shape2D::Ball { radius: 0.5 },
            body: BodyType::Fixed,
        });
        scene.entities.push(fixed);
        assert_eq!(floor_y(&scene), -12.9);
        assert_eq!(floor_y(&Scene::new()), 0.0);
    }
}
