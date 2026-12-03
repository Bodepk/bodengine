//! Lógica pura de prefabs del editor (E15, ADR-035).
//!
//! El formato vive en `lunar_scenes`; aquí solo se calculan las entidades que
//! se van a insertar. Ninguna función muta la escena: las mutaciones pasan por
//! `EditorDocument::apply` a través de `EditorApp`.

use lunar_editor::PrefabReplacement;
use lunar_scenes::{Component, Scene, SceneEntity, Transform};

use crate::helpers::next_entity_id;

/// Número máximo de copias que la GUI permite instanciar de una vez.
pub(crate) const MAX_INSTANCE_COUNT: usize = 10;
/// Separación en X entre instancias consecutivas, en unidades de mundo.
pub(crate) const INSTANCE_SPACING: f32 = 2.0;

/// Acota el contador del menú «+ Crear» al rango permitido.
#[must_use]
pub(crate) fn clamp_instance_count(value: usize) -> usize {
    value.clamp(1, MAX_INSTANCE_COUNT)
}

/// Nombres de las plantillas, en el orden en que se guardaron en la escena.
#[must_use]
pub(crate) fn prefab_names(scene: &Scene) -> Vec<String> {
    scene
        .prefabs
        .iter()
        .map(|prefab| prefab.name.clone())
        .collect()
}

/// Número de entidades que contiene una plantilla.
#[must_use]
pub(crate) fn prefab_entity_count(scene: &Scene, name: &str) -> usize {
    scene
        .prefabs
        .iter()
        .find(|prefab| prefab.name == name)
        .map_or(0, |prefab| prefab.entities.len())
}

/// Cuenta los `PrefabRef` que apuntan a una plantilla, incluidas las de otras
/// plantillas, para poder avisar al borrarla.
#[must_use]
pub(crate) fn count_prefab_refs(scene: &Scene, name: &str) -> usize {
    scene
        .entities
        .iter()
        .chain(
            scene
                .prefabs
                .iter()
                .flat_map(|prefab| prefab.entities.iter()),
        )
        .map(|entity| {
            entity
                .components
                .iter()
                .filter(|component| matches!(component, Component::PrefabRef { name: found } if found == name))
                .count()
        })
        .sum()
}

/// Instancias listas para insertar con `PasteEntities`.
///
/// Reutiliza `Scene::instantiate_prefab` para remapear ids y jerarquía. Cada
/// instancia se desplaza en X para que no se solapen y sus raíces reciben un
/// `PrefabRef` de procedencia si todavía no tenían uno.
#[must_use]
pub(crate) fn instantiate(scene: &Scene, name: &str, count: usize) -> Vec<SceneEntity> {
    let mut next = next_entity_id(scene);
    let mut instances = Vec::new();
    for index in 0..clamp_instance_count(count) {
        let Some(mut entities) = scene.instantiate_prefab(name, next) else {
            return Vec::new();
        };
        next = entities
            .iter()
            .map(|entity| entity.id)
            .max()
            .unwrap_or(next)
            .saturating_add(1);
        for entity in &mut entities {
            if entity.parent.is_none() {
                entity.transform.translation[0] += INSTANCE_SPACING * index as f32;
                if !entity
                    .components
                    .iter()
                    .any(|component| matches!(component, Component::PrefabRef { .. }))
                {
                    entity.components.push(Component::PrefabRef {
                        name: name.to_owned(),
                    });
                }
            }
        }
        instances.extend(entities);
    }
    instances
}

/// Cambios que propagan una plantilla a sus instancias (E43, ADR-043).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PrefabChanges {
    pub(crate) transforms: Vec<(u64, Transform)>,
    pub(crate) components: Vec<(u64, usize, Component)>,
    /// Grupos omitidos porque su estructura no coincide con la plantilla.
    pub(crate) skipped: usize,
}

/// Empareja cada instancia de `name` con su plantilla y calcula los cambios.
///
/// Las raíces se detectan por `PrefabRef` y sus descendientes se recorren en
/// orden de jerarquía, sin atravesar otra raíz del mismo prefab. Un grupo con
/// distinto número de entidades se omite: aplicar cambios posicionales a una
/// jerarquía distinta sería silenciosamente incorrecto.
#[must_use]
pub(crate) fn propagate(scene: &Scene, name: &str) -> PrefabChanges {
    let Some(prefab) = scene.prefabs.iter().find(|prefab| prefab.name == name) else {
        return PrefabChanges::default();
    };
    let roots: Vec<u64> = scene
        .entities
        .iter()
        .filter(|entity| {
            entity.components.iter().any(|component| {
                matches!(component, Component::PrefabRef { name: found } if found == name)
            })
        })
        .map(|entity| entity.id)
        .collect();
    let mut changes = PrefabChanges::default();
    for root in &roots {
        let mut group = Vec::new();
        collect_instance(scene, *root, *root, &roots, &mut group);
        if group.len() != prefab.entities.len() {
            changes.skipped += 1;
            continue;
        }
        for (instance, template) in group.iter().zip(prefab.entities.iter()) {
            let Some(entity) = scene.entities.iter().find(|entity| entity.id == *instance) else {
                continue;
            };
            let transform = if *instance == *root {
                // La traslación de la raíz es la colocación de la instancia;
                // los cambios de rotación y escala sí se propagan.
                Transform {
                    translation: entity.transform.translation,
                    rotation: template.transform.rotation,
                    scale: template.transform.scale,
                }
            } else {
                template.transform
            };
            changes.transforms.push((*instance, transform));
            for (index, component) in template.components.iter().enumerate() {
                if index >= entity.components.len()
                    || matches!(component, Component::PrefabRef { .. })
                    || matches!(
                        entity.components.get(index),
                        Some(Component::PrefabRef { .. })
                    )
                {
                    continue;
                }
                changes
                    .components
                    .push((*instance, index, component.clone()));
            }
        }
    }
    changes
}

/// Plan de reconciliación estructural de instancias divergentes (E92, ADR-102).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Reconciliation {
    pub(crate) replacements: Vec<PrefabReplacement>,
    /// Instancias ambiguas que no se pueden sustituir con seguridad.
    pub(crate) skipped: usize,
}

/// Sustituye las instancias cuya jerarquía no coincide con la plantilla.
///
/// Una instancia que ya coincide no se toca. Las raíces anidadas del mismo
/// prefab, los ciclos, los ids repetidos y las plantillas ambiguas se omiten y
/// se cuentan en `skipped`. Las sustituciones usan ids nuevos y conservan solo
/// la traslación de la raíz; el resto sale de la plantilla.
#[must_use]
pub(crate) fn reconcile(scene: &Scene, name: &str) -> Reconciliation {
    let Some(prefab) = scene.prefabs.iter().find(|prefab| prefab.name == name) else {
        return Reconciliation::default();
    };
    let template = prefab.entities.clone();
    let roots: Vec<u64> = scene
        .entities
        .iter()
        .filter(|entity| {
            entity.components.iter().any(|component| {
                matches!(component, Component::PrefabRef { name: found } if found == name)
            })
        })
        .map(|entity| entity.id)
        .collect();
    let mut result = Reconciliation::default();
    if template.is_empty() || roots.is_empty() {
        return result;
    }
    let mut template_ids = std::collections::HashSet::with_capacity(template.len());
    let template_unique = template.iter().all(|entity| template_ids.insert(entity.id));
    let template_roots = template
        .iter()
        .filter(|entity| entity.parent.is_none())
        .count();
    if !template_unique || template_roots != 1 {
        result.skipped = roots.len();
        return result;
    }
    let mut id_counts = std::collections::HashMap::new();
    for entity in &scene.entities {
        *id_counts.entry(entity.id).or_insert(0usize) += 1;
    }

    let mut next = next_entity_id(scene);
    for root in &roots {
        let (group, ambiguous) = reconcile_group(scene, *root, &roots);
        let duplicated = group
            .iter()
            .any(|id| id_counts.get(id).copied().unwrap_or(0) > 1);
        if ambiguous || duplicated {
            result.skipped += 1;
            continue;
        }
        if group_matches_template(scene, &group, &template) {
            continue;
        }
        let Some(mut entities) = scene.instantiate_prefab(name, next) else {
            result.skipped += 1;
            continue;
        };
        next = entities
            .iter()
            .map(|entity| entity.id)
            .max()
            .unwrap_or(next)
            .saturating_add(1);
        let translation = scene
            .entities
            .iter()
            .find(|entity| entity.id == *root)
            .map_or([0.0; 3], |entity| entity.transform.translation);
        let Some(new_root) = entities.iter_mut().find(|entity| entity.parent.is_none()) else {
            result.skipped += 1;
            continue;
        };
        new_root.transform.translation = translation;
        if let Some(slot) = new_root
            .components
            .iter_mut()
            .find(|component| matches!(component, Component::PrefabRef { .. }))
        {
            *slot = Component::PrefabRef {
                name: name.to_owned(),
            };
        } else {
            new_root.components.push(Component::PrefabRef {
                name: name.to_owned(),
            });
        }
        result.replacements.push(PrefabReplacement {
            root: *root,
            entities,
        });
    }
    result
}

fn reconcile_group(scene: &Scene, root: u64, roots: &[u64]) -> (Vec<u64>, bool) {
    fn walk(
        scene: &Scene,
        root: u64,
        id: u64,
        roots: &[u64],
        out: &mut Vec<u64>,
        cycle: &mut bool,
    ) {
        if out.contains(&id) {
            *cycle = true;
            return;
        }
        out.push(id);
        for entity in &scene.entities {
            if entity.parent == Some(id) && entity.id != root && !roots.contains(&entity.id) {
                walk(scene, root, entity.id, roots, out, cycle);
            }
        }
    }

    let mut out = Vec::new();
    let mut cycle = false;
    walk(scene, root, root, roots, &mut out, &mut cycle);
    let nested = scene.entities.iter().any(|entity| {
        entity.id != root
            && roots.contains(&entity.id)
            && entity.parent.is_some_and(|parent| out.contains(&parent))
    });
    (out, cycle || nested)
}

fn group_matches_template(scene: &Scene, group: &[u64], template: &[SceneEntity]) -> bool {
    if group.len() != template.len() {
        return false;
    }
    let index_of: std::collections::HashMap<u64, usize> = group
        .iter()
        .enumerate()
        .map(|(index, id)| (*id, index))
        .collect();
    group.iter().enumerate().all(|(index, id)| {
        let Some(entity) = scene.entities.iter().find(|entity| entity.id == *id) else {
            return false;
        };
        let parent_index = entity
            .parent
            .and_then(|parent| index_of.get(&parent).copied());
        let template_parent = template[index]
            .parent
            .and_then(|parent| template.iter().position(|entity| entity.id == parent));
        parent_index == template_parent
    })
}

/// Copia de la selección, con sus descendientes, lista para sustituir una
/// plantilla. Se limpian los `PrefabRef` para que la plantilla no herede la
/// procedencia de la instancia que se está usando de ejemplo.
#[must_use]
pub(crate) fn template_from_scene(scene: &Scene, ids: &[u64]) -> Vec<SceneEntity> {
    let mut group = Vec::new();
    for id in ids {
        collect_instance(scene, *id, *id, &[], &mut group);
    }
    let mut entities = crate::helpers::selection_entities(scene, &group);
    for entity in &mut entities {
        entity
            .components
            .retain(|component| !matches!(component, Component::PrefabRef { .. }));
    }
    entities
}

fn collect_instance(scene: &Scene, root: u64, id: u64, roots: &[u64], out: &mut Vec<u64>) {
    if out.contains(&id) {
        return;
    }
    out.push(id);
    for entity in &scene.entities {
        if entity.parent == Some(id) && entity.id != root && !roots.contains(&entity.id) {
            collect_instance(scene, root, entity.id, roots, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_scenes::{Prefab, Transform};

    fn scene_with_prefab() -> Scene {
        let mut root = SceneEntity::new(10);
        root.name = Some("Raíz".to_owned());
        let mut child = SceneEntity::new(11);
        child.name = Some("Hijo".to_owned());
        child.parent = Some(10);
        let mut existing = SceneEntity::new(1);
        existing.name = Some("Escena".to_owned());
        let mut scene = Scene::new();
        scene.entities.push(existing);
        scene.prefabs.push(Prefab {
            name: "arbol".to_owned(),
            entities: vec![root, child],
        });
        scene
    }

    #[test]
    fn instance_count_is_clamped() {
        assert_eq!(clamp_instance_count(0), 1);
        assert_eq!(clamp_instance_count(3), 3);
        assert_eq!(clamp_instance_count(99), MAX_INSTANCE_COUNT);
    }

    #[test]
    fn prefab_queries_report_names_sizes_and_references() {
        let mut scene = scene_with_prefab();
        scene.entities[0].components.push(Component::PrefabRef {
            name: "arbol".to_owned(),
        });
        scene.prefabs[0].entities[0]
            .components
            .push(Component::PrefabRef {
                name: "arbol".to_owned(),
            });

        assert_eq!(prefab_names(&scene), vec!["arbol".to_owned()]);
        assert_eq!(prefab_entity_count(&scene, "arbol"), 2);
        assert_eq!(prefab_entity_count(&scene, "otro"), 0);
        assert_eq!(count_prefab_refs(&scene, "arbol"), 2);
        assert_eq!(count_prefab_refs(&scene, "otro"), 0);
    }

    #[test]
    fn instantiating_remaps_ids_and_preserves_the_hierarchy() {
        let scene = scene_with_prefab();
        let entities = instantiate(&scene, "arbol", 1);

        assert_eq!(entities.len(), 2);
        assert_eq!(entities[0].id, 2);
        assert_eq!(entities[1].id, 3);
        assert_eq!(entities[1].parent, Some(2));
        assert_eq!(entities[0].parent, None);
        assert_eq!(
            entities[0].components,
            vec![Component::PrefabRef {
                name: "arbol".to_owned()
            }]
        );
        assert!(entities[1].components.is_empty());
    }

    #[test]
    fn several_instances_get_fresh_ids_and_a_fixed_offset() {
        let scene = scene_with_prefab();
        let entities = instantiate(&scene, "arbol", 2);

        let ids: Vec<u64> = entities.iter().map(|entity| entity.id).collect();
        assert_eq!(ids, vec![2, 3, 4, 5]);
        assert_eq!(entities[0].transform.translation, [0.0, 0.0, 0.0]);
        assert_eq!(
            entities[2].transform.translation,
            [INSTANCE_SPACING, 0.0, 0.0]
        );
        assert_eq!(entities[1].transform, Transform::default());
        assert_eq!(entities[3].transform, Transform::default());
    }

    #[test]
    fn an_unknown_prefab_produces_no_entities() {
        let scene = scene_with_prefab();
        assert!(instantiate(&scene, "inexistente", 2).is_empty());
    }

    #[test]
    fn existing_prefab_refs_are_not_overwritten() {
        let mut scene = scene_with_prefab();
        scene.prefabs[0].entities[0]
            .components
            .push(Component::PrefabRef {
                name: "otro".to_owned(),
            });
        let entities = instantiate(&scene, "arbol", 1);

        assert_eq!(
            entities[0].components,
            vec![Component::PrefabRef {
                name: "otro".to_owned()
            }]
        );
    }

    #[test]
    fn propagation_updates_components_and_descendant_transforms() {
        let mut scene = scene_with_prefab();
        scene.prefabs[0].entities[0].transform.rotation = [0.0, 0.707, 0.0, 0.707];
        scene.prefabs[0].entities[1].transform.translation = [1.0, 2.0, 3.0];
        scene.prefabs[0].entities[1]
            .components
            .push(Component::Audio {
                asset: "sonido.wav".to_owned(),
                volume: 0.5,
                autoplay: false,
            });
        let mut instances = instantiate(&scene, "arbol", 1);
        instances[0].transform.translation = [7.0, 0.0, 0.0];
        instances[1].components.push(Component::Image {
            asset: "viejo.png".to_owned(),
        });
        scene.entities.extend(instances);

        let changes = propagate(&scene, "arbol");

        assert_eq!(changes.skipped, 0);
        let root = changes
            .transforms
            .iter()
            .find(|(id, _)| *id == 2)
            .map(|(_, transform)| *transform)
            .expect("raíz");
        assert_eq!(root.translation, [7.0, 0.0, 0.0]);
        assert_eq!(root.rotation, [0.0, 0.707, 0.0, 0.707]);
        let child = changes
            .transforms
            .iter()
            .find(|(id, _)| *id == 3)
            .map(|(_, transform)| *transform)
            .expect("hijo");
        assert_eq!(child.translation, [1.0, 2.0, 3.0]);
        assert_eq!(
            changes.components,
            vec![(
                3,
                0,
                Component::Audio {
                    asset: "sonido.wav".to_owned(),
                    volume: 0.5,
                    autoplay: false,
                }
            )]
        );
    }

    #[test]
    fn instances_with_a_different_structure_are_skipped() {
        let mut scene = scene_with_prefab();
        let mut instances = instantiate(&scene, "arbol", 1);
        let mut extra = SceneEntity::new(99);
        extra.parent = Some(instances[0].id);
        instances.push(extra);
        scene.entities.extend(instances);

        let changes = propagate(&scene, "arbol");

        assert_eq!(changes.skipped, 1);
        assert!(changes.transforms.is_empty());
        assert!(changes.components.is_empty());
    }

    #[test]
    fn an_unknown_prefab_propagates_nothing() {
        let scene = scene_with_prefab();
        assert_eq!(propagate(&scene, "inexistente"), PrefabChanges::default());
    }

    #[test]
    fn a_template_can_be_rebuilt_from_an_instance() {
        let mut scene = scene_with_prefab();
        let instances = instantiate(&scene, "arbol", 1);
        let root_id = instances[0].id;
        scene.entities.extend(instances);
        let child = scene
            .entities
            .iter_mut()
            .find(|entity| entity.parent == Some(root_id))
            .expect("hijo");
        child.transform.translation = [4.0, 5.0, 6.0];
        child.components.push(Component::Audio {
            asset: "sonido.wav".to_owned(),
            volume: 0.5,
            autoplay: false,
        });

        let template = template_from_scene(&scene, &[root_id]);

        assert_eq!(template.len(), 2);
        assert_eq!(template[0].components, Vec::new());
        assert_eq!(template[1].parent, Some(template[0].id));
        assert_eq!(template[1].transform.translation, [4.0, 5.0, 6.0]);
        assert_eq!(
            template[1].components,
            vec![Component::Audio {
                asset: "sonido.wav".to_owned(),
                volume: 0.5,
                autoplay: false,
            }]
        );
    }

    #[test]
    fn reconciling_replaces_only_divergent_instances_and_keeps_root_translation() {
        let mut scene = scene_with_prefab();
        let mut instances = instantiate(&scene, "arbol", 2);
        let first_root = instances[0].id;
        let second_root = instances[2].id;
        instances[0].transform.translation = [9.0, 0.0, 0.0];
        let mut extra = SceneEntity::new(99);
        extra.parent = Some(first_root);
        instances.push(extra);
        scene.entities.extend(instances);

        let plan = reconcile(&scene, "arbol");

        assert_eq!(plan.skipped, 0);
        assert_eq!(plan.replacements.len(), 1);
        let replacement = &plan.replacements[0];
        assert_eq!(replacement.root, first_root);
        assert_eq!(replacement.entities.len(), 2);
        let new_root = replacement
            .entities
            .iter()
            .find(|entity| entity.parent.is_none())
            .expect("raíz nueva");
        assert_eq!(new_root.transform.translation, [9.0, 0.0, 0.0]);
        assert!(new_root.components.iter().any(|component| {
            matches!(component, Component::PrefabRef { name } if name == "arbol")
        }));
        assert!(
            replacement
                .entities
                .iter()
                .all(|entity| entity.id > second_root)
        );
    }

    #[test]
    fn a_consistent_prefab_needs_no_reconciliation() {
        let mut scene = scene_with_prefab();
        let instances = instantiate(&scene, "arbol", 2);
        scene.entities.extend(instances);

        assert_eq!(reconcile(&scene, "arbol"), Reconciliation::default());
        assert_eq!(reconcile(&scene, "inexistente"), Reconciliation::default());
    }

    #[test]
    fn nested_roots_of_the_same_prefab_are_counted_as_ambiguous() {
        let mut scene = scene_with_prefab();
        let mut instances = instantiate(&scene, "arbol", 1);
        let outer_root = instances[0].id;
        let mut nested = SceneEntity::new(50);
        nested.parent = Some(outer_root);
        nested.components.push(Component::PrefabRef {
            name: "arbol".to_owned(),
        });
        instances.push(nested);
        scene.entities.extend(instances);

        let plan = reconcile(&scene, "arbol");

        assert!(plan.skipped >= 1);
        assert!(
            plan.replacements
                .iter()
                .all(|replacement| replacement.root != outer_root)
        );
    }
}
