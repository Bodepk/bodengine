//! Adaptador de `egui` al contrato de vista previa de `lunar_editor` (ADR-065).
//!
//! `PlayState` y sus etiquetas siguen viviendo aquí para la barra del viewport;
//! la simulación la hace `PreviewSession`, con frames del mismo esquema que la
//! bridge. No se abre ventana, dispositivo ni hilo, y la escena no se muta.

use std::path::PathBuf;

use egui::{Context, Key, PointerButton};
use lunar_editor::EditorDocument;
use lunar_editor::preview::{PREVIEW_MAX_STEP, PreviewInput, PreviewSession};

use crate::app::EditorApp;
use crate::canvas::CanvasDrag;
use crate::validation::{Issue, IssueCategory};
use crate::view3d::Drag3D;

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

/// Captura el input de `egui` para el siguiente frame del contrato (E83).
pub(crate) fn capture_input(app: &mut EditorApp, ctx: &Context) {
    app.preview_input = if app.play_state == PlayState::Playing {
        input_from_ctx(ctx)
    } else {
        PreviewInput::default()
    };
}

/// Exporta la grabación activa; sin ruta, junto a la escena (E63/E68).
pub(crate) fn export_replay(app: &mut EditorApp, path: Option<&str>) -> Result<String, String> {
    match crate::preview_io::export_replay_to(app, path) {
        Ok((path, count)) => {
            let message = format!("Replay exportado: {} ({count} frames)", path.display());
            app.remember_preview_path(path.to_string_lossy().into_owned());
            app.set_status(message.clone());
            Ok(message)
        }
        Err(error) => {
            app.set_status_level(crate::status::Level::Error, error.clone());
            Err(error)
        }
    }
}

/// Valida el replay configurado y publica sus incidencias (E65).
pub(crate) fn validate_replay(app: &mut EditorApp) -> Result<String, String> {
    let path = PathBuf::from(&app.preview_path_text);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("No se pudo leer {}: {error}", path.display()))?;
    let (frames, errors) = crate::preview_io::parse(&text);
    let issues = crate::preview_io::issues(&path, &errors, frames.is_empty());
    let count = issues.len();
    let detail = issues
        .iter()
        .take(3)
        .map(|issue| issue.message.clone())
        .collect::<Vec<_>>()
        .join(" · ");
    app.set_preview_issues(issues);
    if count == 0 {
        Ok(format!(
            "Replay válido: {} frame(s) en {}",
            frames.len(),
            path.display()
        ))
    } else {
        Err(format!("Replay inválido ({count}): {detail}"))
    }
}

/// Importa un replay escrito por E60 y lo reproduce desde la escena actual.
pub(crate) fn import_replay(app: &mut EditorApp) {
    match load_replay(app, None) {
        Ok(message) => app.set_status(message),
        Err(error) => app.set_status_level(crate::status::Level::Error, error),
    }
}

/// Carga un replay desde la ruta indicada y devuelve un resultado para la consola.
pub(crate) fn load_replay(app: &mut EditorApp, path: Option<&str>) -> Result<String, String> {
    if let Some(path) = path {
        app.remember_preview_path(path);
    }
    if app.play_state != PlayState::Stopped {
        return Err("Detén el Play antes de cargar un replay".to_owned());
    }
    let path = PathBuf::from(&app.preview_path_text);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            let message = format!("No se pudo leer {}: {error}", path.display());
            app.set_preview_issues(vec![Issue::error(
                IssueCategory::Preview,
                None,
                message.clone(),
            )]);
            return Err(message);
        }
    };
    let (frames, errors) = crate::preview_io::parse(&text);
    app.set_preview_issues(crate::preview_io::issues(&path, &errors, frames.is_empty()));
    if !errors.is_empty() {
        let detail = errors
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        return Err(format!("Replay inválido ({}): {detail}", errors.len()));
    }
    if frames.is_empty() {
        return Err("El fichero de replay no tiene frames".to_owned());
    }
    let mut session = PreviewSession::start(app.document.scene());
    if let Err(error) = session.load_frames(&frames) {
        let message = format!("No se pudo cargar el replay: {error}");
        app.set_preview_issues(vec![Issue::error(
            IssueCategory::Preview,
            None,
            message.clone(),
        )]);
        return Err(message);
    }
    if !session.start_replay() {
        let message = "No se pudo iniciar la reproducción del replay".to_owned();
        app.set_preview_issues(vec![Issue::error(
            IssueCategory::Preview,
            None,
            message.clone(),
        )]);
        return Err(message);
    }
    app.preview_session = Some(session);
    app.expected_preview_hash = crate::preview_io::parse_hash(&text);
    app.preview_verification = PreviewVerification::Pending;
    app.preview_input = PreviewInput::default();
    app.preview.clear();
    app.drag = CanvasDrag::None;
    app.play_time = 0.0;
    app.play_state = PlayState::Playing;
    Ok(format!(
        "Replay cargado: {} frame(s) desde {}",
        frames.len(),
        path.display()
    ))
}

/// Captura la escena y comienza la simulación determinista (E83).
pub(crate) fn start(app: &mut EditorApp) {
    if app.play_state != PlayState::Stopped {
        return;
    }
    app.clear_preview_issues();
    let mut session = PreviewSession::start(app.document.scene());
    session.begin_recording();
    let bodies = session.body_count();
    app.preview_session = Some(session);
    app.expected_preview_hash = None;
    app.preview_verification = PreviewVerification::Pending;
    app.preview_input = PreviewInput::default();
    app.preview.clear();
    app.drag = CanvasDrag::None;
    app.play_time = 0.0;
    app.play_state = PlayState::Playing;
    app.set_status(format!("Play: {bodies} cuerpo(s) dinámico(s)"));
}

/// Alterna entre juego y pausa. Sin efecto con la simulación detenida.
pub(crate) fn toggle_pause(app: &mut EditorApp) {
    match app.play_state {
        PlayState::Playing => {
            app.play_state = PlayState::Paused;
            app.preview_input = PreviewInput::default();
            app.set_status("Play en pausa");
        }
        PlayState::Paused => {
            app.play_state = PlayState::Playing;
            app.set_status("Play reanudado");
        }
        PlayState::Stopped => {}
    }
}

/// Descarta la sesión y vuelve al modo edición (E83).
pub(crate) fn stop(app: &mut EditorApp) {
    if app.play_state == PlayState::Stopped {
        return;
    }
    if let Some(session) = app.preview_session.take()
        && app.document.scene() != session.snapshot()
    {
        // La sesión solo escribe en `preview`, así que esto no debería
        // ocurrir. Se restaura solo en ese caso para no perder el historial
        // de undo/redo en el camino normal (E6).
        match EditorDocument::from_scene(session.snapshot().clone()) {
            Ok(document) => {
                app.document = document;
                app.selection_anchor = None;
            }
            Err(error) => app.set_status(format!("No se pudo restaurar: {error}")),
        }
    }
    app.play_state = PlayState::Stopped;
    app.play_time = 0.0;
    app.expected_preview_hash = None;
    app.preview_verification = PreviewVerification::Pending;
    app.clear_preview_issues();
    app.preview_input = PreviewInput::default();
    app.preview.clear();
    app.drag = CanvasDrag::None;
    app.view3d_drag = Drag3D::None;
    app.set_status("Play detenido; vista previa descartada");
}

/// Avanza la sesión del contrato. Los cambios viven en `preview`, nunca en la escena.
pub(crate) fn tick(app: &mut EditorApp, dt: f32) {
    if app.play_state != PlayState::Playing {
        return;
    }
    let replaying_before = app
        .preview_session
        .as_ref()
        .is_some_and(PreviewSession::is_replay_playing);
    let frame = {
        let Some(session) = app.preview_session.as_ref() else {
            return;
        };
        let step = dt.clamp(0.0, PREVIEW_MAX_STEP);
        let elapsed_ns = session
            .elapsed_ns()
            .saturating_add((step * 1_000_000_000.0) as u64);
        app.preview_input.frame(elapsed_ns)
    };
    let result = {
        let Some(session) = app.preview_session.as_mut() else {
            return;
        };
        session.step(frame)
    };
    match result {
        Ok(step) => {
            app.preview = step.transforms.into_iter().collect();
            if let Some(session) = app.preview_session.as_ref() {
                app.play_time = session.play_time();
            }
            let replay_finished = replaying_before
                && app
                    .preview_session
                    .as_ref()
                    .is_some_and(|session| !session.is_replay_playing());
            if replay_finished && let Some(expected) = app.expected_preview_hash.take() {
                let actual = app
                    .preview_session
                    .as_ref()
                    .map_or(0, PreviewSession::state_hash);
                if actual == expected {
                    app.preview_verification = PreviewVerification::Verified { expected, actual };
                    app.set_preview_issues(Vec::new());
                    app.set_status(format!("Replay verificado: hash {actual:016x}"));
                } else {
                    app.preview_verification = PreviewVerification::Divergent { expected, actual };
                    let message = format!(
                        "Replay divergente: esperado {expected:016x}, obtenido {actual:016x}"
                    );
                    app.set_preview_issues(vec![Issue::error(
                        IssueCategory::Preview,
                        None,
                        format!("{}: {message}", app.preview_path_text),
                    )]);
                    app.set_status_level(crate::status::Level::Error, message);
                }
            }
        }
        Err(error) => {
            app.set_status_level(crate::status::Level::Error, error.to_string());
        }
    }
}

/// Carga un replay soltado desde el sistema de archivos (E66).
pub(crate) fn handle_dropped_files(app: &mut EditorApp, ctx: &Context) {
    let dropped: Vec<PathBuf> = ctx.input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect()
    });
    let Some(path) = crate::preview_io::preview_path_from_dropped(&dropped) else {
        return;
    };
    if app.play_state != PlayState::Stopped {
        app.set_status_level(
            crate::status::Level::Error,
            "Detén el Play antes de cargar un replay soltado",
        );
        return;
    }
    app.remember_preview_path(path.to_string_lossy().into_owned());
    match load_replay(app, None) {
        Ok(message) => app.set_status(message),
        Err(error) => app.set_status_level(crate::status::Level::Error, error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_editor::EditorCommand;
    use lunar_editor::preview::{PREVIEW_MAX_STEP, PreviewFrame};

    #[test]
    fn start_and_stop_keep_the_scene_and_clear_the_session() {
        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.document = lunar_editor::EditorDocument::new();
        app.document
            .apply(EditorCommand::CreateEntity {
                id: 1,
                name: Some("E".to_owned()),
            })
            .expect("crear entidad");
        let before = app.document.scene().clone();

        start(&mut app);
        assert_eq!(app.play_state, PlayState::Playing);
        assert!(app.preview_session().is_some());
        tick(&mut app, 0.016);
        assert_eq!(app.document.scene(), &before);

        stop(&mut app);
        assert_eq!(app.play_state, PlayState::Stopped);
        assert!(app.preview_session().is_none());
        assert_eq!(app.document.scene(), &before);
    }

    #[test]
    fn load_replay_starts_playback_without_touching_the_scene() {
        let root = std::env::temp_dir().join(format!("lunar_e83_play_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("replay.preview.txt");
        let frame = PreviewFrame::from_parts(16_000_000, 0, 0, 0.0, 0.0, 0.0, 0.0);
        std::fs::write(&path, crate::preview_io::encode(&[frame], 0x1234)).expect("replay");

        let ctx = Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let before = app.document.scene().clone();
        let path_text = path.to_string_lossy().into_owned();

        let message = load_replay(&mut app, Some(&path_text)).expect("cargar replay");

        assert!(message.contains("Replay cargado"));
        assert_eq!(app.play_state, PlayState::Playing);
        assert!(app.preview_session().expect("sesión").is_replay_playing());
        assert_eq!(app.expected_preview_hash, Some(0x1234));
        assert_eq!(app.document.scene(), &before);
        let _ = std::fs::remove_dir_all(&root);
    }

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
