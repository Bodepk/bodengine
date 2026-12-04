//! Consola de comandos del editor (E19, ADR-039).
//!
//! El parseo es puro y no sabe nada de `egui`; la ejecución reutiliza
//! `EditorApp::apply`, de modo que todas las mutaciones siguen siendo
//! validadas y deshacibles por `lunar_editor`.

use lunar_editor::EditorCommand;
use lunar_scenes::Component;

use crate::app::EditorApp;
use crate::play::PlayState;
use crate::status::Level;

/// Resultado de una línea ejecutada, con severidad para la consola.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandOutcome {
    pub(crate) level: Level,
    pub(crate) message: String,
}

/// Número máximo de comandos recordados para `↑`/`↓` (E98, ADR-110).
pub(crate) const MAX_COMMAND_HISTORY: usize = 100;

impl CommandOutcome {
    fn info(message: impl Into<String>) -> Self {
        Self {
            level: Level::Info,
            message: message.into(),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            message: message.into(),
        }
    }
}

/// Subcomandos del contrato de preview accesibles desde la consola (E62).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PreviewAction {
    Status,
    Record,
    Export { path: Option<String> },
    Replay { path: Option<String> },
    Validate { path: Option<String> },
    Stop,
}

/// Comandos aceptados por la consola acoplada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    Help,
    Spawn { name: Option<String> },
    Select { id: u64 },
    Destroy { id: u64 },
    Set { id: u64, key: String, value: String },
    Get { id: u64, key: String },
    Save { path: Option<String> },
    Load { path: String },
    Open { path: String },
    ValidationExport { path: Option<String> },
    Preview { action: PreviewAction },
    Undo { remaining: Option<usize> },
    Redo { remaining: Option<usize> },
    Duplicate,
    Copy,
    Cut,
    Paste,
    Parent { id: u64, parent: Option<u64> },
    Move { id: u64, to: usize },
}

const COMMANDS: [&str; 19] = [
    "spawn",
    "select",
    "destroy",
    "set",
    "get",
    "save",
    "load",
    "open",
    "validation",
    "preview",
    "undo",
    "redo",
    "duplicate",
    "copy",
    "cut",
    "paste",
    "parent",
    "move",
    "help",
];

/// Divide una línea en tokens, respetando comillas simples y dobles.
fn tokenize(line: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;

    for ch in line.chars() {
        match quote {
            Some(delimiter) => {
                if ch == delimiter {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => {
                    quote = Some(ch);
                    started = true;
                }
                ch if ch.is_whitespace() => {
                    if started {
                        tokens.push(std::mem::take(&mut current));
                        started = false;
                    }
                }
                ch => {
                    current.push(ch);
                    started = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err("Comilla sin cerrar".to_owned());
    }
    if started {
        tokens.push(current);
    }
    Ok(tokens)
}

fn parse_id(text: &str) -> Result<u64, String> {
    text.parse::<u64>()
        .map_err(|_| format!("Identificador no válido: {text}"))
}

fn parse_index(text: &str) -> Result<usize, String> {
    text.parse::<usize>()
        .map_err(|_| format!("Índice no válido: {text}"))
}

/// Parseo determinista de una línea. Nunca ejecuta nada.
pub(crate) fn parse(line: &str) -> Result<Command, String> {
    let tokens = tokenize(line)?;
    let Some(head) = tokens.first() else {
        return Err("Escribe un comando; «help» muestra la lista".to_owned());
    };
    let tail = &tokens[1..];
    match head.to_ascii_lowercase().as_str() {
        "help" => Ok(Command::Help),
        "spawn" => Ok(Command::Spawn {
            name: tail.first().cloned(),
        }),
        "select" => match tail {
            [id] => Ok(Command::Select { id: parse_id(id)? }),
            _ => Err("Uso: select <id>".to_owned()),
        },
        "destroy" => match tail {
            [id] => Ok(Command::Destroy { id: parse_id(id)? }),
            _ => Err("Uso: destroy <id>".to_owned()),
        },
        "set" => match tail {
            [id, key, value @ ..] if !value.is_empty() => Ok(Command::Set {
                id: parse_id(id)?,
                key: key.to_ascii_lowercase(),
                value: value.join(" "),
            }),
            _ => Err("Uso: set <id> <clave> <valor>".to_owned()),
        },
        "get" => match tail {
            [id] => Ok(Command::Get {
                id: parse_id(id)?,
                key: "name".to_owned(),
            }),
            [id, key] => Ok(Command::Get {
                id: parse_id(id)?,
                key: key.to_ascii_lowercase(),
            }),
            _ => Err("Uso: get <id> [clave]".to_owned()),
        },
        "save" => Ok(Command::Save {
            path: tail.first().cloned(),
        }),
        "load" => match tail {
            [path] => Ok(Command::Load { path: path.clone() }),
            _ => Err("Uso: load <ruta>".to_owned()),
        },
        "open" => match tail {
            [path] => Ok(Command::Open { path: path.clone() }),
            _ => Err("Uso: open <ruta>".to_owned()),
        },
        "undo" => match tail {
            [] => Ok(Command::Undo { remaining: None }),
            [remaining] => Ok(Command::Undo {
                remaining: Some(parse_index(remaining)?),
            }),
            _ => Err("Uso: undo [pendientes]".to_owned()),
        },
        "redo" => match tail {
            [] => Ok(Command::Redo { remaining: None }),
            [remaining] => Ok(Command::Redo {
                remaining: Some(parse_index(remaining)?),
            }),
            _ => Err("Uso: redo [pendientes]".to_owned()),
        },
        "duplicate" => match tail {
            [] => Ok(Command::Duplicate),
            _ => Err("Uso: duplicate".to_owned()),
        },
        "copy" => match tail {
            [] => Ok(Command::Copy),
            _ => Err("Uso: copy".to_owned()),
        },
        "cut" => match tail {
            [] => Ok(Command::Cut),
            _ => Err("Uso: cut".to_owned()),
        },
        "paste" => match tail {
            [] => Ok(Command::Paste),
            _ => Err("Uso: paste".to_owned()),
        },
        "parent" => match tail {
            [id, parent] => Ok(Command::Parent {
                id: parse_id(id)?,
                parent: if parent.eq_ignore_ascii_case("none") {
                    None
                } else {
                    Some(parse_id(parent)?)
                },
            }),
            _ => Err("Uso: parent <id> <id|none>".to_owned()),
        },
        "move" => match tail {
            [id, to] => Ok(Command::Move {
                id: parse_id(id)?,
                to: parse_index(to)?,
            }),
            _ => Err("Uso: move <id> <índice>".to_owned()),
        },
        "validation" => match tail {
            [subcommand] if subcommand.eq_ignore_ascii_case("export") => {
                Ok(Command::ValidationExport { path: None })
            }
            [subcommand, path] if subcommand.eq_ignore_ascii_case("export") => {
                Ok(Command::ValidationExport {
                    path: Some(path.clone()),
                })
            }
            _ => Err("Uso: validation export [ruta]".to_owned()),
        },
        "preview" => match tail {
            [subcommand] => match subcommand.to_ascii_lowercase().as_str() {
                "status" => Ok(Command::Preview {
                    action: PreviewAction::Status,
                }),
                "record" => Ok(Command::Preview {
                    action: PreviewAction::Record,
                }),
                "export" => Ok(Command::Preview {
                    action: PreviewAction::Export { path: None },
                }),
                "stop" => Ok(Command::Preview {
                    action: PreviewAction::Stop,
                }),
                "replay" => Ok(Command::Preview {
                    action: PreviewAction::Replay { path: None },
                }),
                "validate" => Ok(Command::Preview {
                    action: PreviewAction::Validate { path: None },
                }),
                other => Err(format!(
                    "Subcomando preview desconocido: {other} (usa status, record, export, replay, validate o stop)"
                )),
            },
            [subcommand, path] => match subcommand.to_ascii_lowercase().as_str() {
                "export" => Ok(Command::Preview {
                    action: PreviewAction::Export {
                        path: Some(path.clone()),
                    },
                }),
                "replay" => Ok(Command::Preview {
                    action: PreviewAction::Replay {
                        path: Some(path.clone()),
                    },
                }),
                "validate" => Ok(Command::Preview {
                    action: PreviewAction::Validate {
                        path: Some(path.clone()),
                    },
                }),
                other => Err(format!(
                    "«{other}» no acepta ruta; usa preview <status|record|stop>"
                )),
            },
            _ => Err("Uso: preview <status|record|export|replay|validate|stop> [ruta]".to_owned()),
        },
        other => Err(format!("Comando desconocido: {other}")),
    }
}

/// Completa el nombre del comando solo si el prefijo es inequívoco.
#[must_use]
pub(crate) fn complete(buffer: &str) -> Option<String> {
    let head = buffer.trim_start();
    if head.is_empty() || head.contains(char::is_whitespace) {
        return None;
    }
    let prefix = head.to_ascii_lowercase();
    let mut matches = COMMANDS
        .iter()
        .filter(|command| command.starts_with(&prefix))
        .copied();
    let first = matches.next()?;
    matches.next().is_none().then(|| format!("{first} "))
}

/// Mueve el índice del historial hacia atrás, guardando la línea en curso.
pub(crate) fn history_back(history: &[String], index: &mut Option<usize>, current: &mut String) {
    if history.is_empty() {
        return;
    }
    match *index {
        None => {
            *current = history.last().cloned().unwrap_or_default();
            *index = Some(history.len() - 1);
        }
        Some(0) => {}
        Some(i) => {
            *index = Some(i - 1);
            *current = history[i - 1].clone();
        }
    }
}

/// Mueve el índice del historial hacia delante; al final restaura la línea en curso.
pub(crate) fn history_forward(
    history: &[String],
    index: &mut Option<usize>,
    current: &mut String,
    draft: &str,
) {
    let Some(i) = *index else {
        return;
    };
    if i + 1 >= history.len() {
        *index = None;
        *current = draft.to_owned();
    } else {
        *index = Some(i + 1);
        *current = history[i + 1].clone();
    }
}

/// Guarda una línea y reinicia la navegación. Descarta la más antigua al
/// superar `MAX_COMMAND_HISTORY` (E98, ADR-110).
pub(crate) fn remember(history: &mut Vec<String>, line: &str) {
    if history.last().is_some_and(|last| last == line) {
        return;
    }
    history.push(line.to_owned());
    if history.len() > MAX_COMMAND_HISTORY {
        let excess = history.len() - MAX_COMMAND_HISTORY;
        history.drain(0..excess);
    }
}

fn entity(app: &EditorApp, id: u64) -> Result<&lunar_scenes::SceneEntity, String> {
    app.document
        .scene()
        .entities
        .iter()
        .find(|entity| entity.id == id)
        .ok_or_else(|| format!("Entidad #{id} no encontrada"))
}

fn parse_f32(value: &str) -> Result<f32, String> {
    value
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("Número no válido: {value}"))
}

fn set_value(app: &mut EditorApp, id: u64, key: &str, value: &str) -> Result<String, String> {
    match key {
        "name" => {
            let command = if value.is_empty() {
                EditorCommand::RenameEntity { id, name: None }
            } else {
                EditorCommand::RenameEntity {
                    id,
                    name: Some(value.to_owned()),
                }
            };
            app.try_apply(command)?;
            Ok(format!("Nombre de #{id}: {value}"))
        }
        "x" | "y" | "z" => {
            let number = parse_f32(value)?;
            let mut transform = entity(app, id)?.transform;
            match key {
                "x" => transform.translation[0] = number,
                "y" => transform.translation[1] = number,
                _ => transform.translation[2] = number,
            }
            app.try_apply(EditorCommand::SetTransform { id, transform })?;
            Ok(format!("{key} de #{id}: {number}"))
        }
        "scale" => {
            let number = parse_f32(value)?;
            let mut transform = entity(app, id)?.transform;
            transform.scale = [number; 3];
            app.try_apply(EditorCommand::SetTransform { id, transform })?;
            Ok(format!("Escala de #{id}: {number}"))
        }
        "parent" => {
            let parent = if value.eq_ignore_ascii_case("none") || value.is_empty() {
                None
            } else {
                Some(parse_id(value)?)
            };
            app.try_apply(EditorCommand::SetParent { id, parent })?;
            Ok(match parent {
                Some(parent) => format!("#{id} ahora es hijo de #{parent}"),
                None => format!("#{id} ahora es raíz"),
            })
        }
        "asset" => {
            let found = entity(app, id)?
                .components
                .iter()
                .enumerate()
                .find(|(_, component)| component.asset_path().is_some())
                .map(|(index, component)| (index, crate::guids::with_asset_path(component, value)))
                .ok_or_else(|| format!("#{id} no tiene un componente con asset"))?;
            app.try_apply(EditorCommand::SetComponent {
                id,
                index: found.0,
                component: found.1,
            })?;
            Ok(format!("Asset de #{id}: {value}"))
        }
        _ => Err(format!(
            "Clave desconocida: {key} (usa name, x, y, z, scale, parent o asset)"
        )),
    }
}

fn get_value(app: &EditorApp, id: u64, key: &str) -> Result<String, String> {
    let entity = entity(app, id)?;
    match key {
        "name" => Ok(entity
            .name
            .clone()
            .unwrap_or_else(|| format!("Entidad {id}"))),
        "x" => Ok(format!("{}", entity.transform.translation[0])),
        "y" => Ok(format!("{}", entity.transform.translation[1])),
        "z" => Ok(format!("{}", entity.transform.translation[2])),
        "scale" => Ok(format!("{:?}", entity.transform.scale)),
        "parent" => Ok(entity
            .parent
            .map_or_else(|| "none".to_owned(), |parent| format!("#{parent}"))),
        "components" => {
            let labels: Vec<&str> = entity
                .components
                .iter()
                .map(|component| match component {
                    Component::Mesh { .. } => "mesh",
                    Component::Image { .. } => "image",
                    Component::Sprite { .. } => "sprite",
                    Component::Audio { .. } => "audio",
                    Component::Collider2D { .. } => "collider2d",
                    Component::Collider3D { .. } => "collider3d",
                    Component::PrefabRef { .. } => "prefab_ref",
                })
                .collect();
            Ok(if labels.is_empty() {
                "sin componentes".to_owned()
            } else {
                labels.join(", ")
            })
        }
        "asset" => {
            let paths: Vec<&str> = entity
                .components
                .iter()
                .filter_map(Component::asset_path)
                .collect();
            Ok(if paths.is_empty() {
                "sin assets".to_owned()
            } else {
                paths.join(", ")
            })
        }
        _ => Err(format!(
            "Clave desconocida: {key} (usa name, x, y, z, scale, parent, components o asset)"
        )),
    }
}

fn preview_status(app: &EditorApp) -> String {
    let state = app.play_state;
    app.preview_session().map_or_else(
        || "Sin sesión de preview; usa «preview record» o «preview replay»".to_owned(),
        |session| crate::viewport_bar::preview_hud_text(state, session, app.preview_verification),
    )
}

fn preview_validate(app: &mut EditorApp, path: Option<&str>) -> CommandOutcome {
    if let Some(path) = path {
        app.remember_preview_path(path);
    }
    match app.validate_preview_replay() {
        Ok(message) => CommandOutcome::info(message),
        Err(error) => CommandOutcome::error(error),
    }
}

/// Ejecuta un comando ya parseado contra la aplicación.
#[must_use]
pub(crate) fn execute(app: &mut EditorApp, command: Command) -> CommandOutcome {
    match command {
        Command::Help => CommandOutcome::info(
            "comandos: spawn [nombre] | select <id> | destroy <id> | set <id> <clave> <valor> | get <id> [clave] | save [ruta] | open <ruta> | load <ruta> (alias) | undo [pendientes] | redo [pendientes] | duplicate | copy | cut | paste | parent <id> <id|none> | move <id> <índice> | validation export [ruta] | preview <status|record|export|replay|validate|stop> [ruta]",
        ),
        Command::Spawn { name } => {
            let id = crate::helpers::next_entity_id(app.document.scene());
            match app.try_apply(EditorCommand::CreateEntity { id, name }) {
                Ok(()) => {
                    app.document.select(&[id]);
                    CommandOutcome::info(format!("Creada entidad #{id}"))
                }
                Err(error) => CommandOutcome::error(error),
            }
        }
        Command::Select { id } => {
            if entity(app, id).is_err() {
                return CommandOutcome::error(format!("Entidad #{id} no encontrada"));
            }
            app.select_clicked(id, false, false);
            CommandOutcome::info(format!("Entidad #{id} seleccionada"))
        }
        Command::Destroy { id } => {
            if entity(app, id).is_err() {
                return CommandOutcome::error(format!("Entidad #{id} no encontrada"));
            }
            match app.try_apply(EditorCommand::DeleteEntity { id }) {
                Ok(()) => CommandOutcome::info(format!("Borrada entidad #{id}")),
                Err(error) => CommandOutcome::error(error),
            }
        }
        Command::Set { id, key, value } => match set_value(app, id, &key, &value) {
            Ok(message) => CommandOutcome::info(message),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Get { id, key } => match get_value(app, id, &key) {
            Ok(value) => CommandOutcome::info(format!("#{id} {key}: {value}")),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Save { path } => match app.console_save(path.as_deref()) {
            Ok(message) => CommandOutcome::info(message),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Load { path } => match app.console_load(&path) {
            Ok(message) => CommandOutcome::info(message),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Open { path } => match app.console_load(&path) {
            Ok(message) => CommandOutcome::info(message),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Undo { remaining } => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            let before = app.document.undo_len();
            if let Some(remaining) = remaining {
                app.undo_to(remaining);
            } else {
                app.undo();
            }
            let done = before.saturating_sub(app.document.undo_len());
            if done == 0 {
                CommandOutcome::error("Nada para deshacer")
            } else {
                CommandOutcome::info(format!("Deshechas {done} operación(es)"))
            }
        }
        Command::Redo { remaining } => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            let before = app.document.redo_len();
            if let Some(remaining) = remaining {
                app.redo_to(remaining);
            } else {
                app.redo();
            }
            let done = before.saturating_sub(app.document.redo_len());
            if done == 0 {
                CommandOutcome::error("Nada para rehacer")
            } else {
                CommandOutcome::info(format!("Rehechas {done} operación(es)"))
            }
        }
        Command::Duplicate => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            if app.document.selection().is_empty() {
                return CommandOutcome::error("Selecciona una entidad para duplicar");
            }
            let before = app.document.scene().entities.len();
            app.duplicate_selected();
            let after = app.document.scene().entities.len();
            if after > before {
                CommandOutcome::info(format!("Duplicadas {} entidad(es)", after - before))
            } else {
                CommandOutcome::error(app.status_text().to_owned())
            }
        }
        Command::Copy => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            if app.document.selection().is_empty() {
                return CommandOutcome::error("Selecciona una entidad para copiar");
            }
            app.copy_selected();
            CommandOutcome::info(format!("Copiadas {} entidad(es)", app.clipboard.len()))
        }
        Command::Cut => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            if app.document.selection().is_empty() {
                return CommandOutcome::error("Selecciona una entidad para cortar");
            }
            let before = app.document.scene().entities.len();
            app.cut_selected();
            let after = app.document.scene().entities.len();
            if after < before {
                CommandOutcome::info(format!("Cortadas {} entidad(es)", before - after))
            } else {
                CommandOutcome::error(app.status_text().to_owned())
            }
        }
        Command::Paste => {
            if !app.ensure_editable() {
                return CommandOutcome::error("Detén la simulación antes de editar");
            }
            if !app.has_clipboard() {
                return CommandOutcome::error("Portapapeles vacío");
            }
            let before = app.document.scene().entities.len();
            app.paste_clipboard();
            let after = app.document.scene().entities.len();
            if after > before {
                CommandOutcome::info(format!("Pegadas {} entidad(es)", after - before))
            } else {
                CommandOutcome::error(app.status_text().to_owned())
            }
        }
        Command::Parent { id, parent } => {
            match app.try_apply(EditorCommand::SetParent { id, parent }) {
                Ok(()) => CommandOutcome::info(match parent {
                    Some(parent) => format!("#{id} ahora es hijo de #{parent}"),
                    None => format!("#{id} ahora es raíz"),
                }),
                Err(error) => CommandOutcome::error(error),
            }
        }
        Command::Move { id, to } => match app.try_apply(EditorCommand::MoveEntity { id, to }) {
            Ok(()) => CommandOutcome::info(format!("Entidad #{id} movida al índice {to}")),
            Err(error) => CommandOutcome::error(error),
        },
        Command::ValidationExport { path } => match app.export_validation_report(path.as_deref()) {
            Ok(message) => CommandOutcome::info(message),
            Err(error) => CommandOutcome::error(error),
        },
        Command::Preview { action } => match action {
            PreviewAction::Status => CommandOutcome::info(preview_status(app)),
            PreviewAction::Record => {
                if app.play_state != PlayState::Stopped {
                    CommandOutcome::error("Detén el Play antes de grabar un replay")
                } else {
                    app.play();
                    CommandOutcome::info(app.status_text().to_owned())
                }
            }
            PreviewAction::Export { path } => match app.export_preview_replay(path.as_deref()) {
                Ok(message) => CommandOutcome::info(message),
                Err(error) => CommandOutcome::error(error),
            },
            PreviewAction::Replay { path } => match app.load_preview_replay(path.as_deref()) {
                Ok(message) => CommandOutcome::info(message),
                Err(error) => CommandOutcome::error(error),
            },
            PreviewAction::Validate { path } => preview_validate(app, path.as_deref()),
            PreviewAction::Stop => {
                if app.play_state == PlayState::Stopped {
                    CommandOutcome::info("Preview ya detenido")
                } else {
                    app.stop_play();
                    CommandOutcome::info(app.status_text().to_owned())
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_keeps_quoted_values_together() {
        let tokens = tokenize("set 2 name \"Heroe Azul\"").unwrap();
        assert_eq!(tokens, ["set", "2", "name", "Heroe Azul"]);
        assert!(tokenize("set 2 name 'abierta").is_err());
    }

    #[test]
    fn parse_accepts_every_command_and_rejects_bad_input() {
        assert_eq!(
            parse(""),
            Err("Escribe un comando; «help» muestra la lista".to_owned())
        );
        assert_eq!(parse("help").unwrap(), Command::Help);
        assert_eq!(
            parse("SPAWN nave").unwrap(),
            Command::Spawn {
                name: Some("nave".to_owned())
            }
        );
        assert_eq!(parse("select 3").unwrap(), Command::Select { id: 3 });
        assert_eq!(parse("destroy 3").unwrap(), Command::Destroy { id: 3 });
        assert_eq!(
            parse("set 3 x -1.5").unwrap(),
            Command::Set {
                id: 3,
                key: "x".to_owned(),
                value: "-1.5".to_owned()
            }
        );
        assert_eq!(
            parse("get 3").unwrap(),
            Command::Get {
                id: 3,
                key: "name".to_owned()
            }
        );
        assert_eq!(parse("save").unwrap(), Command::Save { path: None });
        assert_eq!(
            parse("load escena.json").unwrap(),
            Command::Load {
                path: "escena.json".to_owned()
            }
        );
        assert_eq!(
            parse("open escena.json").unwrap(),
            Command::Open {
                path: "escena.json".to_owned()
            }
        );
        assert_eq!(parse("undo").unwrap(), Command::Undo { remaining: None });
        assert_eq!(
            parse("undo 2").unwrap(),
            Command::Undo { remaining: Some(2) }
        );
        assert_eq!(
            parse("REDO 0").unwrap(),
            Command::Redo { remaining: Some(0) }
        );
        assert_eq!(parse("duplicate").unwrap(), Command::Duplicate);
        assert_eq!(parse("copy").unwrap(), Command::Copy);
        assert_eq!(parse("cut").unwrap(), Command::Cut);
        assert_eq!(parse("paste").unwrap(), Command::Paste);
        assert_eq!(
            parse("parent 3 4").unwrap(),
            Command::Parent {
                id: 3,
                parent: Some(4)
            }
        );
        assert_eq!(
            parse("parent 3 none").unwrap(),
            Command::Parent {
                id: 3,
                parent: None
            }
        );
        assert_eq!(parse("move 3 0").unwrap(), Command::Move { id: 3, to: 0 });
        assert!(parse("undo dos").is_err());
        assert!(parse("redo -1").is_err());
        assert!(parse("duplicate 1").is_err());
        assert!(parse("parent 3").is_err());
        assert!(parse("parent 3 xx").is_err());
        assert!(parse("move 3 x").is_err());
        assert!(parse("open").is_err());
        assert_eq!(
            parse("validation export").unwrap(),
            Command::ValidationExport { path: None }
        );
        assert_eq!(
            parse("VALIDATION export \"copia.txt\"").unwrap(),
            Command::ValidationExport {
                path: Some("copia.txt".to_owned())
            }
        );
        assert!(parse("validation").is_err());
        assert!(parse("validation export a b").is_err());
        assert_eq!(
            parse("preview status").unwrap(),
            Command::Preview {
                action: PreviewAction::Status
            }
        );
        assert_eq!(
            parse("PREVIEW record").unwrap(),
            Command::Preview {
                action: PreviewAction::Record
            }
        );
        assert_eq!(
            parse("preview export").unwrap(),
            Command::Preview {
                action: PreviewAction::Export { path: None }
            }
        );
        assert_eq!(
            parse("preview export \"copia.preview.txt\"").unwrap(),
            Command::Preview {
                action: PreviewAction::Export {
                    path: Some("copia.preview.txt".to_owned())
                }
            }
        );
        assert_eq!(
            parse("preview replay \"ruta con espacio.txt\"").unwrap(),
            Command::Preview {
                action: PreviewAction::Replay {
                    path: Some("ruta con espacio.txt".to_owned())
                }
            }
        );
        assert_eq!(
            parse("preview validate").unwrap(),
            Command::Preview {
                action: PreviewAction::Validate { path: None }
            }
        );
        assert_eq!(
            parse("preview stop").unwrap(),
            Command::Preview {
                action: PreviewAction::Stop
            }
        );
        assert!(parse("preview teleport").is_err());
        assert!(parse("preview status extra").is_err());
        assert!(parse("destroy xx").is_err());
        assert!(parse("teleport 1").is_err());
    }

    #[test]
    fn completion_only_fires_for_a_unique_prefix() {
        assert_eq!(complete("spa"), Some("spawn ".to_owned()));
        assert_eq!(complete("pre"), Some("preview ".to_owned()));
        assert_eq!(complete("s"), None);
        assert_eq!(complete("set x"), None);
        assert_eq!(complete("  lo"), Some("load ".to_owned()));
        assert_eq!(complete("op"), Some("open ".to_owned()));
        assert_eq!(complete("u"), Some("undo ".to_owned()));
        assert_eq!(complete("re"), Some("redo ".to_owned()));
        assert_eq!(complete("p"), None);
        assert_eq!(complete("c"), None);
        assert_eq!(complete("par"), Some("parent ".to_owned()));
    }

    #[test]
    fn history_walks_back_and_forth_without_losing_the_draft() {
        let history = ["spawn uno".to_owned(), "get 1".to_owned()].to_vec();
        let mut index = None;
        let mut current = "borrador".to_owned();
        history_back(&history, &mut index, &mut current);
        assert_eq!(current, "get 1");
        history_back(&history, &mut index, &mut current);
        assert_eq!(current, "spawn uno");
        history_forward(&history, &mut index, &mut current, "borrador");
        assert_eq!(current, "get 1");
        history_forward(&history, &mut index, &mut current, "borrador");
        assert_eq!(current, "borrador");
    }

    #[test]
    fn history_deduplicates_consecutive_lines() {
        let mut history = Vec::new();
        remember(&mut history, "help");
        remember(&mut history, "help");
        remember(&mut history, "get 1");
        assert_eq!(history, ["help", "get 1"]);
    }

    #[test]
    fn history_keeps_only_the_most_recent_commands() {
        let mut history = Vec::new();
        for index in 0..MAX_COMMAND_HISTORY + 5 {
            remember(&mut history, &format!("get {index}"));
        }
        assert_eq!(history.len(), MAX_COMMAND_HISTORY);
        assert_eq!(history.first().map(String::as_str), Some("get 5"));
        let expected = format!("get {}", MAX_COMMAND_HISTORY + 4);
        assert_eq!(history.last().map(String::as_str), Some(expected.as_str()));
    }

    #[test]
    fn commands_mutate_and_read_the_document() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);

        let spawned = execute(&mut app, parse("spawn nave").unwrap());
        assert_eq!(spawned.level, Level::Info);
        assert_eq!(app.document.scene().entities.len(), 1);
        let id = app.document.scene().entities[0].id;
        assert_eq!(
            app.document.scene().entities[0].name.as_deref(),
            Some("nave")
        );

        assert_eq!(
            execute(&mut app, parse(&format!("set {id} y 4.5")).unwrap()).level,
            Level::Info
        );
        let read = execute(&mut app, parse(&format!("get {id} y")).unwrap());
        assert!(read.message.contains("4.5"), "{}", read.message);

        let renamed = execute(
            &mut app,
            parse(&format!("set {id} name \"Nave Azul\"")).unwrap(),
        );
        assert!(renamed.message.contains("Nave Azul"));
        assert_eq!(
            app.document.scene().entities[0].name.as_deref(),
            Some("Nave Azul")
        );

        let missing = execute(&mut app, parse("set 999 x 1").unwrap());
        assert_eq!(missing.level, Level::Error);

        assert_eq!(
            execute(&mut app, parse(&format!("destroy {id}")).unwrap()).level,
            Level::Info
        );
        assert!(app.document.scene().entities.is_empty());
    }

    #[test]
    fn select_command_focuses_entity_and_keeps_anchor() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let spawned = execute(&mut app, parse("spawn nave").unwrap());
        assert_eq!(spawned.level, Level::Info);
        let id = app.document.scene().entities[0].id;
        app.clear_selection();

        let missing = execute(&mut app, parse("select 999").unwrap());
        assert_eq!(missing.level, Level::Error);
        assert!(app.document.selection().is_empty());

        let selected = execute(&mut app, parse(&format!("select {id}")).unwrap());
        assert_eq!(selected.level, Level::Info, "{}", selected.message);
        assert_eq!(app.document.selection(), &[id]);
        assert_eq!(app.selection_anchor, Some(id));

        let before = app.document.scene().clone();
        let again = execute(&mut app, parse(&format!("select {id}")).unwrap());
        assert_eq!(again.level, Level::Info);
        assert_eq!(app.document.scene(), &before);
    }

    #[test]
    fn editing_commands_share_history_and_clipboard() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        assert_eq!(
            execute(&mut app, parse("spawn alfa").unwrap()).level,
            Level::Info
        );
        assert_eq!(
            execute(&mut app, parse("spawn beta").unwrap()).level,
            Level::Info
        );
        let ids: Vec<u64> = app.document.scene().entities.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), 2);

        assert_eq!(
            execute(&mut app, parse(&format!("select {}", ids[0])).unwrap()).level,
            Level::Info
        );
        assert_eq!(execute(&mut app, parse("copy").unwrap()).level, Level::Info);
        assert_eq!(app.clipboard.len(), 1);
        assert_eq!(
            execute(&mut app, parse("duplicate").unwrap()).level,
            Level::Info
        );
        assert_eq!(app.document.scene().entities.len(), 3);
        let copy = app.document.selection()[0];
        assert!(!ids.contains(&copy));

        assert_eq!(execute(&mut app, parse("undo").unwrap()).level, Level::Info);
        assert_eq!(app.document.scene().entities.len(), 2);
        assert_eq!(execute(&mut app, parse("redo").unwrap()).level, Level::Info);
        assert_eq!(app.document.scene().entities.len(), 3);

        assert_eq!(
            execute(&mut app, parse(&format!("select {copy}")).unwrap()).level,
            Level::Info
        );
        assert_eq!(execute(&mut app, parse("cut").unwrap()).level, Level::Info);
        assert_eq!(app.document.scene().entities.len(), 2);
        assert_eq!(app.clipboard.len(), 1);
        assert_eq!(
            execute(&mut app, parse("paste").unwrap()).level,
            Level::Info
        );
        assert_eq!(app.document.scene().entities.len(), 3);
        let pasted = app.document.selection()[0];
        assert!(!ids.contains(&pasted));

        assert_eq!(
            execute(
                &mut app,
                parse(&format!("parent {pasted} {}", ids[0])).unwrap()
            )
            .level,
            Level::Info
        );
        assert_eq!(
            app.document
                .scene()
                .entities
                .iter()
                .find(|entity| entity.id == pasted)
                .and_then(|entity| entity.parent),
            Some(ids[0])
        );

        assert_eq!(
            execute(&mut app, parse(&format!("move {pasted} 0")).unwrap()).level,
            Level::Info
        );
        assert_eq!(app.document.scene().entities[0].id, pasted);
        assert_eq!(execute(&mut app, parse("undo").unwrap()).level, Level::Info);
        assert_eq!(app.document.scene().entities[2].id, pasted);
    }

    #[test]
    fn editing_commands_report_missing_targets_and_respect_play_lock() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        assert_eq!(
            execute(&mut app, parse("copy").unwrap()).level,
            Level::Error
        );
        assert_eq!(
            execute(&mut app, parse("paste").unwrap()).level,
            Level::Error
        );
        assert_eq!(
            execute(&mut app, parse("undo").unwrap()).level,
            Level::Error
        );
        assert_eq!(
            execute(&mut app, parse("redo").unwrap()).level,
            Level::Error
        );
        assert_eq!(
            execute(&mut app, parse("parent 99 none").unwrap()).level,
            Level::Error
        );
        assert_eq!(
            execute(&mut app, parse("move 99 0").unwrap()).level,
            Level::Error
        );

        app.play();
        let locked = execute(&mut app, parse("duplicate").unwrap());
        assert_eq!(locked.level, Level::Error);
        assert!(locked.message.contains("simulación"), "{}", locked.message);
        app.stop_play();
    }

    #[test]
    fn validation_export_writes_a_fresh_report_without_touching_the_scene() {
        let ctx = egui::Context::default();
        let unique = crate::guids::generate_guid(76);
        let root = std::env::temp_dir().join(format!("lunar_console_e76_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let mut app = EditorApp::new(None, &ctx);
        app.path = root.join("demo.scene.json");
        app.validation_issues = vec![crate::validation::Issue::error(
            crate::validation::IssueCategory::Entity,
            Some(1),
            "Entidad #1: rota",
        )];
        let before = app.document.scene().clone();

        let first = execute(&mut app, parse("validation export").unwrap());
        assert_eq!(first.level, Level::Info, "{}", first.message);
        let first_path = root.join("demo.scene.validation.txt");
        assert!(first_path.exists());
        assert!(
            std::fs::read_to_string(&first_path)
                .expect("informe")
                .contains("Entidad #1: rota")
        );

        let second = execute(&mut app, parse("validation export").unwrap());
        assert_eq!(second.level, Level::Info, "{}", second.message);
        let second_path = root.join("demo.scene.validation-1.txt");
        assert!(second_path.exists());
        assert_eq!(app.document.scene(), &before);

        let explicit = root.join("copia.txt");
        let explicit_line = format!("validation export \"{}\"", explicit.to_string_lossy());
        let third = execute(&mut app, parse(&explicit_line).unwrap());
        assert_eq!(third.level, Level::Info, "{}", third.message);
        assert!(root.join("copia.validation.txt").exists());
        assert!(!explicit.exists());

        std::fs::remove_dir_all(&root).expect("limpieza");
    }

    #[test]
    fn save_and_load_use_temporary_files() {
        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let _ = execute(&mut app, parse("spawn nave").unwrap());
        let target = std::env::temp_dir().join(format!(
            "lunar_console_{}_{}.json",
            std::process::id(),
            crate::guids::generate_guid(91)
        ));
        let path = target.to_string_lossy().replace('\\', "/");
        let saved = execute(&mut app, parse(&format!("save \"{path}\"")).unwrap());
        assert_eq!(saved.level, Level::Info, "{}", saved.message);
        assert!(target.exists());

        let mut other = EditorApp::new(None, &ctx);
        let loaded = execute(&mut other, parse(&format!("load \"{path}\"")).unwrap());
        assert_eq!(loaded.level, Level::Info, "{}", loaded.message);
        assert_eq!(other.document.scene().entities.len(), 1);

        let mut third = EditorApp::new(None, &ctx);
        let opened = execute(&mut third, parse(&format!("open \"{path}\"")).unwrap());
        assert_eq!(opened.level, Level::Info, "{}", opened.message);
        assert_eq!(third.document.scene().entities.len(), 1);
        let _ = std::fs::remove_file(&target);
    }

    #[test]
    fn preview_commands_control_the_session_and_publish_validation_issues() {
        use lunar_editor::preview::{PreviewInput, PreviewSession};
        use lunar_scenes::Scene;

        let ctx = egui::Context::default();
        let mut app = EditorApp::new(None, &ctx);
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lunar_console_preview_{unique}"));
        std::fs::create_dir_all(&root).expect("directorio");
        let scene_path = root.join("demo.scene.json");
        app.path = scene_path.clone();
        app.path_text = scene_path.to_string_lossy().into_owned();

        let idle = execute(&mut app, parse("preview status").unwrap());
        assert_eq!(idle.level, Level::Info);
        assert!(idle.message.contains("Sin sesión"), "{}", idle.message);

        let recorded = execute(&mut app, parse("preview record").unwrap());
        assert_eq!(recorded.level, Level::Info, "{}", recorded.message);
        assert_eq!(app.play_state, PlayState::Playing);
        assert!(
            app.preview_session()
                .expect("sesión de grabación")
                .is_recording()
        );
        assert_eq!(
            execute(&mut app, parse("preview record").unwrap()).level,
            Level::Error
        );

        app.tick_play(16_666_667.0 / 1_000_000_000.0);
        app.tick_play(16_666_667.0 / 1_000_000_000.0);
        let exported = execute(&mut app, parse("preview export").unwrap());
        assert_eq!(exported.level, Level::Info, "{}", exported.message);
        assert!(exported.message.contains("Replay exportado"));
        assert!(scene_path.with_extension("preview.txt").exists());
        assert!(
            !app.preview_session()
                .expect("sesión exportada")
                .is_recording()
        );

        let stopped = execute(&mut app, parse("preview stop").unwrap());
        assert_eq!(stopped.level, Level::Info);
        assert_eq!(app.play_state, PlayState::Stopped);
        assert!(app.preview_session().is_none());

        let frames: Vec<_> = (1..=2)
            .map(|n| PreviewInput::default().frame(n * 16_666_667))
            .collect();
        let mut reference = PreviewSession::start(&Scene::new());
        assert_eq!(reference.load_frames(&frames), Ok(frames.len()));
        assert!(reference.start_replay());
        for _ in 0..frames.len() {
            reference
                .step(PreviewInput::default().frame(u64::MAX))
                .expect("paso de referencia");
        }
        let hash = reference.state_hash();

        let replay = root.join("demo.scene.preview.txt");
        let replay_arg = replay.to_string_lossy().replace('\\', "/");
        std::fs::write(&replay, crate::preview_io::encode(&frames, hash)).expect("replay");
        let valid = execute(
            &mut app,
            parse(&format!("preview validate \"{replay_arg}\"")).unwrap(),
        );
        assert_eq!(valid.level, Level::Info, "{}", valid.message);
        assert!(valid.message.contains("Replay válido"));
        assert!(
            app.validation_issues
                .iter()
                .all(|issue| issue.category != crate::validation::IssueCategory::Preview)
        );

        let broken = root.join("broken.preview.txt");
        let broken_arg = broken.to_string_lossy().replace('\\', "/");
        std::fs::write(&broken, "línea mal escrita\n").expect("replay roto");
        let invalid = execute(
            &mut app,
            parse(&format!("preview validate \"{broken_arg}\"")).unwrap(),
        );
        assert_eq!(invalid.level, Level::Error, "{}", invalid.message);
        assert!(app.validation_issues.iter().any(|issue| {
            issue.category == crate::validation::IssueCategory::Preview
                && issue.message.contains("línea 1")
        }));

        let loaded = execute(
            &mut app,
            parse(&format!("preview replay \"{replay_arg}\"")).unwrap(),
        );
        assert_eq!(loaded.level, Level::Info, "{}", loaded.message);
        assert_eq!(app.play_state, PlayState::Playing);
        assert!(
            app.preview_session()
                .expect("sesión de replay")
                .is_replay_playing()
        );
        assert_eq!(
            app.preview_verification,
            crate::play::PreviewVerification::Pending
        );
        for _ in 0..frames.len() {
            app.tick_play(16_666_667.0 / 1_000_000_000.0);
        }
        assert!(
            app.status_text().contains("Replay verificado"),
            "{}",
            app.status_text()
        );
        assert_eq!(
            app.preview_verification,
            crate::play::PreviewVerification::Verified {
                expected: hash,
                actual: hash
            }
        );

        let status = execute(&mut app, parse("preview status").unwrap());
        assert_eq!(status.level, Level::Info);
        assert!(status.message.contains("hash"), "{}", status.message);
        assert!(
            status.message.contains("replay verificado"),
            "{}",
            status.message
        );

        let _ = execute(&mut app, parse("preview stop").unwrap());
        let wrong = root.join("wrong.preview.txt");
        let wrong_arg = wrong.to_string_lossy().replace('\\', "/");
        std::fs::write(&wrong, crate::preview_io::encode(&frames, hash ^ 1)).expect("replay");
        let loaded_wrong = execute(
            &mut app,
            parse(&format!("preview replay \"{wrong_arg}\"")).unwrap(),
        );
        assert_eq!(loaded_wrong.level, Level::Info);
        assert_eq!(
            app.preview_verification,
            crate::play::PreviewVerification::Pending
        );
        for _ in 0..frames.len() {
            app.tick_play(16_666_667.0 / 1_000_000_000.0);
        }
        assert!(
            app.status_text().contains("Replay divergente"),
            "{}",
            app.status_text()
        );
        assert!(matches!(
            app.preview_verification,
            crate::play::PreviewVerification::Divergent { .. }
        ));
        assert!(app.validation_issues.iter().any(|issue| {
            issue.category == crate::validation::IssueCategory::Preview
                && issue.message.contains("Replay divergente")
        }));

        let _ = execute(&mut app, parse("preview stop").unwrap());
        std::fs::remove_dir_all(&root).expect("limpieza");
    }
}
