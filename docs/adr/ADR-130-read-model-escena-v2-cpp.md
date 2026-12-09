# ADR-130: Read-model de escena v2 desde C++ (H57)

- Estado: Aceptada
- Fecha: 2026-12-09
- Relacionada: [ADR-127](ADR-127-fase-14-runtime-datos-sin-gpu.md) (Fase 14), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-004](ADR-004-ffi.md) (frontera C++), [ADR-026](ADR-026-cpp-scene-documents.md) (documentos de escena)

## Contexto

La bridge C++ expone `entity_count()` y `entity(index)` con un `EntityInfo` POD mínimo (id, nombre, XY, escala XY, asset de imagen, collider 2D). Esto no cubre la escena v2: faltan Z/rotación/escala Z, componentes sprite/audio/prefab/mesh/collider3D, nombre de escena y prefabs. Los juegos C++ necesitan consultar estos datos en runtime/headless sin depender de tipos internos de Rust.

La ABI C++ `0.2.0` no debe romperse: no se modifican structs ni firmas existentes.

## Decisión

- Se añaden símbolos C++ **aditivos** y PODs nuevos (sin tocar `EntityInfo` ni firmas existentes):
  - `scene_name() -> String`
  - `scene_prefab_count() -> u32`, `scene_prefab_name(index) -> String`
  - `scene_entity_info(index) -> EntityInfoV2` con transform completa (`tx,ty,tz,qx,qy,qz,qw,sx,sy,sz`), nombre, id y conteos/tipos de componentes presentes.
  - `scene_entity_sprite(index) -> SpriteInfoCpp` (primer componente sprite: asset, frame_size, columns, rows, fps, looping, animation_count).
  - `scene_entity_sprite_clip(index, clip_index) -> AnimationClipInfoCpp` (nombre, fps, looping, frame_count).
  - `scene_entity_audio(index) -> AudioInfoCpp` (asset, volume, autoplay, valid).
  - `scene_entity_prefab_ref(index) -> String` (nombre o vacío).
- Todos los accesos son de solo lectura, no mutan el documento y devuelven valores por defecto cuando el índice/entidad/componente no existe.
- No se exponen tipos internos (`Scene`, `Component`, `bevy_ecs`, `Rapier`); solo PODs/Strings/primitivos.
- No se cambia el esquema v2 ni se añade GPU.

## Consecuencias

- C++ puede inspeccionar escenas v2 cargadas para lógica runtime/headless.
- La superficie crece pero es aditiva y segura (defaults en ausencia).
- Consultas por índice mantienen el modelo existente; la búsqueda por id queda para un hito futuro si hace falta.
- Fuera de alcance: mutación por componentes, iteración de todos los componentes heterogéneos, o acceso a mallas/materiales GPU.
