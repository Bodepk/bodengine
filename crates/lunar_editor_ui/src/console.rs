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
    ValidationExport { path: Option<String> },
    Preview { action: PreviewAction },
}

const COMMANDS: [&str; 10] = [
    "spawn",
    "select",
    "destroy",
    "set",
    "get",
    "save",
    "load",
    "validation",
    "preview",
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

/// Guarda una línea y reinicia la navegación.
pub(crate) fn remember(history: &mut Vec<String>, line: &str) {
    if history.last().is_some_and(|last| last == line) {
        return;
    }
    history.push(line.to_owned());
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
            "comandos: spawn [nombre] | select <id> | destroy <id> | set <id> <clave> <valor> | get <id> [clave] | save [ruta] | load <ruta> | validation export [ruta] | preview <status|record|export|replay|validate|stop> [ruta]",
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
