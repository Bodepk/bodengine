# ADR-129: Instanciación de prefabs en runtime/bridge (H56)

- Estado: Aceptada
- Fecha: 2026-12-09
- Relacionada: [ADR-127](ADR-127-fase-14-runtime-datos-sin-gpu.md) (Fase 14), [ADR-035](ADR-035-prefabs-editor.md) (prefabs), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-015](ADR-015-editor.md) (editor headless), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

`Scene::instantiate_prefab(name, next_id)` ya existe en `lunar_scenes`: valida el prefab por nombre y devuelve entidades con ids remapeados de forma contigua, preservando jerarquía interna. Sin embargo, la bridge C++ no expone una forma de instanciar un prefab dentro de la escena cargada en runtime. Los juegos C++ solo pueden cargar/guardar escenas y editar entidades una por una.

H56 necesita exponer esta capacidad sin GPU, sin cambiar el esquema v2 ni la ABI existente.

## Decisión

- Se añade una API C++ **aditiva** en `lunar_bridge`: `scene_instantiate_prefab(name, next_id) -> u32`.
- La operación usa `Scene::instantiate_prefab` para obtener las entidades remapeadas y luego aplica `EditorCommand::PasteEntities` sobre el `EditorDocument` cargado.
- Semántica:
  - si no hay escena/documento cargado, el prefab no existe, o algún id colisiona, devuelve `0` y no muta el documento;
  - en caso de éxito devuelve el número de entidades insertadas (> 0), muta el documento en memoria, marca la escena como sucia y registra un paso de undo/redo (comportamiento de `PasteEntities`);
  - no escribe archivos; el guardado sigue siendo explícito (`save_scene`/`save_scene_current`);
  - los ids se remapean de forma contigua desde `next_id`, como ya define `Scene::instantiate_prefab`.
- No se añade un comando nuevo al editor: se reutiliza `PasteEntities`, que ya es atómico y validado.
- No se expone mutación fuera de `EditorDocument`; toda mutación pasa por `apply()`.

## Consecuencias

- Los juegos C++ pueden instanciar prefabs de escenas v2 en runtime/headless con una llamada simple.
- La operación es deshacible/guardable igual que otras ediciones de documento.
- No cambia la ABI 0.2.0 existente ni el esquema v2.
- El conteo devuelto permite al caller avanzar su asignador de ids (`next_id += count`).
- Fuera de alcance: instanciación con posicionamiento/override automático, resolución de GUIDs de assets, o instanciación fuera de un documento cargado.
