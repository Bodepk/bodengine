# ADR-134: Read-model v2 aditivo para colisionadores, malla y lookup por id (H60)

- Estado: Aceptada
- Fecha: 2026-12-10
- Relacionada: [ADR-133](ADR-133-fase-15-paridad-consulta-escena-v2-sin-gpu.md) (Fase 15), [ADR-130](ADR-130-read-model-escena-v2-cpp.md) (read-model v2), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

`EntityInfoV2` (H57) expone flags de presencia (`has_collider2d/3d`) y conteo de componentes, pero no los datos de colisionadores ni de mallas. Además la consulta es solo por índice; C++ no puede resolver un id de entidad a índice sin recorrer manualmente, y `EntityInfoV2` no tiene campo `valid` (no puede añadirse sin riesgo ABI).

## Decisión

- Se añaden símbolos C++ **aditivos** y PODs nuevos (sin tocar structs/firmas existentes):
  - `scene_entity_exists(index: u32) -> bool`: `true` si el índice existe en la escena cargada.
  - `scene_entity_index_by_id(id: u64) -> u32`: índice de la entidad con ese id, o `u32::MAX` (`0xFFFFFFFF`) si no existe/no hay escena.
  - `scene_entity_collider2d(index: u32) -> Collider2DInfoCpp`: primer componente `Collider2D` de la entidad.
  - `scene_entity_collider3d(index: u32) -> Collider3DInfoCpp`: primer componente `Collider3D`.
  - `scene_entity_mesh(index: u32) -> MeshInfoCpp`: primer componente `Mesh`.
- PODs (todos con `Default`, `valid=false` cuando falta):
  - `Collider2DInfoCpp { valid, body_kind(u8: 0=none/invalid,1=dynamic,2=fixed,3=sensor), shape_kind(u8: 0=none,1=ball,2=cuboid), radius, half_x, half_y }`.
  - `Collider3DInfoCpp { valid, body_kind, shape_kind(u8: 0=none,1=ball,2=cuboid,3=capsule), radius, half_height, half_x, half_y, half_z }`.
  - `MeshInfoCpp { valid, asset: String, has_primitive: bool, primitive: u32 }`.
- Los mapeos de `body_kind`/`shape_kind` son consistentes con `EntityInfo`/bridge existente.
- Accesos de solo lectura, sin mutación, sin exponer tipos internos. Índice fuera de rango / componente ausente => POD por defecto (`valid=false`).
- No se cambia `EntityInfo`, `EntityInfoV2` ni ninguna firma existente. Sin esquema nuevo, sin GPU.

## Consecuencias

- C++ puede consultar colisionadores/mallas y resolver ids a índices de forma determinista y headless.
- La API sigue aditiva y compatible con ABI 0.2.0.
- Se mantiene la convención “primer componente del tipo” usada por H57.
- Fuera de alcance: múltiples componentes del mismo tipo, mutación, física runtime.
