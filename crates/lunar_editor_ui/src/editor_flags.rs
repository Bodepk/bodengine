//! Banderas de edición por entidad: ocultar y bloquear (E103, ADR-116).
//!
//! Este módulo es puro y editor-owned: no toca el esquema v2, la ABI ni la
//! escena. Vive en el sidecar `editor.map.txt` junto a la escena y solo se
//! escribe en un guardado explícito.

use std::collections::HashMap;

use lunar_editor::EditorCommand;

/// Nombre del fichero lateral de banderas.
pub(crate) const MAP_FILE: &str = "editor.map.txt";

/// Banderas editoriales de una entidad. Sin entrada en el mapa equivale a
/// visible y editable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) hidden: bool,
    pub(crate) locked: bool,
}

pub(crate) type FlagMap = HashMap<u64, Flags>;

#[must_use]
pub(crate) fn is_hidden(map: &FlagMap, id: u64) -> bool {
    map.get(&id).is_some_and(|flags| flags.hidden)
}

#[must_use]
pub(crate) fn is_locked(map: &FlagMap, id: u64) -> bool {
    map.get(&id).is_some_and(|flags| flags.locked)
}

pub(crate) fn set_hidden(map: &mut FlagMap, id: u64, hidden: bool) {
    let flags = map.entry(id).or_default();
    flags.hidden = hidden;
    prune(map, id);
}

pub(crate) fn set_locked(map: &mut FlagMap, id: u64, locked: bool) {
    let flags = map.entry(id).or_default();
    flags.locked = locked;
    prune(map, id);
}

fn prune(map: &mut FlagMap, id: u64) {
    if map
        .get(&id)
        .is_some_and(|flags| !flags.hidden && !flags.locked)
    {
        map.remove(&id);
    }
}

/// Solo se escriben las banderas activas, ordenadas por id y sin duplicados.
#[must_use]
pub(crate) fn encode(map: &FlagMap) -> String {
    let mut ids: Vec<u64> = map.keys().copied().collect();
    ids.sort_unstable();
    let mut text = String::from("# lunar editor.map.txt (ADR-116)\n");
    for id in ids {
        let Some(flags) = map.get(&id) else {
            continue;
        };
        if flags.hidden {
            text.push_str(&format!("hidden={id}\n"));
        }
        if flags.locked {
            text.push_str(&format!("locked={id}\n"));
        }
    }
    text
}

/// Decodificación tolerante: ignora comentarios, claves desconocidas, ids no
/// numéricos y líneas duplicadas.
#[must_use]
pub(crate) fn decode(text: &str) -> FlagMap {
    let mut map = FlagMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Ok(id) = value.trim().parse::<u64>() else {
            continue;
        };
        match key.trim() {
            "hidden" => set_hidden(&mut map, id, true),
            "locked" => set_locked(&mut map, id, true),
            _ => {}
        }
    }
    map
}

/// Poda ids que ya no existen en la escena, igual que los demás sidecars.
pub(crate) fn retain(map: &mut FlagMap, ids: &[u64]) {
    map.retain(|id, _| ids.contains(id));
}

/// Ids de escena que un comando modifica o usa como destino. Crear entidades
/// nuevas no tiene objetivos bloqueables.
#[must_use]
pub(crate) fn command_targets(command: &EditorCommand) -> Vec<u64> {
    match command {
        EditorCommand::CreateEntity { .. }
        | EditorCommand::SavePrefab { .. }
        | EditorCommand::DeletePrefab { .. }
        | EditorCommand::UpdatePrefab { .. }
        | EditorCommand::MaterialEdit
        | EditorCommand::LightEdit
        | EditorCommand::EnvironmentEdit
        | EditorCommand::UiEdit => Vec::new(),
        EditorCommand::DeleteEntity { id }
        | EditorCommand::RenameEntity { id, .. }
        | EditorCommand::SetTransform { id, .. }
        | EditorCommand::AddComponent { id, .. }
        | EditorCommand::SetComponent { id, .. }
        | EditorCommand::RemoveComponent { id, .. }
        | EditorCommand::SetAnimationClips { id, .. }
        | EditorCommand::SetSpriteMeta { id, .. }
        | EditorCommand::MoveEntity { id, .. }
        | EditorCommand::DuplicateEntity { id, .. } => vec![*id],
        EditorCommand::DeleteEntities { ids } => ids.clone(),
        EditorCommand::SetParent { id, parent } => {
            let mut targets = vec![*id];
            if let Some(parent) = parent {
                targets.push(*parent);
            }
            targets
        }
        EditorCommand::SetComponents { changes } => changes.iter().map(|(id, _, _)| *id).collect(),
        EditorCommand::DuplicateEntities { copies, .. } => {
            copies.iter().map(|(id, _)| *id).collect()
        }
        EditorCommand::PasteEntities { entities } => {
            entities.iter().filter_map(|entity| entity.parent).collect()
        }
        EditorCommand::SetTransforms { transforms } => {
            transforms.iter().map(|(id, _)| *id).collect()
        }
        EditorCommand::ApplyPrefab {
            transforms,
            components,
            ..
        } => {
            let mut targets: Vec<u64> = transforms.iter().map(|(id, _)| *id).collect();
            targets.extend(components.iter().map(|(id, _, _)| *id));
            targets
        }
        EditorCommand::ReconcilePrefab { replacements, .. } => replacements
            .iter()
            .map(|replacement| replacement.root)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_sorts_active_flags_and_decode_round_trips() {
        let mut map = FlagMap::new();
        set_hidden(&mut map, 5, true);
        set_locked(&mut map, 5, true);
        set_locked(&mut map, 2, true);
        set_hidden(&mut map, 9, true);
        set_hidden(&mut map, 9, false);

        let text = encode(&map);
        assert_eq!(
            text,
            "# lunar editor.map.txt (ADR-116)\nlocked=2\nhidden=5\nlocked=5\n"
        );
        assert_eq!(decode(&text), map);
        assert!(!is_hidden(&map, 2));
        assert!(is_locked(&map, 2));
        assert!(is_hidden(&map, 5));
        assert!(!is_locked(&map, 9));
    }

    #[test]
    fn decode_is_tolerant_of_comments_unknown_keys_and_bad_ids() {
        let map = decode(
            "# comentario\n\
             \n\
             hidden=3\n\
             locked=3\n\
             hidden=abc\n\
             hidden=\n\
             other=4\n\
             basura\n\
             locked=7\n\
             hidden=3\n",
        );
        assert_eq!(map.len(), 2);
        assert!(is_hidden(&map, 3));
        assert!(is_locked(&map, 3));
        assert!(is_locked(&map, 7));
        assert!(!is_hidden(&map, 7));
    }

    #[test]
    fn clearing_both_flags_removes_the_entry() {
        let mut map = FlagMap::new();
        set_hidden(&mut map, 1, true);
        set_locked(&mut map, 1, true);
        set_hidden(&mut map, 1, false);
        assert!(map.contains_key(&1));
        set_locked(&mut map, 1, false);
        assert!(map.is_empty());
        assert_eq!(encode(&map), "# lunar editor.map.txt (ADR-116)\n");
    }

    #[test]
    fn command_targets_include_parents_and_batch_ids() {
        assert_eq!(
            command_targets(&EditorCommand::SetParent {
                id: 2,
                parent: Some(1),
            }),
            vec![2, 1]
        );
        assert!(command_targets(&EditorCommand::CreateEntity { id: 4, name: None }).is_empty());
        assert!(
            command_targets(&EditorCommand::SavePrefab {
                name: "p".to_owned(),
                entities: Vec::new(),
            })
            .is_empty()
        );
    }
}
