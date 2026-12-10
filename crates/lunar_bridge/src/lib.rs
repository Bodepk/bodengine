//! Frontera `cxx` hacia la API pública C++ (ADR-004, ampliada en ADR-021).
//!
//! `Game` es una clase abstracta C++ que el juego implementa; Rust posee la
//! ventana, el reloj, la física y el render, y C++ solo entrega órdenes de
//! dibujo. Ningún tipo de `wgpu`, `Renderer` o Rapier cruza esta frontera.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;

use std::time::{Duration, Instant, SystemTime};

use lunar_assets::{
    ImageHandle, ImageStore,
    gltf::{GltfHandle, GltfStore},
};
use lunar_audio::{AudioHandle, AudioPlayer, AudioStore, SoundHandle};
use lunar_core::{
    Clock, Engine as CoreEngine, EngineConfig as CoreEngineConfig, InputState, Key, ManualClock,
    SystemClock, Tick,
};
use lunar_math::{Vec2, Vec3};
use lunar_physics2d::{
    BodyDesc2D, BodyId, BodyType2D, ColliderDesc2D, ColliderId, PhysicsWorld2D, Shape2D,
};
use lunar_physics3d::{
    BodyDesc3D, BodyId as BodyId3D, BodyType3D, ColliderDesc3D, ColliderId as ColliderId3D,
    PhysicsWorld3D, Shape3D as PhysicsShape3D,
};
use lunar_platform::{PlatformApp, WindowConfig};
use lunar_render::{Renderer, SpriteDraw as RenderSpriteDraw, SpriteId};
use lunar_render3d::{MeshDraw, MeshId, Renderer3D};

use lunar_editor::{EditorCommand, EditorDocument};
use lunar_scenes::{BodyType, Component, Scene, Shape2D as SceneShape2D, Transform};

mod preview_adapter;
pub use preview_adapter::{preview_frame_from_replay, replay_frame_from_preview};

/// Motor opaco expuesto a C++.
pub struct Engine {
    inner: CoreEngine,
    manual_clock: ManualClock,
    system_clock: SystemClock,
    input_snapshot: InputState,
    /// Generación ya entregada a C++; evita repetir flancos en frames sin ticks (ADR-054).
    input_epoch: u64,
    mouse: MouseState,
    mouse_snapshot: MouseSnapshot,
    last_tick: Tick,
    cpu_ns: u64,
    render_ns: u64,
    /// Siempre el delta del último frame; `tick_system` usa `last_system_ns` como timestamp.
    last_elapsed_ns: u64,
    last_system_ns: u64,
    logs: std::collections::VecDeque<ffi::LogEntryCpp>,
    next_log_seq: u64,
    replay_frames: Vec<ffi::ReplayFrameCpp>,
    replay_recording: bool,
    replay_playing: bool,
    replay_index: usize,
    physics: PhysicsWorld2D,
    physics3d: PhysicsWorld3D,
    bodies: HashMap<u64, BodyId>,
    colliders: HashMap<u64, ColliderId>,
    collider_ids: HashMap<ColliderId, u64>,
    next_body: u64,
    next_collider: u64,
    bodies3d: HashMap<u64, BodyId3D>,
    colliders3d: HashMap<u64, ColliderId3D>,
    collider_ids3d: HashMap<ColliderId3D, u64>,
    next_body3d: u64,
    next_collider3d: u64,
    /// Eventos de colisión pendientes, con ids públicos de la bridge (ADR-057).
    collision_events_2d: Vec<ffi::CollisionEventCpp>,
    collision_events_3d: Vec<ffi::CollisionEventCpp>,
    assets_dir: PathBuf,
    images: ImageStore,
    image_ids: HashMap<u64, ImageHandle>,
    next_image: u64,
    gltfs: GltfStore,
    gltf_ids: HashMap<u64, GltfHandle>,
    next_gltf: u64,
    render3d: Renderer3D,
    sounds: AudioStore,
    sound_ids: HashMap<u64, SoundHandle>,
    next_sound: u64,
    player: AudioPlayer,
    plays: HashMap<u64, AudioHandle>,
    next_play: u64,
    editor: Option<EditorDocument>,
    scene_path: Option<PathBuf>,
    scene_relative: String,
    scene_stamp: Option<SceneStamp>,
    sprites: Vec<SpriteDef>,
    sprite_ids: HashMap<u64, usize>,
    uploaded: Vec<Option<SpriteId>>,
    retired: Vec<bool>,
    pending_release: Vec<SpriteId>,
    next_sprite: u64,
    draws: Vec<PendingDraw>,
    invalid_draws: u32,
    viewport: ffi::ViewportInfo,
}

/// Huella barata del archivo de escena para la recarga cooperativa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SceneStamp {
    modified: SystemTime,
    len: u64,
    hash: u64,
}

struct SpriteDef {
    image: u64,
    frame_width: u32,
    frame_height: u32,
}

struct PendingDraw {
    index: usize,
    frame: u32,
    flip_x: bool,
    center: [f32; 2],
    size: [f32; 2],
}

#[derive(Default)]
struct MouseState {
    down: HashSet<u32>,
    just_pressed: HashSet<u32>,
    just_released: HashSet<u32>,
    cursor_x: f64,
    cursor_y: f64,
    cursor_valid: bool,
    scroll_x: f32,
    scroll_y: f32,
    scroll_pixels: bool,
    scroll_pending: bool,
}

impl MouseState {
    fn snapshot(&self) -> MouseSnapshot {
        MouseSnapshot {
            pressed: self.just_pressed.clone(),
            released: self.just_released.clone(),
            scroll_x: self.scroll_x,
            scroll_y: self.scroll_y,
            scroll_pixels: self.scroll_pixels,
            scroll_pending: self.scroll_pending,
        }
    }

    fn end_frame(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
        self.scroll_pending = false;
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
    }
}

#[derive(Default)]
struct MouseSnapshot {
    pressed: HashSet<u32>,
    released: HashSet<u32>,
    scroll_x: f32,
    scroll_y: f32,
    scroll_pixels: bool,
    scroll_pending: bool,
}

fn is_mouse_button(button: u32) -> bool {
    (1..=5).contains(&button)
}

fn empty_tick() -> Tick {
    Tick {
        substeps: 0,
        alpha: 0.0,
        dropped_time: Duration::ZERO,
    }
}

/// FNV-1a sin dependencias, usado para huellas de archivos y de estado.
fn hash_u64(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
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

/// Hashea bits `f32`; Rapier no activa `enhanced-determinism`, así que la
/// igualdad solo se garantiza dentro de la misma compilación y plataforma (ADR-058).
fn hash_f32(hash: &mut u64, value: f32) {
    hash_u64(hash, value.to_bits().into());
}

fn key_code(key: Key) -> u32 {
    match key {
        Key::Escape => 1,
        Key::W => 2,
        Key::A => 3,
        Key::S => 4,
        Key::D => 5,
        Key::ArrowUp => 6,
        Key::ArrowDown => 7,
        Key::ArrowLeft => 8,
        Key::ArrowRight => 9,
        Key::Other => 0,
    }
}

fn from_key_code(code: u32) -> Option<Key> {
    match code {
        1 => Some(Key::Escape),
        2 => Some(Key::W),
        3 => Some(Key::A),
        4 => Some(Key::S),
        5 => Some(Key::D),
        6 => Some(Key::ArrowUp),
        7 => Some(Key::ArrowDown),
        8 => Some(Key::ArrowLeft),
        9 => Some(Key::ArrowRight),
        _ => None,
    }
}

/// Rechaza rutas absolutas y `..` antes de resolverlas dentro de `assets_dir`.
fn safe_asset_path(base: &Path, asset: &str) -> Option<PathBuf> {
    let relative = Path::new(asset);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        })
    {
        return None;
    }
    Some(base.join(relative))
}

impl Engine {
    /// Escena del documento activo; todas las lecturas pasan por el editor.
    fn scene(&self) -> Option<&Scene> {
        self.editor.as_ref().map(EditorDocument::scene)
    }

    /// Filtro barato antes de leer el archivo: fecha y longitud (ADR-058).
    fn file_metadata_stamp(path: &Path) -> Option<(SystemTime, u64)> {
        let metadata = std::fs::metadata(path).ok()?;
        Some((metadata.modified().ok()?, metadata.len()))
    }

    /// Huella del archivo: fecha, longitud y hash FNV-1a, sin dependencias nuevas.
    fn file_stamp_from(path: &Path, modified: SystemTime) -> Option<SceneStamp> {
        let bytes = std::fs::read(path).ok()?;
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in &bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Some(SceneStamp {
            modified,
            len: bytes.len() as u64,
            hash,
        })
    }

    fn file_stamp(path: &Path) -> Option<SceneStamp> {
        let (modified, _) = Self::file_metadata_stamp(path)?;
        Self::file_stamp_from(path, modified)
    }

    /// Instala un documento y recuerda la ruta y la marca de tiempo leídas.
    fn install_scene(&mut self, document: EditorDocument, relative: &str, path: &Path) {
        self.editor = Some(document);
        self.scene_relative = relative.to_owned();
        self.scene_path = Some(path.to_path_buf());
        self.scene_stamp = Self::file_stamp(path);
    }

    fn title(&self) -> String {
        self.inner.config.title.clone()
    }

    fn width(&self) -> u32 {
        self.inner.config.width
    }

    fn height(&self) -> u32 {
        self.inner.config.height
    }

    fn tick_count(&self) -> u64 {
        self.inner.tick_count
    }

    fn frame_count(&self) -> u64 {
        self.inner.frame_count
    }

    fn stats(&self) -> ffi::FrameStats {
        ffi::FrameStats {
            substeps: self.last_tick.substeps,
            alpha: self.last_tick.alpha,
            dropped_ns: self.last_tick.dropped_time.as_nanos() as u64,
            frame_count: self.inner.frame_count,
            tick_count: self.inner.tick_count,
        }
    }

    /// Métricas aditivas del último frame. Los tiempos no gobiernan la simulación.
    fn frame_metrics(&self) -> ffi::FrameMetricsCpp {
        ffi::FrameMetricsCpp {
            cpu_ns: self.cpu_ns,
            render_ns: self.render_ns,
            draws_2d: self.draws.len() as u32,
            draws_3d: self.render3d.draws().len() as u32,
            invalid_draws: self.invalid_draws,
            dropped_ns: self.last_tick.dropped_time.as_nanos() as u64,
            substeps: self.last_tick.substeps,
            frame_count: self.inner.frame_count,
            tick_count: self.inner.tick_count,
        }
    }

    /// Añade una entrada al log estructurado; descarta la más antigua al llenarse.
    fn log_event(&mut self, level: u8, code: u16, a: u64, b: u64) -> bool {
        if level > 4 {
            return false;
        }
        let seq = self.next_log_seq;
        self.next_log_seq += 1;
        if self.logs.len() == 256 {
            self.logs.pop_front();
        }
        self.logs.push_back(ffi::LogEntryCpp {
            seq,
            level,
            code,
            a,
            b,
        });
        true
    }

    fn log_count(&self) -> u32 {
        self.logs.len() as u32
    }

    fn log_entry(&self, index: u32) -> ffi::LogEntryCpp {
        self.logs.get(index as usize).copied().unwrap_or_default()
    }

    /// Máscara de teclado con el mismo significado que los códigos de ADR-006.
    fn key_mask(&self) -> u32 {
        let mut mask = 0;
        for code in 1..=9 {
            if from_key_code(code).is_some_and(|key| self.inner.input().is_down(key)) {
                mask |= 1 << (code - 1);
            }
        }
        mask
    }

    fn mouse_mask(&self) -> u32 {
        let mut mask = 0;
        for button in 1..=5 {
            if self.mouse.down.contains(&button) {
                mask |= 1 << (button - 1);
            }
        }
        mask
    }

    fn capture_input_frame(&self, elapsed_ns: u64) -> ffi::ReplayFrameCpp {
        ffi::ReplayFrameCpp {
            elapsed_ns,
            keys: self.key_mask(),
            mouse: self.mouse_mask(),
            cursor_x: self.mouse.cursor_x as f32,
            cursor_y: self.mouse.cursor_y as f32,
            scroll_x: self.mouse.scroll_x,
            scroll_y: self.mouse.scroll_y,
        }
    }

    fn begin_replay_recording(&mut self) -> bool {
        if self.replay_playing {
            return false;
        }
        self.replay_frames.clear();
        self.replay_recording = true;
        true
    }

    fn end_replay_recording(&mut self) -> u32 {
        self.replay_recording = false;
        self.replay_frames.len() as u32
    }

    fn recorded_frame_count(&self) -> u32 {
        self.replay_frames.len() as u32
    }

    fn recorded_frame(&self, index: u32) -> ffi::ReplayFrameCpp {
        self.replay_frames
            .get(index as usize)
            .copied()
            .unwrap_or_default()
    }

    /// Carga un replay externo; C++ puede reconstruirlo desde disco o desde otra engine.
    fn load_replay_frames(&mut self, frames: &[ffi::ReplayFrameCpp]) -> bool {
        if self.replay_playing {
            return false;
        }
        self.replay_recording = false;
        self.replay_frames.clear();
        let valid = frames.iter().all(|frame| {
            frame.cursor_x.is_finite()
                && frame.cursor_y.is_finite()
                && frame.scroll_x.is_finite()
                && frame.scroll_y.is_finite()
        });
        if !valid {
            return false;
        }
        self.replay_frames.extend_from_slice(frames);
        true
    }

    fn apply_replay_input(&mut self, frame: ffi::ReplayFrameCpp) {
        for code in 1..=9 {
            let Some(key) = from_key_code(code) else {
                continue;
            };
            let down = frame.keys & (1 << (code - 1)) != 0;
            let mut input = self.inner.input_mut();
            if down {
                input.press(key);
            } else {
                input.release(key);
            }
        }
        for button in 1..=5 {
            let down = frame.mouse & (1 << (button - 1)) != 0;
            self.press_mouse(button, down);
        }
        self.set_cursor(frame.cursor_x.into(), frame.cursor_y.into());
        if frame.scroll_x != 0.0 || frame.scroll_y != 0.0 {
            self.add_scroll(frame.scroll_x, frame.scroll_y, false);
        }
    }

    /// Prepara una reproducción desde un estado equivalente al de la grabación.
    fn start_replay_playback(&mut self) -> bool {
        if self.replay_playing || self.replay_frames.is_empty() {
            return false;
        }
        self.replay_recording = false;
        self.replay_playing = true;
        self.replay_index = 0;
        self.manual_clock.set(Duration::ZERO);
        self.inner.reset_timing();
        self.last_elapsed_ns = 0;
        self.last_system_ns = 0;
        self.log_event(2, 2, self.replay_frames.len() as u64, 0);
        true
    }

    fn stop_replay_playback(&mut self) -> bool {
        if !self.replay_playing {
            return false;
        }
        self.replay_playing = false;
        self.log_event(2, 3, self.replay_index as u64, 0);
        true
    }

    fn is_replay_playing(&self) -> bool {
        self.replay_playing
    }

    /// Huella determinista de contadores, input, física y escena, sin tipos FFI nuevos.
    /// Se hashan bits `f32` y Rapier no usa `enhanced-determinism`: la comparación
    /// es válida entre motores equivalentes de la misma plataforma (ADR-058).
    fn state_hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        hash_u64(&mut hash, self.inner.tick_count);
        hash_u64(&mut hash, self.inner.frame_count);
        hash_u64(&mut hash, u64::from(self.last_tick.substeps));
        hash_u64(&mut hash, self.last_tick.dropped_time.as_nanos() as u64);
        hash_u64(&mut hash, u64::from(self.key_mask()));
        hash_u64(&mut hash, u64::from(self.mouse_mask()));
        hash_f32(&mut hash, self.mouse.cursor_x as f32);
        hash_f32(&mut hash, self.mouse.cursor_y as f32);
        hash_f32(&mut hash, self.mouse.scroll_x);
        hash_f32(&mut hash, self.mouse.scroll_y);

        let mut bodies: Vec<_> = self.bodies.iter().collect();
        bodies.sort_by_key(|(id, _)| **id);
        for (id, body) in bodies {
            let Some(state) = self.physics.body_state(*body) else {
                continue;
            };
            hash_u64(&mut hash, *id);
            hash_f32(&mut hash, state.position.x);
            hash_f32(&mut hash, state.position.y);
            hash_f32(&mut hash, state.rotation);
            hash_f32(&mut hash, state.linvel.x);
            hash_f32(&mut hash, state.linvel.y);
        }

        let mut bodies3d: Vec<_> = self.bodies3d.iter().collect();
        bodies3d.sort_by_key(|(id, _)| **id);
        for (id, body) in bodies3d {
            let Some(state) = self.physics3d.body_state(*body) else {
                continue;
            };
            hash_u64(&mut hash, *id);
            hash_f32(&mut hash, state.position.x);
            hash_f32(&mut hash, state.position.y);
            hash_f32(&mut hash, state.position.z);
            hash_f32(&mut hash, state.rotation.x);
            hash_f32(&mut hash, state.rotation.y);
            hash_f32(&mut hash, state.rotation.z);
            hash_f32(&mut hash, state.rotation.w);
            hash_f32(&mut hash, state.linvel.x);
            hash_f32(&mut hash, state.linvel.y);
            hash_f32(&mut hash, state.linvel.z);
        }

        if let Some(editor) = self.editor.as_ref()
            && let Ok(json) = editor.scene().to_json()
        {
            hash_str(&mut hash, &json);
        }
        hash
    }

    fn substeps(&self) -> u32 {
        self.last_tick.substeps
    }

    fn alpha(&self) -> f32 {
        self.last_tick.alpha
    }

    /// Copia el input para C++ una sola vez por flanco (ADR-054).
    fn capture_input_snapshot(&mut self) {
        let mut snapshot = self.inner.input().clone();
        let epoch = snapshot.edge_epoch();
        if epoch == self.input_epoch {
            snapshot.clear_edges();
        }
        self.input_epoch = epoch;
        self.input_snapshot = snapshot;
    }

    /// Avanza el reloj inyectado y devuelve el resultado del frame.
    fn tick(&mut self, elapsed_ns: u64) -> ffi::FrameStats {
        let started = Instant::now();
        self.prune_finished_sounds();
        let replay = if self.replay_playing && self.replay_index < self.replay_frames.len() {
            let frame = self.replay_frames[self.replay_index];
            self.replay_index += 1;
            if self.replay_index == self.replay_frames.len() {
                // El replay se detiene solo al consumar el último frame (ADR-058).
                self.replay_playing = false;
                self.log_event(2, 3, self.replay_index as u64, 0);
            }
            Some(frame)
        } else {
            None
        };
        if let Some(frame) = replay {
            self.apply_replay_input(frame);
        }
        let captured = self.capture_input_frame(elapsed_ns);
        let elapsed = replay.map_or(elapsed_ns, |frame| frame.elapsed_ns);
        self.capture_input_snapshot();
        self.mouse_snapshot = self.mouse.snapshot();
        self.mouse.end_frame();
        if self.replay_recording && replay.is_none() {
            self.replay_frames.push(captured);
        }
        self.manual_clock.advance(Duration::from_nanos(elapsed));
        self.last_tick = self.inner.update(&self.manual_clock);
        self.last_elapsed_ns = elapsed;
        self.cpu_ns = started.elapsed().as_nanos() as u64;
        self.stats()
    }

    /// Avanza con el reloj del sistema; el host lo llama una vez por frame.
    fn tick_system(&mut self) -> ffi::FrameStats {
        let started = Instant::now();
        self.prune_finished_sounds();
        let now = self.system_clock.elapsed().as_nanos() as u64;
        let delta = now.saturating_sub(self.last_system_ns);
        self.last_system_ns = now;
        self.last_elapsed_ns = delta;
        let captured = self.capture_input_frame(delta);
        self.capture_input_snapshot();
        self.mouse_snapshot = self.mouse.snapshot();
        self.mouse.end_frame();
        if self.replay_recording {
            self.replay_frames.push(captured);
        }
        self.last_tick = self.inner.update(&self.system_clock);
        self.cpu_ns = started.elapsed().as_nanos() as u64;
        self.stats()
    }

    fn press_key(&mut self, code: u32, pressed: bool) {
        let Some(key) = from_key_code(code) else {
            return;
        };
        let mut input = self.inner.input_mut();
        if pressed {
            input.press(key);
        } else {
            input.release(key);
        }
    }

    fn is_key_down(&self, code: u32) -> bool {
        from_key_code(code).is_some_and(|key| self.inner.input().is_down(key))
    }

    /// Consulta la pulsación pendiente, preservada antes de `Engine::update` y
    /// entregada una sola vez por flanco (ADR-054).
    fn was_key_pressed(&self, code: u32) -> bool {
        from_key_code(code).is_some_and(|key| self.input_snapshot.was_pressed(key))
    }

    fn mouse_state(&self, button: u32) -> ffi::MouseButtonState {
        ffi::MouseButtonState {
            down: is_mouse_button(button) && self.mouse.down.contains(&button),
            pressed: self.mouse_snapshot.pressed.contains(&button),
            released: self.mouse_snapshot.released.contains(&button),
        }
    }

    fn press_mouse(&mut self, button: u32, pressed: bool) {
        if !is_mouse_button(button) {
            return;
        }
        if pressed {
            if self.mouse.down.insert(button) {
                self.mouse.just_pressed.insert(button);
            }
        } else if self.mouse.down.remove(&button) {
            self.mouse.just_released.insert(button);
        }
    }

    fn set_cursor(&mut self, x: f64, y: f64) {
        if x.is_finite() && y.is_finite() {
            self.mouse.cursor_x = x;
            self.mouse.cursor_y = y;
            self.mouse.cursor_valid = true;
        }
    }

    /// El cursor salió de la ventana o perdió el foco (ADR-054).
    fn clear_cursor(&mut self) {
        self.mouse.cursor_valid = false;
    }

    /// Descarta flancos que ya no puede consumir nadie (ADR-054).
    fn clear_transient_input(&mut self) {
        self.inner.input_mut().clear_edges();
        self.input_snapshot.clear_edges();
        self.mouse.end_frame();
        self.mouse_snapshot = MouseSnapshot::default();
    }

    fn cursor_position(&self) -> ffi::CursorPoint {
        ffi::CursorPoint {
            x: self.mouse.cursor_x as f32,
            y: self.mouse.cursor_y as f32,
            valid: self.mouse.cursor_valid,
        }
    }

    fn cursor_ndc(&self) -> ffi::CursorPoint {
        if !self.mouse.cursor_valid {
            return ffi::CursorPoint::default();
        }
        self.to_ndc(self.mouse.cursor_x as f32, self.mouse.cursor_y as f32)
    }

    fn screen_to_ndc(&self, x: f32, y: f32) -> ffi::CursorPoint {
        self.to_ndc(x, y)
    }

    fn to_ndc(&self, x: f32, y: f32) -> ffi::CursorPoint {
        let width = self.viewport.width;
        let height = self.viewport.height;
        if width == 0 || height == 0 || !x.is_finite() || !y.is_finite() {
            return ffi::CursorPoint::default();
        }
        ffi::CursorPoint {
            x: x / width as f32 * 2.0 - 1.0,
            y: 1.0 - y / height as f32 * 2.0,
            valid: true,
        }
    }

    fn add_scroll(&mut self, x: f32, y: f32, pixels: bool) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        if !self.mouse.scroll_pending || self.mouse.scroll_pixels != pixels {
            self.mouse.scroll_x = 0.0;
            self.mouse.scroll_y = 0.0;
            self.mouse.scroll_pixels = pixels;
        }
        self.mouse.scroll_x += x;
        self.mouse.scroll_y += y;
        self.mouse.scroll_pending = true;
    }

    fn scroll_delta(&self) -> ffi::ScrollDelta {
        ffi::ScrollDelta {
            x: self.mouse_snapshot.scroll_x,
            y: self.mouse_snapshot.scroll_y,
            pixels: self.mouse_snapshot.scroll_pixels,
            valid: self.mouse_snapshot.scroll_pending,
        }
    }

    fn set_gravity(&mut self, x: f32, y: f32) {
        if x.is_finite() && y.is_finite() {
            self.physics.set_gravity(Vec2::new(x, y));
        }
    }

    fn add_body(&mut self, kind: u8, x: f32, y: f32) -> u64 {
        let body_type = match kind {
            1 => BodyType2D::Dynamic,
            // `Sensor` (3) se crea como cuerpo fijo; la condición de sensor se
            // aplica al colisionador con `set_collider_sensor` (ADR-057).
            2 | 3 => BodyType2D::Fixed,
            4 => BodyType2D::KinematicPositionBased,
            _ => return 0,
        };
        let Some(id) = self
            .physics
            .add_body(BodyDesc2D::new(body_type, Vec2::new(x, y)))
        else {
            return 0;
        };
        let public_id = self.next_body;
        self.next_body += 1;
        self.bodies.insert(public_id, id);
        public_id
    }

    fn add_collider(&mut self, body: u64, shape: u8, half_x: f32, half_y: f32) -> u64 {
        let Some(body_id) = self.bodies.get(&body).copied() else {
            return 0;
        };
        let shape = match shape {
            1 => Shape2D::Ball { radius: half_x },
            2 => Shape2D::Cuboid {
                half_extents: Vec2::new(half_x, half_y),
            },
            _ => return 0,
        };
        let Some(id) = self
            .physics
            .add_collider(body_id, ColliderDesc2D::new(shape))
        else {
            return 0;
        };
        let public_id = self.next_collider;
        self.next_collider += 1;
        self.colliders.insert(public_id, id);
        self.collider_ids.insert(id, public_id);
        public_id
    }

    /// Elimina un cuerpo y sus colisionadores (ADR-057).
    fn remove_body(&mut self, body: u64) -> bool {
        let Some(id) = self.bodies.remove(&body) else {
            return false;
        };
        for collider in self.physics.colliders_of(id) {
            if let Some(public) = self.collider_ids.remove(&collider) {
                self.colliders.remove(&public);
            }
        }
        self.physics.remove_body(id)
    }

    /// Elimina un colisionador sin borrar su cuerpo (ADR-057).
    fn remove_collider(&mut self, collider: u64) -> bool {
        let Some(id) = self.colliders.remove(&collider) else {
            return false;
        };
        self.collider_ids.remove(&id);
        self.physics.remove_collider(id)
    }

    /// Fija la velocidad lineal de un cuerpo (ADR-057).
    fn set_linear_velocity(&mut self, body: u64, vx: f32, vy: f32) -> bool {
        let Some(id) = self.bodies.get(&body).copied() else {
            return false;
        };
        self.physics.set_linear_velocity(id, Vec2::new(vx, vy))
    }

    /// Mueve un cuerpo; los kinemáticos usan la posición del siguiente paso (ADR-057).
    fn set_position(&mut self, body: u64, x: f32, y: f32) -> bool {
        let Some(id) = self.bodies.get(&body).copied() else {
            return false;
        };
        self.physics.set_position(id, Vec2::new(x, y))
    }

    /// Mueve un cuerpo kinemático por posición al siguiente paso (ADR-057).
    fn set_next_kinematic_position(&mut self, body: u64, x: f32, y: f32) -> bool {
        let Some(id) = self.bodies.get(&body).copied() else {
            return false;
        };
        self.physics
            .set_next_kinematic_position(id, Vec2::new(x, y))
    }

    /// Bloquea o libera la rotación de un cuerpo (ADR-057).
    fn lock_rotation(&mut self, body: u64, locked: bool) -> bool {
        let Some(id) = self.bodies.get(&body).copied() else {
            return false;
        };
        self.physics.lock_rotation(id, locked)
    }

    /// Marca o desmarca un colisionador como sensor (ADR-057).
    fn set_collider_sensor(&mut self, collider: u64, sensor: bool) -> bool {
        let Some(id) = self.colliders.get(&collider).copied() else {
            return false;
        };
        self.physics.set_collider_sensor(id, sensor)
    }

    /// Activa o desactiva los eventos de colición (ADR-057).
    fn set_collider_events(&mut self, collider: u64, enabled: bool) -> bool {
        let Some(id) = self.colliders.get(&collider).copied() else {
            return false;
        };
        self.physics.set_collider_events(id, enabled)
    }

    fn body_state(&self, body: u64) -> ffi::BodyState {
        let Some(id) = self.bodies.get(&body) else {
            return ffi::BodyState::default();
        };
        let Some(state) = self.physics.body_state(*id) else {
            return ffi::BodyState::default();
        };
        ffi::BodyState {
            valid: true,
            x: state.position.x,
            y: state.position.y,
            vx: state.linvel.x,
            vy: state.linvel.y,
        }
    }

    /// Estado 2D con rotación, sin alterar el POD `BodyState` original (ADR-057).
    fn body_state2d(&self, body: u64) -> ffi::BodyState2DCpp {
        let Some(id) = self.bodies.get(&body).copied() else {
            return ffi::BodyState2DCpp::default();
        };
        let Some(state) = self.physics.body_state(id) else {
            return ffi::BodyState2DCpp::default();
        };
        ffi::BodyState2DCpp {
            valid: true,
            x: state.position.x,
            y: state.position.y,
            rotation: state.rotation,
            vx: state.linvel.x,
            vy: state.linvel.y,
        }
    }

    /// Número de eventos de colisión 2D del último paso (ADR-057).
    fn collision_event_count2d(&self) -> u32 {
        self.collision_events_2d.len() as u32
    }

    /// Evento de colisión 2D por índice; devuelve un POD vacío si el índice es inválido.
    fn collision_event2d(&self, index: u32) -> ffi::CollisionEventCpp {
        self.collision_events_2d
            .get(index as usize)
            .copied()
            .unwrap_or_default()
    }

    fn apply_impulse(&mut self, body: u64, x: f32, y: f32) -> bool {
        let Some(id) = self.bodies.get(&body).copied() else {
            return false;
        };
        self.physics.apply_impulse(id, Vec2::new(x, y))
    }

    fn cast_ray(
        &self,
        origin_x: f32,
        origin_y: f32,
        direction_x: f32,
        direction_y: f32,
        max_toi: f32,
    ) -> ffi::RayHit {
        let Some(hit) = self.physics.cast_ray(
            Vec2::new(origin_x, origin_y),
            Vec2::new(direction_x, direction_y),
            max_toi,
        ) else {
            return ffi::RayHit::default();
        };
        ffi::RayHit {
            hit: true,
            collider: self.collider_ids.get(&hit.collider).copied().unwrap_or(0),
            toi: hit.toi,
        }
    }

    fn step_physics(&mut self, dt: f32) -> bool {
        if self.physics.step(dt).is_err() {
            self.collision_events_2d.clear();
            return false;
        }
        self.collision_events_2d = self
            .physics
            .drain_collision_events()
            .into_iter()
            .map(|event| ffi::CollisionEventCpp {
                first: self.collider_ids.get(&event.first).copied().unwrap_or(0),
                second: self.collider_ids.get(&event.second).copied().unwrap_or(0),
                started: event.started,
                sensor: event.sensor,
            })
            .collect();
        true
    }

    fn set_gravity3d(&mut self, x: f32, y: f32, z: f32) {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            self.physics3d.set_gravity(Vec3::new(x, y, z));
        }
    }

    fn add_body3d(&mut self, kind: u8, x: f32, y: f32, z: f32) -> u64 {
        let body_type = match kind {
            1 => BodyType3D::Dynamic,
            2 => BodyType3D::Fixed,
            // 3 es el valor histórico del SDK; 4 coincide con `game.h` (ADR-057).
            3 | 4 => BodyType3D::KinematicPositionBased,
            _ => return 0,
        };
        if ![x, y, z].iter().all(|value| value.is_finite()) {
            return 0;
        }
        let Some(id) = self
            .physics3d
            .add_body(BodyDesc3D::new(body_type, Vec3::new(x, y, z)))
        else {
            return 0;
        };
        let public_id = self.next_body3d;
        self.next_body3d += 1;
        self.bodies3d.insert(public_id, id);
        public_id
    }

    fn add_collider3d(
        &mut self,
        body: u64,
        shape: u8,
        half_x: f32,
        half_y: f32,
        half_z: f32,
    ) -> u64 {
        let Some(body_id) = self.bodies3d.get(&body).copied() else {
            return 0;
        };
        let shape = match shape {
            1 => PhysicsShape3D::Ball {
                radius: half_x.max(0.0),
            },
            2 => PhysicsShape3D::Cuboid {
                half_extents: Vec3::new(half_x.max(0.0), half_y.max(0.0), half_z.max(0.0)),
            },
            3 => PhysicsShape3D::Capsule {
                half_height: half_x.max(0.0),
                radius: half_y.max(0.0),
            },
            _ => return 0,
        };
        if !half_x.is_finite() || !half_y.is_finite() || !half_z.is_finite() {
            return 0;
        }
        let Some(id) = self
            .physics3d
            .add_collider(body_id, ColliderDesc3D::new(shape))
        else {
            return 0;
        };
        let public_id = self.next_collider3d;
        self.next_collider3d += 1;
        self.colliders3d.insert(public_id, id);
        self.collider_ids3d.insert(id, public_id);
        public_id
    }

    /// Elimina un cuerpo 3D y sus colisionadores (ADR-057).
    fn remove_body3d(&mut self, body: u64) -> bool {
        let Some(id) = self.bodies3d.remove(&body) else {
            return false;
        };
        for collider in self.physics3d.colliders_of(id) {
            if let Some(public) = self.collider_ids3d.remove(&collider) {
                self.colliders3d.remove(&public);
            }
        }
        self.physics3d.remove_body(id)
    }

    /// Elimina un colisionador 3D sin borrar su cuerpo (ADR-057).
    fn remove_collider3d(&mut self, collider: u64) -> bool {
        let Some(id) = self.colliders3d.remove(&collider) else {
            return false;
        };
        self.collider_ids3d.remove(&id);
        self.physics3d.remove_collider(id)
    }

    /// Fija la velocidad lineal de un cuerpo 3D (ADR-057).
    fn set_linear_velocity3d(&mut self, body: u64, vx: f32, vy: f32, vz: f32) -> bool {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return false;
        };
        self.physics3d
            .set_linear_velocity(id, Vec3::new(vx, vy, vz))
    }

    /// Mueve un cuerpo 3D; los kinemáticos usan el próximo paso (ADR-057).
    fn set_position3d(&mut self, body: u64, x: f32, y: f32, z: f32) -> bool {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return false;
        };
        self.physics3d.set_position(id, Vec3::new(x, y, z))
    }

    /// Mueve un cuerpo cinemático 3D al siguiente paso (ADR-057).
    fn set_next_kinematic_position3d(&mut self, body: u64, x: f32, y: f32, z: f32) -> bool {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return false;
        };
        self.physics3d
            .set_next_kinematic_position(id, Vec3::new(x, y, z))
    }

    /// Bloquea o libera la rotación de un cuerpo 3D (ADR-057).
    fn lock_rotation3d(&mut self, body: u64, locked: bool) -> bool {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return false;
        };
        self.physics3d.lock_rotation(id, locked)
    }

    /// Marca o desmarca un colisionador 3D como sensor (ADR-057).
    fn set_collider_sensor3d(&mut self, collider: u64, sensor: bool) -> bool {
        let Some(id) = self.colliders3d.get(&collider).copied() else {
            return false;
        };
        self.physics3d.set_collider_sensor(id, sensor)
    }

    /// Activa o desactiva los eventos de colición 3D (ADR-057).
    fn set_collider_events3d(&mut self, collider: u64, enabled: bool) -> bool {
        let Some(id) = self.colliders3d.get(&collider).copied() else {
            return false;
        };
        self.physics3d.set_collider_events(id, enabled)
    }

    /// Número de eventos de colisión 3D del último paso (ADR-057).
    fn collision_event_count3d(&self) -> u32 {
        self.collision_events_3d.len() as u32
    }

    /// Evento de colisión 3D por índice; POD vacío si el índice es inválido.
    fn collision_event3d(&self, index: u32) -> ffi::CollisionEventCpp {
        self.collision_events_3d
            .get(index as usize)
            .copied()
            .unwrap_or_default()
    }

    fn body_state3d(&self, body: u64) -> ffi::BodyState3DCpp {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return ffi::BodyState3DCpp::default();
        };
        let Some(state) = self.physics3d.body_state(id) else {
            return ffi::BodyState3DCpp::default();
        };
        ffi::BodyState3DCpp {
            valid: true,
            x: state.position.x,
            y: state.position.y,
            z: state.position.z,
            qx: state.rotation.x,
            qy: state.rotation.y,
            qz: state.rotation.z,
            qw: state.rotation.w,
            vx: state.linvel.x,
            vy: state.linvel.y,
            vz: state.linvel.z,
        }
    }

    fn apply_impulse3d(&mut self, body: u64, x: f32, y: f32, z: f32) -> bool {
        let Some(id) = self.bodies3d.get(&body).copied() else {
            return false;
        };
        self.physics3d.apply_impulse(id, Vec3::new(x, y, z))
    }

    #[allow(clippy::too_many_arguments)] // origen, dirección y distancia como escalares POD
    fn cast_ray3d(
        &self,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        direction_x: f32,
        direction_y: f32,
        direction_z: f32,
        max_toi: f32,
    ) -> ffi::RayHit3DCpp {
        let Some(hit) = self.physics3d.cast_ray(
            Vec3::new(origin_x, origin_y, origin_z),
            Vec3::new(direction_x, direction_y, direction_z),
            max_toi,
        ) else {
            return ffi::RayHit3DCpp::default();
        };
        ffi::RayHit3DCpp {
            hit: true,
            collider: self.collider_ids3d.get(&hit.collider).copied().unwrap_or(0),
            toi: hit.toi,
        }
    }

    fn step_physics3d(&mut self, dt: f32) -> bool {
        if self.physics3d.step(dt).is_err() {
            self.collision_events_3d.clear();
            return false;
        }
        self.collision_events_3d = self
            .physics3d
            .drain_collision_events()
            .into_iter()
            .map(|event| ffi::CollisionEventCpp {
                first: self.collider_ids3d.get(&event.first).copied().unwrap_or(0),
                second: self.collider_ids3d.get(&event.second).copied().unwrap_or(0),
                started: event.started,
                sensor: event.sensor,
            })
            .collect();
        true
    }

    fn load_gltf(&mut self, asset: &str) -> u64 {
        let Some(path) = safe_asset_path(&self.assets_dir, asset) else {
            return 0;
        };
        let Ok(handle) = self.gltfs.load_from_path(path) else {
            return 0;
        };
        let public_id = self.next_gltf;
        self.next_gltf += 1;
        self.gltf_ids.insert(public_id, handle);
        public_id
    }

    fn define_mesh(&mut self, gltf: u64, mesh: u32, primitive: u32) -> u64 {
        let Some(handle) = self.gltf_ids.get(&gltf).copied() else {
            return 0;
        };
        let Some(document) = self.gltfs.get(handle) else {
            return 0;
        };
        let Ok(id) = self
            .render3d
            .from_gltf(document, mesh as usize, primitive as usize)
        else {
            return 0;
        };
        id.get()
    }

    fn mesh_vertex_count(&self, mesh: u64) -> u32 {
        self.render3d
            .vertex_count(MeshId::from_u64(mesh))
            .unwrap_or_default() as u32
    }

    fn mesh_index_count(&self, mesh: u64) -> u32 {
        self.render3d
            .index_count(MeshId::from_u64(mesh))
            .unwrap_or_default() as u32
    }

    #[allow(clippy::too_many_arguments)] // parámetros vectoriales explícitos para la ABI C++
    fn set_camera3d(
        &mut self,
        eye_x: f32,
        eye_y: f32,
        eye_z: f32,
        target_x: f32,
        target_y: f32,
        target_z: f32,
        up_x: f32,
        up_y: f32,
        up_z: f32,
        fov: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> bool {
        self.render3d.set_camera(
            [eye_x, eye_y, eye_z],
            [target_x, target_y, target_z],
            [up_x, up_y, up_z],
            fov,
            aspect,
            near,
            far,
        )
    }

    fn view_projection3d(&self) -> ffi::Mat4Cpp {
        ffi::Mat4Cpp {
            values: self.render3d.view_projection(),
        }
    }

    /// Acumula las órdenes 3D al registro CPU del frame (ADR-025/058).
    /// `begin_render` reinicia la cola; `submit_sprites`, en cambio, sustituye la suya.
    fn submit_mesh_draws(&mut self, draws: &[ffi::MeshDrawCpp]) -> bool {
        let pending: Vec<MeshDraw> = draws
            .iter()
            .map(|draw| MeshDraw {
                mesh: draw.mesh,
                model: draw.model,
                color: draw.color,
            })
            .collect();
        self.render3d.submit(&pending)
    }

    fn mesh_draw_count(&self) -> u32 {
        self.render3d.draws().len() as u32
    }

    fn mesh_draw(&self, index: u32) -> ffi::MeshDrawCpp {
        let Some(draw) = self.render3d.draws().get(index as usize) else {
            return ffi::MeshDrawCpp::default();
        };
        ffi::MeshDrawCpp {
            mesh: draw.mesh,
            model: draw.model,
            color: draw.color,
        }
    }

    fn load_scene(&mut self, path: &str) -> bool {
        let Some(resolved) = safe_asset_path(&self.assets_dir, path) else {
            return false;
        };
        let Ok(mut scene) = Scene::load_from_path(&resolved) else {
            return false;
        };
        if scene.normalize_asset_paths().is_err() {
            return false;
        }
        let Ok(document) = EditorDocument::from_scene(scene) else {
            return false;
        };
        self.install_scene(document, path, &resolved);
        true
    }

    /// Guarda el documento en la ruta indicada y la recuerda para futuras recargas.
    fn save_scene(&mut self, path: &str) -> bool {
        let Some(resolved) = safe_asset_path(&self.assets_dir, path) else {
            return false;
        };
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        if editor.save_to_path(&resolved).is_err() {
            return false;
        }
        self.scene_relative = path.to_owned();
        self.scene_path = Some(resolved.clone());
        self.scene_stamp = Self::file_stamp(&resolved);
        true
    }

    /// Alias de `save_scene`, explícito para los callers de C++.
    fn save_scene_as(&mut self, path: &str) -> bool {
        self.save_scene(path)
    }

    /// Guarda en la última ruta conocida, sin permitir cambiarla desde C++.
    fn save_scene_current(&mut self) -> bool {
        if self.scene_path.is_none() {
            return false;
        }
        let relative = self.scene_relative.clone();
        self.save_scene(&relative)
    }

    fn scene_path(&self) -> String {
        self.scene_relative.clone()
    }

    fn scene_is_dirty(&self) -> bool {
        self.editor.as_ref().is_some_and(|editor| editor.is_dirty())
    }

    fn scene_can_undo(&self) -> bool {
        self.editor.as_ref().is_some_and(|editor| editor.can_undo())
    }

    fn scene_can_redo(&self) -> bool {
        self.editor.as_ref().is_some_and(|editor| editor.can_redo())
    }

    fn scene_undo(&mut self) -> bool {
        self.editor.as_mut().is_some_and(EditorDocument::undo)
    }

    fn scene_redo(&mut self) -> bool {
        self.editor.as_mut().is_some_and(EditorDocument::redo)
    }

    fn editor_create_entity(&mut self, id: u64, name: &str) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        let name = (!name.is_empty()).then(|| name.to_owned());
        editor
            .apply(EditorCommand::CreateEntity { id, name })
            .is_ok()
    }

    fn editor_delete_entity(&mut self, id: u64) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        editor.apply(EditorCommand::DeleteEntity { id }).is_ok()
    }

    fn editor_rename_entity(&mut self, id: u64, name: &str) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        let name = (!name.is_empty()).then(|| name.to_owned());
        editor
            .apply(EditorCommand::RenameEntity { id, name })
            .is_ok()
    }

    /// Sustituye la transformación completa; los arrays se pasan como escalares POD.
    #[allow(clippy::too_many_arguments)] // vectoriales y cuaternión en la ABI C++
    fn editor_set_transform(
        &mut self,
        id: u64,
        tx: f32,
        ty: f32,
        tz: f32,
        qx: f32,
        qy: f32,
        qz: f32,
        qw: f32,
        sx: f32,
        sy: f32,
        sz: f32,
    ) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        let transform = Transform {
            translation: [tx, ty, tz],
            rotation: [qx, qy, qz, qw],
            scale: [sx, sy, sz],
        };
        editor
            .apply(EditorCommand::SetTransform { id, transform })
            .is_ok()
    }

    /// Recarga explícita: reemplaza el documento aunque tenga cambios sin guardar.
    fn reload_scene(&mut self) -> bool {
        if self.scene_path.is_none() {
            return false;
        }
        let relative = self.scene_relative.clone();
        self.load_scene(&relative)
    }

    /// Recarga cooperativa: solo actúa si el archivo cambió y no hay cambios locales.
    fn poll_scene_reload(&mut self) -> bool {
        let Some(path) = self.scene_path.clone() else {
            return false;
        };
        if self.scene_is_dirty() {
            return false;
        }
        let Some((modified, len)) = Self::file_metadata_stamp(&path) else {
            return false;
        };
        if self
            .scene_stamp
            .is_some_and(|cached| cached.modified == modified && cached.len == len)
        {
            return false; // camino rápido: ni lectura ni hash
        }
        let Some(stamp) = Self::file_stamp_from(&path, modified) else {
            return false;
        };
        if self.scene_stamp == Some(stamp) {
            return false;
        }
        if self
            .scene_stamp
            .is_some_and(|cached| cached.len == stamp.len && cached.hash == stamp.hash)
        {
            // Un `touch` no cambió el contenido: refresca la fecha y no recarga.
            self.scene_stamp = Some(stamp);
            return false;
        }
        let relative = self.scene_relative.clone();
        self.load_scene(&relative)
    }

    fn entity_count(&self) -> u32 {
        self.scene().map_or(0, |scene| scene.entities.len() as u32)
    }

    fn entity(&self, index: u32) -> ffi::EntityInfo {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::EntityInfo::default();
        };
        let mut info = ffi::EntityInfo {
            id: entity.id,
            name: entity.name.clone().unwrap_or_default(),
            x: entity.transform.translation[0],
            y: entity.transform.translation[1],
            scale_x: entity.transform.scale[0],
            scale_y: entity.transform.scale[1],
            ..Default::default()
        };
        for component in &entity.components {
            match component {
                Component::Image { asset } | Component::Sprite { asset, .. } => {
                    info.image_asset = asset.clone();
                }
                Component::Collider2D { shape, body } => {
                    info.body_kind = match body {
                        BodyType::Dynamic => 1,
                        BodyType::Fixed => 2,
                        BodyType::Sensor => 3,
                    };
                    match shape {
                        SceneShape2D::Ball { radius } => {
                            info.shape_kind = 1;
                            info.half_x = *radius;
                            info.half_y = *radius;
                        }
                        SceneShape2D::Cuboid { half_extents } => {
                            info.shape_kind = 2;
                            info.half_x = half_extents[0];
                            info.half_y = half_extents[1];
                        }
                    }
                }
                _ => {}
            }
        }
        info
    }

    /// Evalúa un clip de sprite de la escena cargada (ADR-128, H55).
    fn scene_sprite_animation_sample(
        &self,
        entity_id: u64,
        clip_name: &str,
        elapsed_ns: u64,
    ) -> ffi::AnimationSampleCpp {
        let Some(scene) = self.scene() else {
            return ffi::AnimationSampleCpp::default();
        };
        let Some(entity) = scene.entities.iter().find(|entity| entity.id == entity_id) else {
            return ffi::AnimationSampleCpp::default();
        };
        for component in &entity.components {
            let Component::Sprite {
                meta, animations, ..
            } = component
            else {
                continue;
            };
            let Some(clip) = animations.iter().find(|clip| clip.name == clip_name) else {
                continue;
            };
            return match clip.sample(*meta, elapsed_ns) {
                Ok(sample) => ffi::AnimationSampleCpp {
                    frame: sample.frame,
                    finished: sample.finished,
                    valid: true,
                },
                Err(_) => ffi::AnimationSampleCpp::default(),
            };
        }
        ffi::AnimationSampleCpp::default()
    }

    /// Instancia un prefab en la escena cargada (ADR-129, H56).
    ///
    /// Devuelve el número de entidades insertadas, o 0 si no hay documento,
    /// el prefab no existe o los ids colisionan. No escribe en disco.
    fn scene_instantiate_prefab(&mut self, name: &str, next_id: u64) -> u32 {
        let Some(entities) = self
            .scene()
            .and_then(|scene| scene.instantiate_prefab(name, next_id))
        else {
            return 0;
        };
        let count = entities.len() as u32;
        let Some(editor) = self.editor.as_mut() else {
            return 0;
        };
        if editor
            .apply(EditorCommand::PasteEntities { entities })
            .is_err()
        {
            return 0;
        }
        count
    }

    fn scene_name(&self) -> String {
        self.scene()
            .and_then(|scene| scene.name.clone())
            .unwrap_or_default()
    }

    fn scene_prefab_count(&self) -> u32 {
        self.scene().map_or(0, |scene| scene.prefabs.len() as u32)
    }

    fn scene_prefab_name(&self, index: u32) -> String {
        self.scene()
            .and_then(|scene| scene.prefabs.get(index as usize))
            .map(|prefab| prefab.name.clone())
            .unwrap_or_default()
    }

    fn scene_entity_info(&self, index: u32) -> ffi::EntityInfoV2 {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::EntityInfoV2::default();
        };
        let mut info = ffi::EntityInfoV2 {
            id: entity.id,
            name: entity.name.clone().unwrap_or_default(),
            tx: entity.transform.translation[0],
            ty: entity.transform.translation[1],
            tz: entity.transform.translation[2],
            qx: entity.transform.rotation[0],
            qy: entity.transform.rotation[1],
            qz: entity.transform.rotation[2],
            qw: entity.transform.rotation[3],
            sx: entity.transform.scale[0],
            sy: entity.transform.scale[1],
            sz: entity.transform.scale[2],
            component_count: entity.components.len() as u32,
            ..Default::default()
        };
        for component in &entity.components {
            match component {
                Component::Sprite { .. } => info.has_sprite = true,
                Component::Audio { .. } => info.has_audio = true,
                Component::PrefabRef { .. } => info.has_prefab_ref = true,
                Component::Collider2D { .. } => info.has_collider2d = true,
                Component::Collider3D { .. } => info.has_collider3d = true,
                _ => {}
            }
        }
        info
    }

    fn scene_entity_sprite(&self, index: u32) -> ffi::SpriteInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::SpriteInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Sprite {
                asset,
                meta,
                animations,
            } = component
            {
                return ffi::SpriteInfoCpp {
                    valid: true,
                    asset: asset.clone(),
                    frame_width: meta.frame_width,
                    frame_height: meta.frame_height,
                    columns: meta.columns,
                    rows: meta.rows,
                    fps: meta.fps,
                    looping: meta.looping,
                    animation_count: animations.len() as u32,
                };
            }
        }
        ffi::SpriteInfoCpp::default()
    }

    fn scene_entity_sprite_clip(
        &self,
        entity_index: u32,
        clip_index: u32,
    ) -> ffi::AnimationClipInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(entity_index as usize))
        else {
            return ffi::AnimationClipInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Sprite { animations, .. } = component {
                let Some(clip) = animations.get(clip_index as usize) else {
                    return ffi::AnimationClipInfoCpp::default();
                };
                return ffi::AnimationClipInfoCpp {
                    valid: true,
                    name: clip.name.clone(),
                    fps: clip.fps,
                    looping: clip.looping,
                    frame_count: clip.frames.len() as u32,
                };
            }
        }
        ffi::AnimationClipInfoCpp::default()
    }

    fn scene_entity_audio(&self, index: u32) -> ffi::AudioInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::AudioInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Audio {
                asset,
                volume,
                autoplay,
            } = component
            {
                return ffi::AudioInfoCpp {
                    valid: true,
                    asset: asset.clone(),
                    volume: *volume,
                    autoplay: *autoplay,
                };
            }
        }
        ffi::AudioInfoCpp::default()
    }

    fn scene_entity_prefab_ref(&self, index: u32) -> String {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return String::new();
        };
        for component in &entity.components {
            if let Component::PrefabRef { name } = component {
                return name.clone();
            }
        }
        String::new()
    }

    /// `true` si el índice existe en la escena cargada (ADR-134).
    fn scene_entity_exists(&self, index: u32) -> bool {
        self.scene()
            .and_then(|scene| scene.entities.get(index as usize))
            .is_some()
    }

    /// Índice de la entidad por id, o `u32::MAX` si no existe (ADR-134).
    fn scene_entity_index_by_id(&self, id: u64) -> u32 {
        let Some(scene) = self.scene() else {
            return u32::MAX;
        };
        scene
            .entities
            .iter()
            .position(|entity| entity.id == id)
            .map(|index| index as u32)
            .unwrap_or(u32::MAX)
    }

    fn scene_entity_collider2d(&self, index: u32) -> ffi::Collider2DInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::Collider2DInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Collider2D { shape, body } = component {
                let body_kind = match body {
                    BodyType::Dynamic => 1,
                    BodyType::Fixed => 2,
                    BodyType::Sensor => 3,
                };
                let mut info = ffi::Collider2DInfoCpp {
                    valid: true,
                    body_kind,
                    ..Default::default()
                };
                match shape {
                    SceneShape2D::Ball { radius } => {
                        info.shape_kind = 1;
                        info.radius = *radius;
                    }
                    SceneShape2D::Cuboid { half_extents } => {
                        info.shape_kind = 2;
                        info.half_x = half_extents[0];
                        info.half_y = half_extents[1];
                    }
                }
                return info;
            }
        }
        ffi::Collider2DInfoCpp::default()
    }

    fn scene_entity_collider3d(&self, index: u32) -> ffi::Collider3DInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::Collider3DInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Collider3D { shape, body } = component {
                let body_kind = match body {
                    BodyType::Dynamic => 1,
                    BodyType::Fixed => 2,
                    BodyType::Sensor => 3,
                };
                let mut info = ffi::Collider3DInfoCpp {
                    valid: true,
                    body_kind,
                    ..Default::default()
                };
                match shape {
                    lunar_scenes::Shape3D::Ball { radius } => {
                        info.shape_kind = 1;
                        info.radius = *radius;
                    }
                    lunar_scenes::Shape3D::Cuboid { half_extents } => {
                        info.shape_kind = 2;
                        info.half_x = half_extents[0];
                        info.half_y = half_extents[1];
                        info.half_z = half_extents[2];
                    }
                    lunar_scenes::Shape3D::Capsule {
                        half_height,
                        radius,
                    } => {
                        info.shape_kind = 3;
                        info.half_height = *half_height;
                        info.radius = *radius;
                    }
                }
                return info;
            }
        }
        ffi::Collider3DInfoCpp::default()
    }

    fn scene_entity_mesh(&self, index: u32) -> ffi::MeshInfoCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::MeshInfoCpp::default();
        };
        for component in &entity.components {
            if let Component::Mesh { asset, primitive } = component {
                return ffi::MeshInfoCpp {
                    valid: true,
                    asset: asset.clone(),
                    has_primitive: primitive.is_some(),
                    primitive: primitive.unwrap_or(0),
                };
            }
        }
        ffi::MeshInfoCpp::default()
    }

    /// Transform mundial de la entidad por índice (ADR-135).
    fn scene_entity_world_transform(&self, index: u32) -> ffi::WorldTransformCpp {
        let Some(entity) = self
            .scene()
            .and_then(|scene| scene.entities.get(index as usize))
        else {
            return ffi::WorldTransformCpp::default();
        };
        let Some(transform) = self
            .scene()
            .and_then(|scene| scene.world_transform(entity.id))
        else {
            return ffi::WorldTransformCpp::default();
        };
        ffi::WorldTransformCpp {
            valid: true,
            tx: transform.translation[0],
            ty: transform.translation[1],
            tz: transform.translation[2],
            qx: transform.rotation[0],
            qy: transform.rotation[1],
            qz: transform.rotation[2],
            qw: transform.rotation[3],
            sx: transform.scale[0],
            sy: transform.scale[1],
            sz: transform.scale[2],
        }
    }

    fn load_sound(&mut self, asset: &str) -> u64 {
        let Some(path) = safe_asset_path(&self.assets_dir, asset) else {
            return 0;
        };
        let Ok(handle) = self.sounds.load_from_path(path) else {
            return 0;
        };
        let public_id = self.next_sound;
        self.next_sound += 1;
        self.sound_ids.insert(public_id, handle);
        public_id
    }

    /// Poda reproducciones terminadas también en el mapa de ids público (M-02).
    fn prune_finished_sounds(&mut self) {
        self.player.prune_finished();
        self.plays
            .retain(|_, handle| self.player.is_playing(*handle));
    }

    fn play_sound(&mut self, sound: u64) -> u64 {
        let Some(handle) = self.sound_ids.get(&sound).copied() else {
            return 0;
        };
        let Some(data) = self.sounds.get(handle).cloned() else {
            return 0;
        };
        self.prune_finished_sounds();
        let Ok(handle) = self.player.play(&data) else {
            return 0;
        };
        let public_id = self.next_play;
        self.next_play += 1;
        self.plays.insert(public_id, handle);
        public_id
    }

    fn stop_sound(&mut self, play: u64) -> bool {
        let Some(handle) = self.plays.get(&play).copied() else {
            return false;
        };
        let stopped = self.player.stop(handle);
        if stopped {
            self.plays.remove(&play);
        }
        stopped
    }

    fn stop_all_sounds(&mut self) {
        self.player.stop_all();
        self.plays.clear();
    }

    fn set_volume(&mut self, play: u64, volume: f32) -> bool {
        let Some(handle) = self.plays.get(&play).copied() else {
            return false;
        };
        self.player.set_volume(handle, volume).is_ok()
    }

    fn set_master_volume(&mut self, volume: f32) {
        self.player.set_master_volume(volume);
    }

    fn master_volume(&self) -> f32 {
        self.player.master_volume()
    }

    fn is_sound_playing(&self, play: u64) -> bool {
        self.plays
            .get(&play)
            .is_some_and(|handle| self.player.is_playing(*handle))
    }

    fn load_image(&mut self, asset: &str) -> u64 {
        let Some(path) = safe_asset_path(&self.assets_dir, asset) else {
            return 0;
        };
        let Ok(handle) = self.images.load_from_path(path) else {
            return 0;
        };
        let public_id = self.next_image;
        self.next_image += 1;
        self.image_ids.insert(public_id, handle);
        public_id
    }

    fn define_sprite(&mut self, image: u64, frame_width: u32, frame_height: u32) -> u64 {
        if !self.image_ids.contains_key(&image) || frame_width == 0 || frame_height == 0 {
            return 0;
        }
        let public_id = self.next_sprite;
        self.next_sprite += 1;
        let index = self.sprites.len();
        self.sprites.push(SpriteDef {
            image,
            frame_width,
            frame_height,
        });
        self.uploaded.push(None);
        self.retired.push(false);
        self.sprite_ids.insert(public_id, index);
        public_id
    }

    /// Libera un sprite y sus dibujos; símbolo aditivo de la ABI 0.2.0 (ADR-058).
    /// El índice interno no se reutiliza para no invalidar otros handles.
    fn release_sprite(&mut self, sprite: u64) -> bool {
        let Some(index) = self.sprite_ids.remove(&sprite) else {
            return false;
        };
        self.retired[index] = true;
        self.draws.retain(|draw| draw.index != index);
        if let Some(id) = self.uploaded[index].take() {
            self.pending_release.push(id);
        }
        true
    }

    fn viewport(&self) -> ffi::ViewportInfo {
        self.viewport
    }

    /// C++ emite órdenes; Rust las valida y las envía al renderer en `on_render`.
    /// La lista del frame se **sustituye** (no se acumula como en `submit_mesh_draws`);
    /// `begin_render` la reinicia (ADR-058).
    fn submit_sprites(&mut self, draws: &[ffi::SpriteDrawCpp]) -> bool {
        let mut pending = Vec::with_capacity(draws.len());
        for draw in draws {
            let Some(index) = self.sprite_ids.get(&draw.sprite).copied() else {
                self.invalid_draws += 1;
                return false;
            };
            pending.push(PendingDraw {
                index,
                frame: draw.frame,
                flip_x: draw.flip_x,
                center: [draw.center_x, draw.center_y],
                size: [draw.size_x, draw.size_y],
            });
        }
        self.draws = pending;
        true
    }

    fn begin_render(&mut self) {
        self.draws.clear();
        self.invalid_draws = 0;
        self.render3d.begin_frame();
    }

    /// Sube las texturas pendientes y presenta la lista vigente del frame:
    /// la última entregada por `submit_sprites` (3D acumula; 2D sustituye).
    fn flush_render(&mut self, renderer: &mut Renderer<'_>) -> bool {
        for id in self.pending_release.drain(..) {
            let _ = renderer.remove_sprite(id);
        }
        for index in 0..self.sprites.len() {
            if self.retired[index] || self.uploaded[index].is_some() {
                continue;
            }
            let (image_id, frame_width, frame_height) = {
                let def = &self.sprites[index];
                (def.image, def.frame_width, def.frame_height)
            };
            let Some(image) = self
                .image_ids
                .get(&image_id)
                .copied()
                .and_then(|handle| self.images.get(handle))
            else {
                self.invalid_draws += 1;
                continue;
            };
            let (width, height) = (image.width, image.height);
            match renderer.define_sprite(
                image.as_rgba(),
                width,
                height,
                [frame_width, frame_height],
            ) {
                Ok(id) => self.uploaded[index] = Some(id),
                Err(_) => {
                    self.invalid_draws += 1;
                    continue;
                }
            }
            // Varias hojas pueden compartir imagen: solo se suelta el RGBA en CPU
            // cuando ya no queda ninguna subida pendiente (ADR-058).
            let still_needed = self.sprites.iter().enumerate().any(|(other, def)| {
                other != index
                    && !self.retired[other]
                    && self.uploaded[other].is_none()
                    && def.image == image_id
            });
            if !still_needed && let Some(handle) = self.image_ids.get(&image_id).copied() {
                self.images.release_rgba(handle);
            }
        }
        let mut converted = Vec::with_capacity(self.draws.len());
        for draw in &self.draws {
            if self.retired[draw.index] {
                self.invalid_draws += 1;
                continue;
            }
            let Some(id) = self.uploaded[draw.index] else {
                self.invalid_draws += 1;
                continue;
            };
            let candidate = RenderSpriteDraw {
                sprite: id,
                frame: draw.frame,
                flip_x: draw.flip_x,
                center: draw.center,
                size: draw.size,
            };
            if renderer.validate_draw(&candidate).is_err() {
                self.invalid_draws += 1;
                continue;
            }
            converted.push(candidate);
        }
        let sprites_ok = if renderer.set_sprites(&converted).is_err() {
            renderer.clear_sprites();
            self.invalid_draws += 1;
            false
        } else {
            true
        };
        // ADR-096: las órdenes 3D ya validadas se presentan en el mismo frame.
        if !renderer.set_meshes(&self.render3d) {
            self.invalid_draws += 1;
        }
        sprites_ok && self.invalid_draws == 0
    }
}

/// Crea el motor opaco desde la configuración del smoke de reloj manual.
fn new_engine(config: ffi::EngineConfig) -> Box<Engine> {
    new_with_config(
        CoreEngineConfig::new(config.title, config.width, config.height),
        PathBuf::new(),
    )
}

/// Crea el motor opaco con la carpeta de assets del juego C++.
fn new_game_engine(config: ffi::GameConfig) -> Box<Engine> {
    new_with_config(
        CoreEngineConfig::new(config.title, config.width, config.height),
        PathBuf::from(config.assets_dir),
    )
}

fn new_with_config(config: CoreEngineConfig, assets_dir: PathBuf) -> Box<Engine> {
    let viewport = ffi::ViewportInfo {
        width: config.width,
        height: config.height,
    };
    Box::new(Engine {
        inner: CoreEngine::new(config),
        manual_clock: ManualClock::default(),
        system_clock: SystemClock::new(),
        input_snapshot: InputState::default(),
        input_epoch: 0,
        mouse: MouseState::default(),
        mouse_snapshot: MouseSnapshot::default(),
        last_tick: empty_tick(),
        cpu_ns: 0,
        render_ns: 0,
        last_elapsed_ns: 0,
        last_system_ns: 0,
        logs: std::collections::VecDeque::new(),
        next_log_seq: 1,
        replay_frames: Vec::new(),
        replay_recording: false,
        replay_playing: false,
        replay_index: 0,
        physics: PhysicsWorld2D::new(Vec2::new(0.0, -9.81)),
        physics3d: PhysicsWorld3D::new(Vec3::new(0.0, -9.81, 0.0)),
        bodies: HashMap::new(),
        colliders: HashMap::new(),
        collider_ids: HashMap::new(),
        next_body: 1,
        next_collider: 1,
        bodies3d: HashMap::new(),
        colliders3d: HashMap::new(),
        collider_ids3d: HashMap::new(),
        next_body3d: 1,
        next_collider3d: 1,
        collision_events_2d: Vec::new(),
        collision_events_3d: Vec::new(),
        assets_dir,
        images: ImageStore::new(),
        image_ids: HashMap::new(),
        next_image: 1,
        gltfs: GltfStore::new(),
        gltf_ids: HashMap::new(),
        next_gltf: 1,
        render3d: Renderer3D::new(),
        sounds: AudioStore::new(),
        sound_ids: HashMap::new(),
        next_sound: 1,
        player: AudioPlayer::new(),
        plays: HashMap::new(),
        next_play: 1,
        editor: None,
        scene_path: None,
        scene_relative: String::new(),
        scene_stamp: None,
        sprites: Vec::new(),
        sprite_ids: HashMap::new(),
        uploaded: Vec::new(),
        retired: Vec::new(),
        pending_release: Vec::new(),
        next_sprite: 1,
        draws: Vec::new(),
        invalid_draws: 0,
        viewport,
    })
}

struct Host<'a> {
    engine: &'a mut Engine,
    game: Pin<&'a mut ffi::Game>,
}

impl PlatformApp for Host<'_> {
    fn on_key(&mut self, key: Key, pressed: bool) {
        let code = key_code(key);
        if code == 0 {
            return;
        }
        self.engine.press_key(code, pressed);
        self.game.as_mut().on_key(code, pressed);
    }

    fn on_mouse_button(&mut self, button: u32, pressed: bool) {
        self.engine.press_mouse(button, pressed);
        self.game.as_mut().on_mouse(button, pressed);
    }

    fn on_cursor(&mut self, x: f64, y: f64) {
        self.engine.set_cursor(x, y);
        self.game.as_mut().on_cursor(x, y);
    }

    fn on_cursor_left(&mut self) {
        self.engine.clear_cursor();
    }

    fn on_focus_lost(&mut self) {
        self.engine.clear_transient_input();
        self.engine.clear_cursor();
    }

    fn on_scroll(&mut self, x: f32, y: f32, pixels: bool) {
        self.engine.add_scroll(x, y, pixels);
        self.game.as_mut().on_scroll(x, y, pixels);
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        self.engine.viewport = ffi::ViewportInfo { width, height };
        self.game.as_mut().on_resize(width, height);
    }

    fn on_frame(&mut self) -> bool {
        self.engine.tick_system();
        self.game.as_mut().on_frame()
    }

    fn on_render(&mut self, renderer: &mut Renderer<'_>) {
        let started = Instant::now();
        if let Some(viewport) = renderer.viewport() {
            self.engine.viewport = ffi::ViewportInfo {
                width: viewport.width,
                height: viewport.height,
            };
        }
        self.engine.begin_render();
        self.game.as_mut().on_render();
        if !self.engine.flush_render(renderer) {
            let _ =
                self.engine
                    .log_event(1, 1, self.engine.frame_metrics().invalid_draws.into(), 0);
            eprintln!("no se pudieron enviar las órdenes de dibujo de C++");
        }
        self.engine.render_ns = started.elapsed().as_nanos() as u64;
    }
}

/// Crea la ventana y conduce el bucle hasta que C++ pide salir.
fn run(config: ffi::GameConfig, engine: &mut Engine, game: Pin<&mut ffi::Game>) -> bool {
    let mut host = Host { engine, game };
    // La firma ABI sigue siendo `bool`; el error real se informa aquí (ADR-058).
    match lunar_platform::run(
        WindowConfig::new(config.title, config.width, config.height),
        &mut host,
    ) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("error en el bucle de la ventana: {error}");
            false
        }
    }
}

#[cxx::bridge]
mod ffi {
    /// Configuración compartida con C++.
    struct EngineConfig {
        title: String,
        width: u32,
        height: u32,
    }

    /// Configuración del juego, con la carpeta raíz de assets.
    struct GameConfig {
        title: String,
        width: u32,
        height: u32,
        assets_dir: String,
    }

    /// Resultado de un frame, sin `Duration` en la ABI.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct FrameStats {
        substeps: u32,
        alpha: f32,
        dropped_ns: u64,
        frame_count: u64,
        tick_count: u64,
    }

    /// Métricas aditivas de CPU y render (ADR-028), sin sustituir a `FrameStats`.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct FrameMetricsCpp {
        cpu_ns: u64,
        render_ns: u64,
        draws_2d: u32,
        draws_3d: u32,
        invalid_draws: u32,
        dropped_ns: u64,
        substeps: u32,
        frame_count: u64,
        tick_count: u64,
    }

    /// Entrada estructurada de un frame, con códigos estables por hito.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct LogEntryCpp {
        seq: u64,
        level: u8,
        code: u16,
        a: u64,
        b: u64,
    }

    /// Input de un frame grabado; bits de teclado `code - 1` y ratón `button - 1`.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct ReplayFrameCpp {
        elapsed_ns: u64,
        keys: u32,
        mouse: u32,
        cursor_x: f32,
        cursor_y: f32,
        scroll_x: f32,
        scroll_y: f32,
    }

    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct ViewportInfo {
        width: u32,
        height: u32,
    }

    /// Estado de un botón de ratón en el frame (ADR-023).
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct MouseButtonState {
        down: bool,
        pressed: bool,
        released: bool,
    }

    /// Punto en píxeles físicos o en NDC; `valid=false` si no se puede convertir.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct CursorPoint {
        x: f32,
        y: f32,
        valid: bool,
    }

    /// Scroll acumulado en el frame; `pixels` distingue la unidad del evento.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct ScrollDelta {
        x: f32,
        y: f32,
        pixels: bool,
        valid: bool,
    }

    /// Datos POD de una entidad de la escena v1.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct EntityInfo {
        id: u64,
        name: String,
        x: f32,
        y: f32,
        scale_x: f32,
        scale_y: f32,
        image_asset: String,
        body_kind: u8,
        shape_kind: u8,
        half_x: f32,
        half_y: f32,
    }

    /// POD original de física 2D; se conserva sin cambios por ABI (ADR-057).
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct BodyState {
        valid: bool,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
    }

    /// Estado 2D ampliado con rotación en radianes; nuevo símbolo, sin tocar `BodyState`.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct BodyState2DCpp {
        valid: bool,
        x: f32,
        y: f32,
        rotation: f32,
        vx: f32,
        vy: f32,
    }

    /// Evento de colisión con colisionadores públicos de esta bridge (ADR-057).
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct CollisionEventCpp {
        first: u64,
        second: u64,
        started: bool,
        sensor: bool,
    }

    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct RayHit {
        hit: bool,
        collider: u64,
        toi: f32,
    }

    /// Estado de un cuerpo 3D: posición, rotación `(x, y, z, w)` y velocidad.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct BodyState3DCpp {
        valid: bool,
        x: f32,
        y: f32,
        z: f32,
        qx: f32,
        qy: f32,
        qz: f32,
        qw: f32,
        vx: f32,
        vy: f32,
        vz: f32,
    }

    /// Resultado de un raycast 3D; `collider` es el id público de la bridge.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct RayHit3DCpp {
        hit: bool,
        collider: u64,
        toi: f32,
    }

    /// Matriz 4×4 en columna mayor, como array plano de 16 escalares.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct Mat4Cpp {
        values: [f32; 16],
    }

    /// Orden de dibujo 3D; `mesh` es un handle de esta bridge.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct MeshDrawCpp {
        mesh: u64,
        model: [f32; 16],
        color: [f32; 4],
    }

    /// Orden de dibujo en NDC; `sprite` es un handle de esta bridge.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct SpriteDrawCpp {
        sprite: u64,
        frame: u32,
        flip_x: bool,
        center_x: f32,
        center_y: f32,
        size_x: f32,
        size_y: f32,
    }

    /// Resultado de evaluar una animación de sprite en CPU (ADR-128).
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct AnimationSampleCpp {
        frame: u32,
        finished: bool,
        valid: bool,
    }

    /// Read-model v2 de una entidad de escena (ADR-130). Aditivo: no reemplaza EntityInfo.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct EntityInfoV2 {
        id: u64,
        name: String,
        tx: f32,
        ty: f32,
        tz: f32,
        qx: f32,
        qy: f32,
        qz: f32,
        qw: f32,
        sx: f32,
        sy: f32,
        sz: f32,
        component_count: u32,
        has_sprite: bool,
        has_audio: bool,
        has_prefab_ref: bool,
        has_collider2d: bool,
        has_collider3d: bool,
    }

    /// Info de sprite v2 (primer componente sprite de la entidad).
    #[derive(Debug, Default, Clone, PartialEq)]
    struct SpriteInfoCpp {
        valid: bool,
        asset: String,
        frame_width: u32,
        frame_height: u32,
        columns: u32,
        rows: u32,
        fps: f32,
        looping: bool,
        animation_count: u32,
    }

    /// Info de clip de animación.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct AnimationClipInfoCpp {
        valid: bool,
        name: String,
        fps: f32,
        looping: bool,
        frame_count: u32,
    }

    /// Info de audio.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct AudioInfoCpp {
        valid: bool,
        asset: String,
        volume: f32,
        autoplay: bool,
    }

    /// Info de colisionador 2D (ADR-134). shape_kind: 0=none,1=ball,2=cuboid.
    /// body_kind: 0=none,1=dynamic,2=fixed,3=sensor.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct Collider2DInfoCpp {
        valid: bool,
        body_kind: u8,
        shape_kind: u8,
        radius: f32,
        half_x: f32,
        half_y: f32,
    }

    /// Info de colisionador 3D (ADR-134). shape_kind: 0=none,1=ball,2=cuboid,3=capsule.
    /// body_kind: 0=none,1=dynamic,2=fixed,3=sensor.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct Collider3DInfoCpp {
        valid: bool,
        body_kind: u8,
        shape_kind: u8,
        radius: f32,
        half_height: f32,
        half_x: f32,
        half_y: f32,
        half_z: f32,
    }

    /// Info de malla (ADR-134).
    #[derive(Debug, Default, Clone, PartialEq)]
    struct MeshInfoCpp {
        valid: bool,
        asset: String,
        has_primitive: bool,
        primitive: u32,
    }

    /// Transform mundial de una entidad (ADR-135).
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct WorldTransformCpp {
        valid: bool,
        tx: f32,
        ty: f32,
        tz: f32,
        qx: f32,
        qy: f32,
        qz: f32,
        qw: f32,
        sx: f32,
        sy: f32,
        sz: f32,
    }

    unsafe extern "C++" {
        include!("lunar_bridge/game.h");

        /// Lógica de juego implementada en C++; el bucle la llama desde Rust.
        /// Los callbacks son `noexcept`: una excepción C++ que los cruce
        /// termina el proceso. Cada juego debe capturar y devolver `false`
        /// en `on_frame` en lugar de lanzar (ADR-058).
        type Game;

        fn on_key(self: Pin<&mut Game>, code: u32, pressed: bool);
        fn on_mouse(self: Pin<&mut Game>, button: u32, pressed: bool);
        fn on_cursor(self: Pin<&mut Game>, x: f64, y: f64);
        fn on_scroll(self: Pin<&mut Game>, x: f32, y: f32, pixels: bool);
        fn on_resize(self: Pin<&mut Game>, width: u32, height: u32);
        fn on_frame(self: Pin<&mut Game>) -> bool;
        fn on_render(self: Pin<&mut Game>);
    }

    extern "Rust" {
        type Engine;

        fn new_engine(config: EngineConfig) -> Box<Engine>;
        fn new_game_engine(config: GameConfig) -> Box<Engine>;
        fn run(config: GameConfig, engine: &mut Engine, game: Pin<&mut Game>) -> bool;

        fn title(self: &Engine) -> String;
        fn width(self: &Engine) -> u32;
        fn height(self: &Engine) -> u32;
        fn tick_count(self: &Engine) -> u64;
        fn frame_count(self: &Engine) -> u64;
        fn substeps(self: &Engine) -> u32;
        fn alpha(self: &Engine) -> f32;
        fn tick(self: &mut Engine, elapsed_ns: u64) -> FrameStats;
        fn tick_system(self: &mut Engine) -> FrameStats;
        fn frame_metrics(self: &Engine) -> FrameMetricsCpp;
        fn state_hash(self: &Engine) -> u64;

        fn log_event(self: &mut Engine, level: u8, code: u16, a: u64, b: u64) -> bool;
        fn log_count(self: &Engine) -> u32;
        fn log_entry(self: &Engine, index: u32) -> LogEntryCpp;

        fn begin_replay_recording(self: &mut Engine) -> bool;
        fn end_replay_recording(self: &mut Engine) -> u32;
        fn recorded_frame_count(self: &Engine) -> u32;
        fn recorded_frame(self: &Engine, index: u32) -> ReplayFrameCpp;
        fn load_replay_frames(self: &mut Engine, frames: &[ReplayFrameCpp]) -> bool;
        fn start_replay_playback(self: &mut Engine) -> bool;
        fn stop_replay_playback(self: &mut Engine) -> bool;
        fn is_replay_playing(self: &Engine) -> bool;

        fn press_key(self: &mut Engine, code: u32, pressed: bool);
        fn is_key_down(self: &Engine, code: u32) -> bool;
        fn was_key_pressed(self: &Engine, code: u32) -> bool;

        fn mouse_state(self: &Engine, button: u32) -> MouseButtonState;
        fn press_mouse(self: &mut Engine, button: u32, pressed: bool);
        fn set_cursor(self: &mut Engine, x: f64, y: f64);
        fn cursor_position(self: &Engine) -> CursorPoint;
        fn cursor_ndc(self: &Engine) -> CursorPoint;
        fn screen_to_ndc(self: &Engine, x: f32, y: f32) -> CursorPoint;
        fn add_scroll(self: &mut Engine, x: f32, y: f32, pixels: bool);
        fn scroll_delta(self: &Engine) -> ScrollDelta;

        fn set_gravity(self: &mut Engine, x: f32, y: f32);
        fn add_body(self: &mut Engine, kind: u8, x: f32, y: f32) -> u64;
        fn add_collider(self: &mut Engine, body: u64, shape: u8, half_x: f32, half_y: f32) -> u64;
        fn remove_body(self: &mut Engine, body: u64) -> bool;
        fn remove_collider(self: &mut Engine, collider: u64) -> bool;
        fn set_linear_velocity(self: &mut Engine, body: u64, vx: f32, vy: f32) -> bool;
        fn set_position(self: &mut Engine, body: u64, x: f32, y: f32) -> bool;
        fn set_next_kinematic_position(self: &mut Engine, body: u64, x: f32, y: f32) -> bool;
        fn lock_rotation(self: &mut Engine, body: u64, locked: bool) -> bool;
        fn set_collider_sensor(self: &mut Engine, collider: u64, sensor: bool) -> bool;
        fn set_collider_events(self: &mut Engine, collider: u64, enabled: bool) -> bool;
        fn body_state(self: &Engine, body: u64) -> BodyState;
        fn body_state2d(self: &Engine, body: u64) -> BodyState2DCpp;
        fn collision_event_count2d(self: &Engine) -> u32;
        fn collision_event2d(self: &Engine, index: u32) -> CollisionEventCpp;
        fn apply_impulse(self: &mut Engine, body: u64, x: f32, y: f32) -> bool;
        fn cast_ray(
            self: &Engine,
            origin_x: f32,
            origin_y: f32,
            direction_x: f32,
            direction_y: f32,
            max_toi: f32,
        ) -> RayHit;
        fn step_physics(self: &mut Engine, dt: f32) -> bool;

        fn set_gravity3d(self: &mut Engine, x: f32, y: f32, z: f32);
        fn add_body3d(self: &mut Engine, kind: u8, x: f32, y: f32, z: f32) -> u64;
        fn add_collider3d(
            self: &mut Engine,
            body: u64,
            shape: u8,
            half_x: f32,
            half_y: f32,
            half_z: f32,
        ) -> u64;
        fn remove_body3d(self: &mut Engine, body: u64) -> bool;
        fn remove_collider3d(self: &mut Engine, collider: u64) -> bool;
        fn set_linear_velocity3d(self: &mut Engine, body: u64, vx: f32, vy: f32, vz: f32) -> bool;
        fn set_position3d(self: &mut Engine, body: u64, x: f32, y: f32, z: f32) -> bool;
        fn set_next_kinematic_position3d(
            self: &mut Engine,
            body: u64,
            x: f32,
            y: f32,
            z: f32,
        ) -> bool;
        fn lock_rotation3d(self: &mut Engine, body: u64, locked: bool) -> bool;
        fn set_collider_sensor3d(self: &mut Engine, collider: u64, sensor: bool) -> bool;
        fn set_collider_events3d(self: &mut Engine, collider: u64, enabled: bool) -> bool;
        fn body_state3d(self: &Engine, body: u64) -> BodyState3DCpp;
        fn collision_event_count3d(self: &Engine) -> u32;
        fn collision_event3d(self: &Engine, index: u32) -> CollisionEventCpp;
        fn apply_impulse3d(self: &mut Engine, body: u64, x: f32, y: f32, z: f32) -> bool;
        #[allow(clippy::too_many_arguments)]
        fn cast_ray3d(
            self: &Engine,
            origin_x: f32,
            origin_y: f32,
            origin_z: f32,
            direction_x: f32,
            direction_y: f32,
            direction_z: f32,
            max_toi: f32,
        ) -> RayHit3DCpp;
        fn step_physics3d(self: &mut Engine, dt: f32) -> bool;

        fn load_gltf(self: &mut Engine, asset: &str) -> u64;
        fn define_mesh(self: &mut Engine, gltf: u64, mesh: u32, primitive: u32) -> u64;
        fn mesh_vertex_count(self: &Engine, mesh: u64) -> u32;
        fn mesh_index_count(self: &Engine, mesh: u64) -> u32;
        #[allow(clippy::too_many_arguments)]
        fn set_camera3d(
            self: &mut Engine,
            eye_x: f32,
            eye_y: f32,
            eye_z: f32,
            target_x: f32,
            target_y: f32,
            target_z: f32,
            up_x: f32,
            up_y: f32,
            up_z: f32,
            fov: f32,
            aspect: f32,
            near: f32,
            far: f32,
        ) -> bool;
        fn view_projection3d(self: &Engine) -> Mat4Cpp;
        fn submit_mesh_draws(self: &mut Engine, draws: &[MeshDrawCpp]) -> bool;
        fn mesh_draw_count(self: &Engine) -> u32;
        fn mesh_draw(self: &Engine, index: u32) -> MeshDrawCpp;

        fn load_scene(self: &mut Engine, path: &str) -> bool;
        fn save_scene(self: &mut Engine, path: &str) -> bool;
        fn save_scene_as(self: &mut Engine, path: &str) -> bool;
        fn save_scene_current(self: &mut Engine) -> bool;
        fn scene_path(self: &Engine) -> String;
        fn scene_sprite_animation_sample(
            self: &Engine,
            entity_id: u64,
            clip_name: &str,
            elapsed_ns: u64,
        ) -> AnimationSampleCpp;
        fn scene_instantiate_prefab(self: &mut Engine, name: &str, next_id: u64) -> u32;
        fn scene_name(self: &Engine) -> String;
        fn scene_prefab_count(self: &Engine) -> u32;
        fn scene_prefab_name(self: &Engine, index: u32) -> String;
        fn scene_entity_info(self: &Engine, index: u32) -> EntityInfoV2;
        fn scene_entity_sprite(self: &Engine, index: u32) -> SpriteInfoCpp;
        fn scene_entity_sprite_clip(
            self: &Engine,
            entity_index: u32,
            clip_index: u32,
        ) -> AnimationClipInfoCpp;
        fn scene_entity_audio(self: &Engine, index: u32) -> AudioInfoCpp;
        fn scene_entity_prefab_ref(self: &Engine, index: u32) -> String;
        fn scene_entity_exists(self: &Engine, index: u32) -> bool;
        fn scene_entity_index_by_id(self: &Engine, id: u64) -> u32;
        fn scene_entity_collider2d(self: &Engine, index: u32) -> Collider2DInfoCpp;
        fn scene_entity_collider3d(self: &Engine, index: u32) -> Collider3DInfoCpp;
        fn scene_entity_mesh(self: &Engine, index: u32) -> MeshInfoCpp;
        fn scene_entity_world_transform(self: &Engine, index: u32) -> WorldTransformCpp;
        fn scene_is_dirty(self: &Engine) -> bool;
        fn scene_can_undo(self: &Engine) -> bool;
        fn scene_can_redo(self: &Engine) -> bool;
        fn scene_undo(self: &mut Engine) -> bool;
        fn scene_redo(self: &mut Engine) -> bool;
        fn editor_create_entity(self: &mut Engine, id: u64, name: &str) -> bool;
        fn editor_delete_entity(self: &mut Engine, id: u64) -> bool;
        fn editor_rename_entity(self: &mut Engine, id: u64, name: &str) -> bool;
        #[allow(clippy::too_many_arguments)]
        fn editor_set_transform(
            self: &mut Engine,
            id: u64,
            tx: f32,
            ty: f32,
            tz: f32,
            qx: f32,
            qy: f32,
            qz: f32,
            qw: f32,
            sx: f32,
            sy: f32,
            sz: f32,
        ) -> bool;
        fn reload_scene(self: &mut Engine) -> bool;
        fn poll_scene_reload(self: &mut Engine) -> bool;
        fn entity_count(self: &Engine) -> u32;
        fn entity(self: &Engine, index: u32) -> EntityInfo;
        fn load_sound(self: &mut Engine, asset: &str) -> u64;
        fn play_sound(self: &mut Engine, sound: u64) -> u64;
        fn stop_sound(self: &mut Engine, play: u64) -> bool;
        fn stop_all_sounds(self: &mut Engine);
        fn set_volume(self: &mut Engine, play: u64, volume: f32) -> bool;
        fn set_master_volume(self: &mut Engine, volume: f32);
        fn master_volume(self: &Engine) -> f32;
        fn is_sound_playing(self: &Engine, play: u64) -> bool;
        fn load_image(self: &mut Engine, asset: &str) -> u64;
        fn define_sprite(self: &mut Engine, image: u64, frame_width: u32, frame_height: u32)
        -> u64;
        fn viewport(self: &Engine) -> ViewportInfo;
        fn submit_sprites(self: &mut Engine, draws: &[SpriteDrawCpp]) -> bool;
        /// Símbolo aditivo: libera textura y dibujos sin cambiar PODs ni firmas (ADR-058).
        fn release_sprite(self: &mut Engine, sprite: u64) -> bool;
    }
}

/// POD del frame de replay, reexportado para helpers Rust sin tocar la ABI.
pub use ffi::ReplayFrameCpp;

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_core::FIXED_DT;

    fn config() -> ffi::EngineConfig {
        ffi::EngineConfig {
            title: "smoke".to_owned(),
            width: 800,
            height: 600,
        }
    }

    fn game_config() -> ffi::GameConfig {
        ffi::GameConfig {
            title: "game".to_owned(),
            width: 960,
            height: 540,
            assets_dir: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/sprite_platformer/assets")
                .to_string_lossy()
                .into_owned(),
        }
    }

    fn scene_demo_config() -> ffi::GameConfig {
        ffi::GameConfig {
            title: "scene demo".to_owned(),
            width: 960,
            height: 540,
            assets_dir: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/scene_demo/assets")
                .to_string_lossy()
                .into_owned(),
        }
    }

    fn config_for_dir(dir: &Path) -> ffi::GameConfig {
        ffi::GameConfig {
            title: "scene doc".to_owned(),
            width: 320,
            height: 240,
            assets_dir: dir.to_string_lossy().into_owned(),
        }
    }

    /// Escena mínima en un directorio temporal, sin tocar los assets del repo.
    fn temp_scene_config() -> (ffi::GameConfig, PathBuf) {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("lunar_h17_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).expect("directorio temporal");
        let scene = r#"{"version":1,"name":"temp","entities":[]}"#;
        std::fs::write(dir.join("scene.json"), scene).expect("escena inicial");
        (config_for_dir(&dir), dir)
    }

    #[test]
    fn scene_documents_save_undo_redo_and_reload() {
        let (config, dir) = temp_scene_config();
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));
        assert_eq!(engine.scene_path(), "scene.json");
        assert_eq!(engine.entity_count(), 0);
        assert!(!engine.scene_is_dirty());

        assert!(engine.editor_create_entity(7, "Nave"));
        assert_eq!(engine.entity_count(), 1);
        assert_eq!(engine.entity(0).name, "Nave");
        assert!(engine.scene_is_dirty());
        assert!(engine.scene_can_undo());
        assert!(engine.editor_rename_entity(7, "Nave 2"));
        assert_eq!(engine.entity(0).name, "Nave 2");
        assert!(engine.editor_set_transform(7, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0));
        assert_eq!(engine.entity(0).x, 1.0);
        assert_eq!(engine.entity(0).scale_x, 2.0);

        assert!(engine.scene_undo());
        assert!(engine.scene_undo());
        assert!(engine.scene_undo());
        assert_eq!(engine.entity_count(), 0);
        assert!(!engine.scene_can_undo());
        assert!(engine.scene_redo());
        assert!(engine.scene_redo());
        assert!(engine.scene_redo());
        assert_eq!(engine.entity(0).name, "Nave 2");

        assert!(engine.save_scene("saved.json"));
        assert!(!engine.scene_is_dirty());
        assert!(dir.join("saved.json").exists());
        assert!(engine.save_scene_as("saved.json"));
        assert!(engine.save_scene_current());
        assert!(engine.reload_scene());
        assert_eq!(engine.scene_path(), "saved.json");
        assert_eq!(engine.entity_count(), 1);

        // Sin cambios en disco no hay recarga; con cambios y documento limpio, sí.
        assert!(!engine.poll_scene_reload());
        // Un cambio solo de fecha no recarga ni vuelve a hashear (ADR-058).
        let saved = dir.join("saved.json");
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&saved)
            .expect("abrir escena guardada");
        file.set_modified(SystemTime::now() + Duration::from_secs(2))
            .expect("touch");
        assert!(!engine.poll_scene_reload());
        assert!(!engine.poll_scene_reload());
        std::fs::write(
            dir.join("saved.json"),
            r#"{"version":1,"name":"externo","entities":[]}"#,
        )
        .expect("escena externa");
        assert!(engine.poll_scene_reload());
        assert_eq!(engine.entity_count(), 0);

        assert!(engine.editor_create_entity(9, "Local"));
        assert!(
            std::fs::write(
                dir.join("saved.json"),
                r#"{"version":1,"name":"otro","entities":[]}"#
            )
            .is_ok()
        );
        assert!(!engine.poll_scene_reload());
        assert!(engine.scene_is_dirty());
        assert!(engine.reload_scene());
        assert_eq!(engine.entity_count(), 0);

        assert!(!engine.load_scene("../escape.json"));
        assert!(!engine.save_scene("../escape.json"));

        let mut empty = new_game_engine(config_for_dir(&dir));
        assert!(!empty.editor_create_entity(9, "sin documento"));
        assert!(!empty.save_scene_current());
        assert!(!empty.reload_scene());
        assert!(!empty.poll_scene_reload());
        assert_eq!(empty.scene_path(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shared_config_reaches_opaque_engine() {
        let engine = new_engine(config());
        assert_eq!(engine.title(), "smoke");
        assert_eq!((engine.width(), engine.height()), (800, 600));
        assert_eq!(engine.viewport().width, 800);
        assert_eq!(engine.viewport().height, 600);
    }

    #[test]
    fn tick_uses_injected_time_instead_of_system_clock() {
        let mut engine = new_engine(config());
        let mut final_stats = ffi::FrameStats::default();

        // El primer frame solo ancla el reloj, como en `lunar_core::Engine`.
        for _ in 0..61 {
            final_stats = engine.tick(FIXED_DT.as_nanos() as u64);
        }

        assert_eq!(final_stats.substeps, 1);
        assert_eq!(final_stats.tick_count, 60);
        assert_eq!(final_stats.frame_count, 61);
        assert_eq!(engine.tick_count(), 60);
    }

    #[test]
    fn key_codes_round_trip_through_the_bridge() {
        for key in [
            Key::Escape,
            Key::W,
            Key::A,
            Key::S,
            Key::D,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
        ] {
            assert_eq!(from_key_code(key_code(key)), Some(key));
        }
        assert_eq!(key_code(Key::Other), 0);
        assert_eq!(from_key_code(0), None);
    }

    #[test]
    fn input_state_survives_the_tick_for_cpp_logic() {
        let mut engine = new_game_engine(game_config());
        engine.tick(FIXED_DT.as_nanos() as u64);
        engine.press_key(2, true);

        assert!(engine.is_key_down(2));
        let _stats = engine.tick_system();
        assert!(engine.was_key_pressed(2));
        engine.tick_system();
        assert!(!engine.was_key_pressed(2));
    }

    #[test]
    fn a_key_press_is_delivered_once_across_frames_without_ticks() {
        let mut engine = new_game_engine(game_config());
        engine.tick(0);
        engine.press_key(2, true);

        engine.tick(7_000_000);
        assert_eq!(engine.last_tick.substeps, 0);
        assert!(engine.was_key_pressed(2));

        engine.tick(7_000_000);
        assert_eq!(engine.last_tick.substeps, 0);
        assert!(!engine.was_key_pressed(2));
        assert!(engine.is_key_down(2));

        engine.tick(4_000_000);
        assert_eq!(engine.last_tick.substeps, 1);
        assert!(!engine.was_key_pressed(2));
    }

    #[test]
    fn focus_loss_invalidates_cursor_and_pending_edges() {
        let mut engine = new_engine(config());
        engine.set_cursor(1.0, 2.0);
        engine.press_key(2, true);
        engine.capture_input_snapshot();
        assert!(engine.cursor_position().valid);
        assert!(engine.was_key_pressed(2));

        engine.clear_transient_input();
        engine.clear_cursor();

        assert!(!engine.cursor_position().valid);
        assert!(!engine.was_key_pressed(2));
    }

    #[test]
    fn mouse_state_and_scroll_survive_one_tick() {
        let mut engine = new_engine(config());
        engine.press_mouse(0, true);
        engine.press_mouse(1, true);
        engine.set_cursor(400.0, 300.0);
        engine.add_scroll(1.0, -2.0, false);

        assert!(!engine.mouse_state(0).down);
        let position = engine.cursor_position();
        assert!(position.valid);
        assert!((position.x - 400.0).abs() < f32::EPSILON);
        assert!((position.y - 300.0).abs() < f32::EPSILON);

        engine.tick(FIXED_DT.as_nanos() as u64);
        let state = engine.mouse_state(1);
        assert!(state.down && state.pressed && !state.released);
        let scroll = engine.scroll_delta();
        assert!(scroll.valid && !scroll.pixels);
        assert!((scroll.x - 1.0).abs() < f32::EPSILON);
        assert!((scroll.y + 2.0).abs() < f32::EPSILON);

        engine.tick(FIXED_DT.as_nanos() as u64);
        assert!(!engine.mouse_state(1).pressed);
        assert!(!engine.scroll_delta().valid);

        engine.press_mouse(1, false);
        engine.tick(FIXED_DT.as_nanos() as u64);
        assert!(engine.mouse_state(1).released);
        assert!(!engine.mouse_state(1).down);
    }

    #[test]
    fn screen_to_ndc_uses_the_current_viewport() {
        let mut engine = new_engine(config());
        let center = engine.screen_to_ndc(400.0, 300.0);
        assert!(center.valid);
        assert!((center.x).abs() < f32::EPSILON);
        assert!((center.y).abs() < f32::EPSILON);

        let corner = engine.screen_to_ndc(0.0, 0.0);
        assert!((corner.x + 1.0).abs() < f32::EPSILON);
        assert!((corner.y - 1.0).abs() < f32::EPSILON);

        engine.set_cursor(200.0, 150.0);
        let cursor = engine.cursor_ndc();
        assert!(cursor.valid);
        assert!((cursor.x + 0.5).abs() < f32::EPSILON);
        assert!((cursor.y - 0.5).abs() < f32::EPSILON);

        engine.viewport = ffi::ViewportInfo {
            width: 0,
            height: 0,
        };
        assert!(!engine.screen_to_ndc(1.0, 1.0).valid);
        assert!(!engine.cursor_ndc().valid);
        assert!(!engine.screen_to_ndc(f32::NAN, 1.0).valid);
    }

    #[test]
    fn scene_entities_are_exposed_as_pod() {
        let mut engine = new_game_engine(game_config());
        assert!(engine.load_scene("platformer.scene.json"));
        assert_eq!(engine.entity_count(), 9);

        let ground = (0..engine.entity_count())
            .map(|index| engine.entity(index))
            .find(|entity| entity.body_kind == 2)
            .expect("cuerpo fijo");
        assert_eq!(ground.shape_kind, 2);
        assert!(ground.half_x > 0.0 && ground.half_y > 0.0);
    }

    #[test]
    fn scene_sprite_animation_sample_is_deterministic() {
        let (config, dir) = temp_scene_config();
        let scene = lunar_scenes::Scene {
            version: lunar_scenes::SCENE_VERSION,
            name: Some("anim".to_owned()),
            prefabs: Vec::new(),
            entities: vec![lunar_scenes::SceneEntity {
                id: 7,
                name: Some("hero".to_owned()),
                parent: None,
                transform: lunar_scenes::Transform::default(),
                components: vec![lunar_scenes::Component::Sprite {
                    asset: "hero.png".to_owned(),
                    meta: lunar_scenes::SpriteMeta {
                        frame_width: 16,
                        frame_height: 16,
                        columns: 4,
                        rows: 1,
                        fps: 10.0,
                        looping: true,
                    },
                    animations: vec![
                        lunar_scenes::AnimationClip {
                            name: "run".to_owned(),
                            frames: vec![0, 1, 2, 3],
                            fps: 10.0,
                            looping: true,
                        },
                        lunar_scenes::AnimationClip {
                            name: "hit".to_owned(),
                            frames: vec![2, 1],
                            fps: 10.0,
                            looping: false,
                        },
                    ],
                }],
            }],
        };
        scene
            .save_to_path(dir.join("scene.json"))
            .expect("scene save");
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));

        let missing = engine.scene_sprite_animation_sample(999, "run", 0);
        assert!(!missing.valid);
        let bad_clip = engine.scene_sprite_animation_sample(7, "missing", 0);
        assert!(!bad_clip.valid);

        let a = engine.scene_sprite_animation_sample(7, "run", 0);
        assert!(a.valid && !a.finished);
        assert_eq!(a.frame, 0);
        let b = engine.scene_sprite_animation_sample(7, "run", 100_000_000);
        assert_eq!(b.frame, 1);
        let c = engine.scene_sprite_animation_sample(7, "run", 400_000_000);
        assert_eq!(c.frame, 0); // loop

        let hit_end = engine.scene_sprite_animation_sample(7, "hit", 100_000_000);
        assert!(hit_end.valid && hit_end.finished);
        assert_eq!(hit_end.frame, 1);
    }

    #[test]
    fn scene_instantiate_prefab_adds_entities_and_undoes() {
        let (config, dir) = temp_scene_config();
        let scene = lunar_scenes::Scene {
            version: lunar_scenes::SCENE_VERSION,
            name: Some("prefab".to_owned()),
            prefabs: vec![lunar_scenes::Prefab {
                name: "hero".to_owned(),
                entities: vec![
                    lunar_scenes::SceneEntity {
                        id: 1,
                        name: Some("root".to_owned()),
                        parent: None,
                        transform: lunar_scenes::Transform::default(),
                        components: Vec::new(),
                    },
                    lunar_scenes::SceneEntity {
                        id: 2,
                        name: Some("child".to_owned()),
                        parent: Some(1),
                        transform: lunar_scenes::Transform::default(),
                        components: Vec::new(),
                    },
                ],
            }],
            entities: Vec::new(),
        };
        scene
            .save_to_path(dir.join("scene.json"))
            .expect("scene save");
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));
        assert_eq!(engine.scene_instantiate_prefab("missing", 100), 0);
        assert_eq!(engine.entity_count(), 0);

        let count = engine.scene_instantiate_prefab("hero", 100);
        assert_eq!(count, 2);
        assert_eq!(engine.entity_count(), 2);
        assert!(engine.scene_is_dirty());
        let root = engine.entity(0);
        let child = engine.entity(1);
        assert_eq!(root.id, 100);
        assert_eq!(child.id, 101);
        assert_eq!(child.name, "child");
        // parent relation is preserved in scene internals; exposed entity POD does not carry parent,
        // but undo proves the command was atomic and applied.
        assert!(engine.scene_undo());
        assert_eq!(engine.entity_count(), 0);
        assert!(engine.scene_redo());
        assert_eq!(engine.entity_count(), 2);
    }

    #[test]
    fn scene_v2_read_model_exposes_entities_prefabs_and_components() {
        let (config, dir) = temp_scene_config();
        let scene = lunar_scenes::Scene {
            version: lunar_scenes::SCENE_VERSION,
            name: Some("demo".to_owned()),
            prefabs: vec![lunar_scenes::Prefab {
                name: "hero".to_owned(),
                entities: vec![lunar_scenes::SceneEntity::new(1)],
            }],
            entities: vec![lunar_scenes::SceneEntity {
                id: 7,
                name: Some("hero".to_owned()),
                parent: None,
                transform: lunar_scenes::Transform {
                    translation: [1.0, 2.0, 3.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [4.0, 5.0, 6.0],
                },
                components: vec![
                    lunar_scenes::Component::Sprite {
                        asset: "hero.png".to_owned(),
                        meta: lunar_scenes::SpriteMeta {
                            frame_width: 16,
                            frame_height: 16,
                            columns: 4,
                            rows: 1,
                            fps: 10.0,
                            looping: true,
                        },
                        animations: vec![lunar_scenes::AnimationClip {
                            name: "run".to_owned(),
                            frames: vec![0, 1, 2, 3],
                            fps: 10.0,
                            looping: true,
                        }],
                    },
                    lunar_scenes::Component::Audio {
                        asset: "sfx.wav".to_owned(),
                        volume: 0.5,
                        autoplay: true,
                    },
                    lunar_scenes::Component::PrefabRef {
                        name: "hero".to_owned(),
                    },
                ],
            }],
        };
        scene
            .save_to_path(dir.join("scene.json"))
            .expect("scene save");
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));

        assert_eq!(engine.scene_name(), "demo");
        assert_eq!(engine.scene_prefab_count(), 1);
        assert_eq!(engine.scene_prefab_name(0), "hero");
        assert_eq!(engine.scene_prefab_name(1), "");

        let info = engine.scene_entity_info(0);
        assert_eq!(info.id, 7);
        assert_eq!(info.name, "hero");
        assert_eq!(info.tx, 1.0);
        assert_eq!(info.ty, 2.0);
        assert_eq!(info.tz, 3.0);
        assert_eq!(info.sx, 4.0);
        assert_eq!(info.sy, 5.0);
        assert_eq!(info.sz, 6.0);
        assert_eq!(info.component_count, 3);
        assert!(info.has_sprite && info.has_audio && info.has_prefab_ref);
        assert!(!info.has_collider2d && !info.has_collider3d);

        let sprite = engine.scene_entity_sprite(0);
        assert!(sprite.valid);
        assert_eq!(sprite.asset, "hero.png");
        assert_eq!(sprite.columns, 4);
        assert_eq!(sprite.animation_count, 1);
        let clip = engine.scene_entity_sprite_clip(0, 0);
        assert!(clip.valid);
        assert_eq!(clip.name, "run");
        assert_eq!(clip.frame_count, 4);
        assert!(!engine.scene_entity_sprite_clip(0, 1).valid);

        let audio = engine.scene_entity_audio(0);
        assert!(audio.valid);
        assert_eq!(audio.asset, "sfx.wav");
        assert_eq!(audio.volume, 0.5);
        assert!(audio.autoplay);

        assert_eq!(engine.scene_entity_prefab_ref(0), "hero");
        assert_eq!(engine.scene_entity_info(1).id, 0); // default
    }

    #[test]
    fn scene_v2_read_model_exposes_colliders_mesh_and_lookup() {
        let (config, dir) = temp_scene_config();
        let scene = lunar_scenes::Scene {
            version: lunar_scenes::SCENE_VERSION,
            name: Some("shapes".to_owned()),
            prefabs: Vec::new(),
            entities: vec![
                lunar_scenes::SceneEntity {
                    id: 10,
                    name: Some("box".to_owned()),
                    parent: None,
                    transform: lunar_scenes::Transform::default(),
                    components: vec![
                        lunar_scenes::Component::Collider2D {
                            shape: lunar_scenes::Shape2D::Cuboid {
                                half_extents: [1.0, 2.0],
                            },
                            body: lunar_scenes::BodyType::Fixed,
                        },
                        lunar_scenes::Component::Mesh {
                            asset: "models/cube.glb".to_owned(),
                            primitive: Some(3),
                        },
                    ],
                },
                lunar_scenes::SceneEntity {
                    id: 20,
                    name: Some("ball3d".to_owned()),
                    parent: None,
                    transform: lunar_scenes::Transform::default(),
                    components: vec![lunar_scenes::Component::Collider3D {
                        shape: lunar_scenes::Shape3D::Capsule {
                            half_height: 0.5,
                            radius: 0.25,
                        },
                        body: lunar_scenes::BodyType::Dynamic,
                    }],
                },
            ],
        };
        scene.save_to_path(dir.join("scene.json")).expect("save");
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));

        assert!(engine.scene_entity_exists(0));
        assert!(engine.scene_entity_exists(1));
        assert!(!engine.scene_entity_exists(2));
        assert_eq!(engine.scene_entity_index_by_id(10), 0);
        assert_eq!(engine.scene_entity_index_by_id(20), 1);
        assert_eq!(engine.scene_entity_index_by_id(999), u32::MAX);

        let c2 = engine.scene_entity_collider2d(0);
        assert!(c2.valid);
        assert_eq!(c2.body_kind, 2); // fixed
        assert_eq!(c2.shape_kind, 2); // cuboid
        assert_eq!(c2.half_x, 1.0);
        assert_eq!(c2.half_y, 2.0);
        assert!(!engine.scene_entity_collider2d(1).valid);

        let m = engine.scene_entity_mesh(0);
        assert!(m.valid);
        assert_eq!(m.asset, "models/cube.glb");
        assert!(m.has_primitive);
        assert_eq!(m.primitive, 3);
        assert!(!engine.scene_entity_mesh(1).valid);

        let c3 = engine.scene_entity_collider3d(1);
        assert!(c3.valid);
        assert_eq!(c3.body_kind, 1); // dynamic
        assert_eq!(c3.shape_kind, 3); // capsule
        assert_eq!(c3.half_height, 0.5);
        assert_eq!(c3.radius, 0.25);
        assert!(!engine.scene_entity_collider3d(0).valid);

        let missing = engine.scene_entity_collider2d(99);
        assert!(!missing.valid);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scene_v2_world_transform_query_is_deterministic() {
        let (config, dir) = temp_scene_config();
        let scene = lunar_scenes::Scene {
            version: lunar_scenes::SCENE_VERSION,
            name: Some("wt".to_owned()),
            prefabs: Vec::new(),
            entities: vec![
                lunar_scenes::SceneEntity {
                    id: 10,
                    name: Some("root".to_owned()),
                    parent: None,
                    transform: lunar_scenes::Transform {
                        translation: [0.0, 0.0, 0.0],
                        rotation: [0.0, 0.0, 0.70710677, 0.70710677],
                        scale: [2.0, 1.0, 1.0],
                    },
                    components: vec![],
                },
                lunar_scenes::SceneEntity {
                    id: 11,
                    name: Some("child".to_owned()),
                    parent: Some(10),
                    transform: lunar_scenes::Transform {
                        translation: [1.0, 0.0, 0.0],
                        rotation: [0.0, 0.0, 0.0, 1.0],
                        scale: [1.0, 1.0, 1.0],
                    },
                    components: vec![],
                },
            ],
        };
        scene.save_to_path(dir.join("scene.json")).expect("save");
        let mut engine = new_game_engine(config);
        assert!(engine.load_scene("scene.json"));

        let root = engine.scene_entity_world_transform(0);
        assert!(root.valid);
        assert!((root.qz - 0.70710677).abs() < 1e-4);
        assert!((root.qw - 0.70710677).abs() < 1e-4);
        assert!((root.sx - 2.0).abs() < 1e-6);

        let child = engine.scene_entity_world_transform(1);
        assert!(child.valid);
        assert!((child.tx - 0.0).abs() < 1e-4);
        assert!((child.ty - 2.0).abs() < 1e-4);
        assert!((child.tz - 0.0).abs() < 1e-4);
        assert!((child.qz - 0.70710677).abs() < 1e-4);
        assert!((child.sx - 2.0).abs() < 1e-6);

        let missing = engine.scene_entity_world_transform(99);
        assert!(!missing.valid);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn physics_handles_and_ray_use_the_bridge_ids() {
        let mut engine = new_game_engine(game_config());
        engine.set_gravity(0.0, 0.0);
        let body = engine.add_body(2, 0.0, 0.0);
        let collider = engine.add_collider(body, 1, 1.0, 1.0);
        assert_ne!(body, 0);
        assert_ne!(collider, 0);
        assert!(engine.step_physics(1.0 / 60.0));

        let hit = engine.cast_ray(0.0, 5.0, 0.0, -1.0, 10.0);
        assert!(hit.hit);
        assert_eq!(hit.collider, collider);
        assert!((3.9..4.1).contains(&hit.toi));

        assert!(engine.body_state(body).valid);
        assert!(!engine.body_state(999).valid);
        assert!(engine.apply_impulse(body, 1.0, 0.0));
        assert!(!engine.apply_impulse(999, 1.0, 0.0));
    }

    #[test]
    fn physics_operations_are_exposed_without_changing_existing_pods() {
        let mut engine = new_engine(config());
        engine.set_gravity(0.0, 0.0);
        let body = engine.add_body(4, 0.0, 0.0);
        assert_ne!(body, 0);
        assert!(engine.set_next_kinematic_position(body, 5.0, 0.0));
        assert!(engine.step_physics(1.0 / 60.0));
        assert!((4.99..5.01).contains(&engine.body_state(body).x));
        assert!(engine.set_position(body, 7.0, 0.0));
        assert!(engine.lock_rotation(body, true));
        assert!(!engine.body_state2d(999).valid);
        assert!(!engine.set_linear_velocity(999, 0.0, 0.0));
        assert!(!engine.set_next_kinematic_position(999, 0.0, 0.0));

        // La velocidad se comprueba en un cuerpo dinámico: los cinématicos por
        // posición derivan su velocidad del desplazamiento, no de `set_linvel`.
        let dynamic = engine.add_body(1, 0.0, 0.0);
        assert!(engine.set_linear_velocity(dynamic, 2.0, 3.0));
        assert!((1.99..2.01).contains(&engine.body_state2d(dynamic).vx));
        assert!(engine.lock_rotation(dynamic, true));
        assert!(engine.remove_body(dynamic));

        let collider = engine.add_collider(body, 1, 1.0, 1.0);
        assert_ne!(collider, 0);
        assert!(engine.set_collider_sensor(collider, true));
        assert!(engine.set_collider_events(collider, true));
        assert!(!engine.set_collider_sensor(999, true));
        assert!(engine.remove_collider(collider));
        assert!(!engine.remove_collider(collider));
        assert!(engine.remove_body(body));
        assert!(!engine.remove_body(body));
        assert!(!engine.body_state(body).valid);
    }

    #[test]
    fn collision_events_use_bridge_collider_ids() {
        let mut engine = new_engine(config());
        engine.set_gravity(0.0, 0.0);
        let sensor_body = engine.add_body(3, 0.0, 0.0);
        let sensor = engine.add_collider(sensor_body, 1, 1.0, 1.0);
        assert!(engine.set_collider_sensor(sensor, true));
        // Rapier no forma pares entre dos cuerpos fijos: el segundo es dinámico.
        let other_body = engine.add_body(1, 1.0, 0.0);
        let other = engine.add_collider(other_body, 1, 1.0, 1.0);
        assert!(engine.set_collider_events(other, true));

        assert!(engine.step_physics(1.0 / 60.0));
        let count = engine.collision_event_count2d();
        assert!(count > 0);
        let event = (0..count)
            .map(|index| engine.collision_event2d(index))
            .find(|event| event.sensor && event.started)
            .expect("evento de sensor");
        assert!(
            (event.first == sensor && event.second == other)
                || (event.first == other && event.second == sensor)
        );
        assert!(
            !engine.collision_event2d(count).started && !engine.collision_event2d(count).sensor
        );
        // Los eventos pertenecen al último paso: sin un nuevo contacto no se repiten.
        engine.step_physics(1.0 / 60.0);
        assert_eq!(engine.collision_event_count2d(), 0);
    }

    #[test]
    fn physics3d_operations_are_exposed_without_changing_existing_pods() {
        let mut engine = new_engine(config());
        let body = engine.add_body3d(4, 0.0, 0.0, 0.0);
        assert_ne!(body, 0);
        assert!(engine.set_position3d(body, 1.0, 2.0, 3.0));
        assert!(engine.set_next_kinematic_position3d(body, 4.0, 5.0, 6.0));
        assert!(engine.step_physics3d(1.0 / 60.0));
        assert!((3.99..4.01).contains(&engine.body_state3d(body).x));
        assert!(engine.set_linear_velocity3d(body, 1.0, 2.0, 3.0));
        assert!(engine.lock_rotation3d(body, true));
        assert!(!engine.set_linear_velocity3d(999, 0.0, 0.0, 0.0));
        assert!(!engine.set_next_kinematic_position3d(999, 0.0, 0.0, 0.0));

        let collider = engine.add_collider3d(body, 1, 1.0, 1.0, 1.0);
        assert_ne!(collider, 0);
        assert!(engine.set_collider_sensor3d(collider, true));
        assert!(engine.set_collider_events3d(collider, true));
        assert!(!engine.set_collider_sensor3d(999, true));
        assert_eq!(engine.collision_event_count3d(), 0);
        assert!(!engine.collision_event3d(0).started);
        assert!(engine.remove_collider3d(collider));
        assert!(!engine.remove_collider3d(collider));
        assert!(engine.remove_body3d(body));
        assert!(!engine.remove_body3d(body));
        assert!(!engine.body_state3d(body).valid);
    }

    #[test]
    fn sprites_are_registered_without_a_gpu_and_validated_on_submit() {
        let mut engine = new_game_engine(game_config());
        let image = engine.load_image("sprites/goal_end.png");
        assert_ne!(image, 0);
        assert_eq!(engine.load_image("../../secret.png"), 0);

        let sprite = engine.define_sprite(image, 64, 64);
        assert_ne!(sprite, 0);
        assert_eq!(engine.define_sprite(999, 64, 64), 0);

        let draw = ffi::SpriteDrawCpp {
            sprite,
            center_x: 0.0,
            center_y: 0.0,
            size_x: 0.5,
            size_y: 0.5,
            ..Default::default()
        };
        assert!(engine.submit_sprites(&[draw]));
        assert!(!engine.submit_sprites(&[ffi::SpriteDrawCpp {
            sprite: 999,
            ..Default::default()
        }]));
    }

    #[test]
    fn releasing_a_sprite_discards_its_draws_without_reusing_ids() {
        let mut engine = new_game_engine(game_config());
        let image = engine.load_image("sprites/goal_end.png");
        let first = engine.define_sprite(image, 64, 64);
        let draw = ffi::SpriteDrawCpp {
            sprite: first,
            size_x: 0.5,
            size_y: 0.5,
            ..Default::default()
        };
        assert!(engine.submit_sprites(&[draw]));
        assert_eq!(engine.draws.len(), 1);

        assert!(engine.release_sprite(first));
        assert!(!engine.release_sprite(first));
        assert!(engine.draws.is_empty());
        assert!(engine.retired[0]);
        assert!(!engine.submit_sprites(&[draw]));
        assert_eq!(engine.frame_metrics().invalid_draws, 1);

        let second = engine.define_sprite(image, 64, 64);
        assert_ne!(second, first);
    }

    #[test]
    fn sounds_load_without_a_device_and_handles_are_validated() {
        let mut engine = new_game_engine(scene_demo_config());
        let sound = engine.load_sound("beep.wav");
        assert_ne!(sound, 0);
        assert_eq!(engine.load_sound("../../secret.wav"), 0);
        assert_eq!(engine.load_sound("/etc/passwd"), 0);

        // No abrimos dispositivo: los handles de reproducción inválidos se
        // rechazan antes de llamar a `rodio`.
        assert_eq!(engine.play_sound(999), 0);
        assert!(!engine.stop_sound(999));
        assert!(!engine.set_volume(999, 0.5));
        assert!(!engine.is_sound_playing(999));
        engine.stop_all_sounds();
    }

    #[test]
    fn master_volume_is_exposed_without_a_device() {
        let mut engine = new_engine(config());
        engine.set_master_volume(0.4);
        assert!((engine.master_volume() - 0.4).abs() < f32::EPSILON);
        engine.set_master_volume(2.0);
        assert!((engine.master_volume() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn physics3d_handles_and_ray_use_the_bridge_ids() {
        let mut engine = new_engine(config());
        engine.set_gravity3d(0.0, 0.0, 0.0);
        let body = engine.add_body3d(2, 0.0, 0.0, 0.0);
        let collider = engine.add_collider3d(body, 2, 1.0, 1.0, 1.0);
        assert_ne!(body, 0);
        assert_ne!(collider, 0);
        assert_eq!(engine.add_body3d(99, 0.0, 0.0, 0.0), 0);
        assert_eq!(engine.add_collider3d(999, 2, 1.0, 1.0, 1.0), 0);
        assert!(engine.step_physics3d(1.0 / 60.0));

        let hit = engine.cast_ray3d(0.0, 5.0, 0.0, 0.0, -1.0, 0.0, 10.0);
        assert!(hit.hit);
        assert_eq!(hit.collider, collider);
        assert!((3.9..4.1).contains(&hit.toi));
        assert!(!engine.cast_ray3d(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0).hit);

        let state = engine.body_state3d(body);
        assert!(state.valid);
        assert!(!engine.body_state3d(999).valid);
        assert!(engine.apply_impulse3d(body, 1.0, 0.0, 0.0));
        assert!(!engine.apply_impulse3d(999, 1.0, 0.0, 0.0));
    }

    #[test]
    fn gltf_meshes_and_draw_orders_are_validated() {
        let mut engine = new_game_engine(scene_demo_config());
        let gltf = engine.load_gltf("triangle.glb");
        assert_ne!(gltf, 0);
        assert_eq!(engine.load_gltf("../secret.glb"), 0);

        let mesh = engine.define_mesh(gltf, 0, 0);
        assert_ne!(mesh, 0);
        assert!(engine.mesh_vertex_count(mesh) >= 3);
        assert!(engine.mesh_index_count(mesh) >= 3);
        assert_eq!(engine.define_mesh(999, 0, 0), 0);

        assert!(engine.set_camera3d(
            0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.5, 0.1, 10.0
        ));
        assert!(
            engine
                .view_projection3d()
                .values
                .iter()
                .all(|value| value.is_finite())
        );
        assert!(!engine.set_camera3d(
            0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.1, 10.0
        ));

        let draw = ffi::MeshDrawCpp {
            mesh,
            model: engine.view_projection3d().values,
            color: [1.0, 1.0, 1.0, 1.0],
        };
        assert!(engine.submit_mesh_draws(&[draw]));
        assert_eq!(engine.mesh_draw_count(), 1);
        assert_eq!(engine.mesh_draw(0), draw);
        assert!(!engine.submit_mesh_draws(&[ffi::MeshDrawCpp { mesh: 999, ..draw }]));

        engine.begin_render();
        assert_eq!(engine.mesh_draw_count(), 0);
    }

    #[test]
    fn asset_paths_cannot_escape_the_configured_directory() {
        let engine = new_game_engine(game_config());
        assert!(safe_asset_path(&engine.assets_dir, "sprites/goal_end.png").is_some());
        assert!(safe_asset_path(&engine.assets_dir, "../secret.png").is_none());
        assert!(safe_asset_path(&engine.assets_dir, "/etc/passwd").is_none());
    }

    #[test]
    fn metrics_and_structured_logs_are_bounded() {
        let mut engine = new_engine(config());
        assert_eq!(engine.frame_metrics(), ffi::FrameMetricsCpp::default());
        let stats = engine.tick(FIXED_DT.as_nanos() as u64);
        let metrics = engine.frame_metrics();
        assert_eq!(metrics.frame_count, stats.frame_count);
        assert_eq!(metrics.tick_count, stats.tick_count);
        assert_eq!(metrics.dropped_ns, stats.dropped_ns);

        assert!(engine.log_event(2, 42, 7, 9));
        let entry = engine.log_entry(0);
        assert_eq!(
            (entry.seq, entry.level, entry.code, entry.a, entry.b),
            (1, 2, 42, 7, 9)
        );
        assert!(!engine.log_event(5, 1, 0, 0));
        for value in 0..300 {
            assert!(engine.log_event(3, 7, value, 0));
        }
        assert_eq!(engine.log_count(), 256);
        assert_eq!(engine.log_entry(0).seq, 46);
        assert_eq!(engine.log_entry(255).seq, 301);
        assert_eq!(engine.log_entry(999), ffi::LogEntryCpp::default());
    }

    #[test]
    fn replay_reproduces_the_same_state_hash() {
        let dt_ns = FIXED_DT.as_nanos() as u64;
        let dt_s = FIXED_DT.as_secs_f32();
        let mut recorded = new_game_engine(scene_demo_config());
        assert!(recorded.load_scene("demo.scene.json"));
        let body = recorded.add_body(1, 0.0, 2.0);
        assert_ne!(body, 0);
        assert_ne!(recorded.add_collider(body, 2, 0.5, 0.25), 0);

        assert!(recorded.begin_replay_recording());
        recorded.press_key(2, true);
        recorded.tick(dt_ns);
        recorded.step_physics(dt_s);
        recorded.press_mouse(3, true);
        recorded.tick(dt_ns);
        recorded.step_physics(dt_s);
        recorded.set_cursor(10.0, 20.0);
        recorded.add_scroll(0.0, 1.0, false);
        recorded.tick(dt_ns);
        recorded.step_physics(dt_s);
        recorded.press_key(2, false);
        recorded.press_mouse(3, false);
        recorded.tick(dt_ns);
        recorded.step_physics(dt_s);
        let count = recorded.end_replay_recording();
        assert_eq!(count, 4);
        assert_eq!(recorded.recorded_frame_count(), count);
        let frames: Vec<_> = (0..count)
            .map(|index| recorded.recorded_frame(index))
            .collect();
        assert_eq!(frames[0].keys, 1 << 1);
        assert_eq!(frames[1].mouse, 1 << 2);
        assert_eq!(frames[2].scroll_y, 1.0);
        assert_eq!(frames[3].elapsed_ns, dt_ns);
        let expected = recorded.state_hash();
        assert_ne!(expected, 0);

        let mut replayed = new_game_engine(scene_demo_config());
        assert!(replayed.load_scene("demo.scene.json"));
        let body = replayed.add_body(1, 0.0, 2.0);
        assert_ne!(replayed.add_collider(body, 2, 0.5, 0.25), 0);
        assert!(replayed.load_replay_frames(&frames));
        assert!(replayed.start_replay_playback());
        assert!(replayed.is_replay_playing());
        assert!(!replayed.load_replay_frames(&frames));
        for _ in 0..count {
            replayed.tick(0);
            replayed.step_physics(dt_s);
        }
        assert_eq!(replayed.state_hash(), expected);
        assert!(!replayed.is_replay_playing());
        assert!(!replayed.is_replay_playing());

        let invalid = ffi::ReplayFrameCpp {
            cursor_x: f32::NAN,
            ..ffi::ReplayFrameCpp::default()
        };
        assert!(!replayed.load_replay_frames(&[invalid]));
        assert!(!replayed.start_replay_playback());
    }
}
