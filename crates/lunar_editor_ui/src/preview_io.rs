//! Codec de texto y exportación del replay del Play (ADR-069).
//!
//! Es un artefacto de diagnóstico junto a la escena: no entra en el documento,
//! no se carga automáticamente y nunca sobrescribe un fichero existente.

use std::path::{Path, PathBuf};

use lunar_editor::preview::PreviewFrame;

use crate::app::EditorApp;
use crate::scripts::atomic_write;

const HEADER: &str = "# lunar preview 1";

/// Máximo de frames aceptados al cargar un replay (E70).
pub(crate) const MAX_REPLAY_FRAMES: usize = 10_000;

/// Texto determinista de una grabación, con la huella de la sesión.
#[must_use]
pub(crate) fn encode(frames: &[PreviewFrame], hash: u64) -> String {
    let mut text = format!("{HEADER}\n# hash {hash:016x}\n");
    for frame in frames {
        text.push_str(&format!(
            "{} {} {} {} {} {} {}\n",
            frame.elapsed_ns(),
            frame.keys(),
            frame.mouse(),
            frame.cursor_x(),
            frame.cursor_y(),
            frame.scroll_x(),
            frame.scroll_y(),
        ));
    }
    text
}

/// Huella declarada en la cabecera, si es válida.
#[must_use]
pub(crate) fn parse_hash(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("# hash "))
        .and_then(|value| u64::from_str_radix(value.trim(), 16).ok())
}

/// Parsea un fichero de replay, devolviendo frames válidos y errores localizados.
#[must_use]
pub(crate) fn parse(text: &str) -> (Vec<PreviewFrame>, Vec<String>) {
    let mut frames = Vec::new();
    let mut errors = Vec::new();
    let mut header_seen = false;
    let mut hashes = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line == HEADER {
            header_seen = true;
        } else if let Some(value) = line.strip_prefix("# hash ") {
            let valid = value.len() == 16
                && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                && u64::from_str_radix(value, 16).is_ok();
            hashes.push((index + 1, valid));
        }
    }
    if !header_seen {
        errors.push(format!("línea 1: falta la cabecera {HEADER}"));
    }
    if hashes.is_empty() {
        errors.push("cabecera: falta el hash".to_owned());
    } else {
        for (line, valid) in &hashes {
            if !valid {
                errors.push(format!("línea {line}: hash inválido"));
            }
        }
        if hashes.len() > 1 {
            errors.push("cabecera: hash duplicado".to_owned());
        }
    }
    let mut previous_ns = 0_u64;
    let mut limit_reported = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        let error = if fields.len() != 7 {
            Some(format!("línea {}: se esperaban 7 campos", index + 1))
        } else {
            let parsed = (|| {
                let elapsed_ns = fields[0].parse::<u64>().ok()?;
                let keys = fields[1].parse::<u32>().ok()?;
                let mouse = fields[2].parse::<u32>().ok()?;
                let cursor_x = fields[3].parse::<f32>().ok()?;
                let cursor_y = fields[4].parse::<f32>().ok()?;
                let scroll_x = fields[5].parse::<f32>().ok()?;
                let scroll_y = fields[6].parse::<f32>().ok()?;
                Some((
                    elapsed_ns, keys, mouse, cursor_x, cursor_y, scroll_x, scroll_y,
                ))
            })();
            match parsed {
                Some((elapsed_ns, keys, mouse, cx, cy, sx, sy)) => {
                    let frame = PreviewFrame::from_parts(elapsed_ns, keys, mouse, cx, cy, sx, sy);
                    if !frame.is_finite() {
                        Some(format!("línea {}: valores no finitos", index + 1))
                    } else if keys > 0x1ff {
                        Some(format!("línea {}: máscara de teclado inválida", index + 1))
                    } else if mouse > 0x1f {
                        Some(format!("línea {}: máscara de ratón inválida", index + 1))
                    } else if index > 0 && elapsed_ns < previous_ns {
                        Some(format!("línea {}: tiempo no monótono", index + 1))
                    } else if frames.len() >= MAX_REPLAY_FRAMES {
                        if limit_reported {
                            None
                        } else {
                            limit_reported = true;
                            Some(format!(
                                "línea {}: demasiados frames (máximo {MAX_REPLAY_FRAMES})",
                                index + 1
                            ))
                        }
                    } else {
                        previous_ns = elapsed_ns;
                        frames.push(frame);
                        None
                    }
                }
                None => Some(format!("línea {}: campos no numéricos", index + 1)),
            }
        };
        if let Some(message) = error {
            errors.push(message);
        }
    }
    (frames, errors)
}

/// Convierte los errores del codec en incidencias de la categoría `Preview`.
#[must_use]
pub(crate) fn issues(
    path: &Path,
    errors: &[String],
    frames_empty: bool,
) -> Vec<crate::validation::Issue> {
    let mut issues = Vec::new();
    for error in errors {
        issues.push(crate::validation::Issue::error(
            crate::validation::IssueCategory::Preview,
            None,
            format!("{}: {error}", path.display()),
        ));
    }
    if frames_empty && errors.is_empty() {
        issues.push(crate::validation::Issue::error(
            crate::validation::IssueCategory::Preview,
            None,
            format!("{}: el replay no tiene frames", path.display()),
        ));
    }
    issues
}

/// Devuelve `base` si está libre o una variante con sufijo `-N` antes de `.txt`.
/// Nunca sobrescribe un fichero existente (E68).
#[must_use]
pub(crate) fn unique_path(base: PathBuf) -> PathBuf {
    if !base.exists() {
        return base;
    }
    let name = base
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("preview");
    let (stem, extension) = name
        .rsplit_once('.')
        .map_or((name, ""), |(stem, extension)| (stem, extension));
    for attempt in 1..u32::MAX {
        let candidate_name = if extension.is_empty() {
            format!("{stem}-{attempt}")
        } else {
            format!("{stem}-{attempt}.{extension}")
        };
        let candidate = base.with_file_name(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    base.with_file_name(format!("{stem}-{}.{extension}", std::process::id()))
}

/// Ruta nueva junto a la escena, con sufijo si el destino ya existe.
#[must_use]
pub(crate) fn export_path(scene: &Path) -> PathBuf {
    let stem = scene
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("preview");
    let parent = scene
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    unique_path(parent.join(format!("{stem}.preview.txt")))
}

/// Ruta existente más reciente junto a la escena, o la primera si no hay nada.
#[must_use]
pub(crate) fn import_path(scene: &Path) -> PathBuf {
    let stem = scene
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("preview");
    let parent = scene
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let first = parent.join(format!("{stem}.preview.txt"));
    if first.exists() {
        return first;
    }
    let prefix = format!("{stem}.preview-");
    let mut best: Option<(u64, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(parent) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(rest) = name.strip_prefix(&prefix) else {
                continue;
            };
            let Some(suffix) = rest.strip_suffix(".txt") else {
                continue;
            };
            let Ok(number) = suffix.parse::<u64>() else {
                continue;
            };
            if best.as_ref().is_none_or(|(current, _)| number > *current) {
                best = Some((number, entry.path()));
            }
        }
    }
    best.map_or(first, |(_, path)| path)
}

/// Selecciona el primer fichero soltado que sea un replay determinista (E66).
#[must_use]
pub(crate) fn preview_path_from_dropped(paths: &[PathBuf]) -> Option<PathBuf> {
    paths
        .iter()
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(crate::file_picker::is_preview_file)
        })
        .cloned()
}

/// Exporta la grabación activa y devuelve la ruta escrita y el número de frames.
/// Una ruta explícita se normaliza a `.preview.txt` y nunca sobrescribe (E68).
pub(crate) fn export_replay_to(
    app: &mut EditorApp,
    path: Option<&str>,
) -> Result<(PathBuf, usize), String> {
    let Some(session) = app.preview_session() else {
        return Err("No hay una sesión de Play activa para exportar".to_owned());
    };
    let count = session.recorded_frames().len();
    if count == 0 {
        return Err("La sesión no tiene frames grabados".to_owned());
    }
    let text = encode(session.recorded_frames(), session.state_hash());
    // Congela la grabación: la sesión queda reproducible pero sigue en memoria.
    if let Some(session) = app.preview_session_mut() {
        session.end_recording();
    }
    let destination = path.map_or_else(
        || export_path(&app.path),
        |text| {
            let raw = PathBuf::from(text);
            let name = raw
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("preview");
            let base = if name.to_ascii_lowercase().ends_with(".txt")
                && !crate::file_picker::is_preview_file(name)
            {
                &name[..name.len() - 4]
            } else {
                name
            };
            unique_path(raw.with_file_name(crate::file_picker::with_preview_extension(base)))
        },
    );
    atomic_write(&destination, &text)
        .map(|()| (destination, count))
        .map_err(|error| format!("No se pudo exportar el replay: {error}"))
}

/// Exporta la grabación activa sin tocar la escena ni el historial.
pub(crate) fn export_replay(app: &mut EditorApp) {
    match export_replay_to(app, None) {
        Ok((path, count)) => app.set_status(format!(
            "Replay exportado: {} ({count} frames)",
            path.display()
        )),
        Err(error) => app.set_status_level(crate::status::Level::Error, error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_editor::preview::PreviewInput;

    fn frame(elapsed_ns: u64, code: u32, value: f32) -> PreviewFrame {
        PreviewInput::default()
            .with_key(code, true)
            .with_cursor(value, -value)
            .with_scroll(value * 0.5, -value * 0.25)
            .frame(elapsed_ns)
    }

    #[test]
    fn encode_and_parse_round_trip_every_field() {
        let frames = vec![frame(16_666_667, 2, 12.5), frame(33_333_334, 9, -0.25)];
        let text = encode(&frames, 0x0123_4567_89ab_cdef);
        assert_eq!(parse_hash(&text), Some(0x0123_4567_89ab_cdef));
        let (parsed, errors) = parse(&text);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(parsed, frames);
    }

    #[test]
    fn parse_stops_accepting_frames_after_the_limit() {
        let mut text = format!("{HEADER}\n# hash 0000000000000000\n");
        for elapsed in 0..=MAX_REPLAY_FRAMES {
            text.push_str(&format!("{elapsed} 0 0 0 0 0 0\n"));
        }
        let (frames, errors) = parse(&text);
        assert_eq!(frames.len(), MAX_REPLAY_FRAMES);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("demasiados frames"), "{}", errors[0]);
    }

    #[test]
    fn parse_requires_the_header_and_a_single_valid_hash() {
        let frame = frame(1, 1, 1.0);
        let line = format!(
            "{} {} {} {} {} {} {}",
            frame.elapsed_ns(),
            frame.keys(),
            frame.mouse(),
            frame.cursor_x(),
            frame.cursor_y(),
            frame.scroll_x(),
            frame.scroll_y()
        );

        let (frames, errors) = parse(&format!("# hash 0000000000000000\n{line}\n"));
        assert_eq!(frames.len(), 1);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("falta la cabecera"))
        );

        let (_, errors) = parse(&format!("{HEADER}\n{line}\n"));
        assert!(errors.iter().any(|error| error.contains("falta el hash")));

        let (_, errors) = parse(&format!("{HEADER}\n# hash xyz\n{line}\n"));
        assert!(errors.iter().any(|error| error.contains("hash inválido")));

        let (_, errors) = parse(&format!(
            "{HEADER}\n# hash 0000000000000000\n# hash 1111111111111111\n{line}\n"
        ));
        assert!(errors.iter().any(|error| error.contains("hash duplicado")));
    }

    #[test]
    fn parse_ignores_comments_and_reports_bad_lines() {
        let good = frame(1, 1, 1.0);
        let good_line = format!(
            "{} {} {} {} {} {} {}",
            good.elapsed_ns(),
            good.keys(),
            good.mouse(),
            good.cursor_x(),
            good.cursor_y(),
            good.scroll_x(),
            good.scroll_y()
        );
        let text = format!(
            "{HEADER}\n# hash 0000000000000000\n# comment\n\n{good_line}\nmal 1 2 3\n7 512 0 0 0 0 0\n0 0 0 0 0 0 0\n5 0 32 0 0 0 0\n1 0 0 NaN 0 0 0\n"
        );
        let (frames, errors) = parse(&text);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0], good);
        assert_eq!(errors.len(), 5, "{errors:?}");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("se esperaban 7 campos")),
            "{errors:?}"
        );
        assert!(errors.iter().any(|error| error.contains("teclado")));
        assert!(errors.iter().any(|error| error.contains("ratón")));
        assert!(errors.iter().any(|error| error.contains("no finitos")));
        assert!(errors.iter().any(|error| error.contains("no monótono")));
    }

    #[test]
    fn dropped_preview_path_ignores_other_files() {
        let paths = [
            PathBuf::from("assets/sprite.png"),
            PathBuf::from("demo.scene.json"),
            PathBuf::from("primero.scene.preview-2.txt"),
            PathBuf::from("segundo.scene.preview.txt"),
        ];
        assert_eq!(
            preview_path_from_dropped(&paths),
            Some(PathBuf::from("primero.scene.preview-2.txt"))
        );
        assert_eq!(preview_path_from_dropped(&paths[..2]), None);
    }

    #[test]
    fn exporting_a_session_does_not_touch_scene_or_history() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar_preview_export_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let scene_path = root.join("demo.scene.json");
        let existing = root.join("demo.scene.preview.txt");
        std::fs::write(&existing, "previo").expect("fichero previo");

        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.path = scene_path;
        app.play();
        app.tick_play(16_666_667.0 / 1_000_000_000.0);
        let scene_before = app.document.scene().clone();
        let undo_before = app.document.can_undo();

        export_replay(&mut app);

        assert_eq!(
            std::fs::read_to_string(&existing).expect("previo"),
            "previo"
        );
        let exported = std::fs::read_to_string(root.join("demo.scene.preview-1.txt"))
            .expect("replay exportado");
        assert!(exported.starts_with(HEADER), "{exported}");
        assert!(exported.contains("# hash "), "{exported}");
        assert_eq!(
            exported
                .lines()
                .filter(|line| !line.starts_with('#'))
                .count(),
            1
        );
        assert!(!app.preview_session().expect("sesión").is_recording());
        assert_eq!(app.document.scene(), &scene_before);
        assert_eq!(app.document.can_undo(), undo_before);
        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn explicit_export_path_is_normalized_and_remembered() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar_preview_explicit_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let existing = root.join("archivo.preview.txt");
        std::fs::write(&existing, "previo").expect("fichero previo");

        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        app.path = root.join("demo.scene.json");
        app.play();
        app.tick_play(16_666_667.0 / 1_000_000_000.0);
        let requested = root.join("archivo.txt");
        let message = app
            .export_preview_replay(Some(&requested.to_string_lossy()))
            .expect("exportación explícita");
        let written = root.join("archivo.preview-1.txt");

        assert!(
            message.contains(&written.to_string_lossy().into_owned()),
            "{message}"
        );
        assert_eq!(
            std::fs::read_to_string(&existing).expect("previo"),
            "previo"
        );
        assert!(written.exists());
        assert_eq!(
            app.preview_path_text,
            written.to_string_lossy().into_owned()
        );
        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn export_path_never_overwrites_existing_files() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar_preview_e60_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let scene = root.join("demo.scene.json");
        let first = root.join("demo.scene.preview.txt");
        std::fs::write(&first, "previo").expect("fichero previo");
        assert_eq!(export_path(&scene), root.join("demo.scene.preview-1.txt"));
        assert_eq!(import_path(&scene), first);
        std::fs::write(root.join("demo.scene.preview-1.txt"), "previo").expect("fichero previo");
        assert_eq!(export_path(&scene), root.join("demo.scene.preview-2.txt"));
        assert_eq!(import_path(&scene), first);
        std::fs::remove_file(&first).expect("limpieza parcial");
        assert_eq!(import_path(&scene), root.join("demo.scene.preview-1.txt"));
        std::fs::remove_dir_all(&root).expect("limpieza");
    }
}
