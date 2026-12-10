# ADR-135: Transform mundial determinista de escena v2 en CPU (H61)

- Estado: Aceptada
- Fecha: 2026-12-10
- Relacionada: [ADR-133](ADR-133-fase-15-paridad-consulta-escena-v2-sin-gpu.md) (Fase 15), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

Las entidades de escena v2 almacenan `Transform` local (`translation`, `rotation` quaternion xyzw, `scale`) y un `parent` opcional. El runtime/bridge C++ puede consultar la transform local (H57) pero no la transform mundial resultante de la jerarquía. Para lógica headless (gameplay, colocación, culling lógico, tests) se necesita una composición determinista en CPU.

No hay GPU disponible; la solución debe ser pura y testeable sin render.

## Decisión

- Se añade en `lunar_scenes` (lógica pura, sin GPU/deps nuevas) una API determinista:
  - `Scene::world_transform(&self, id: u64) -> Option<Transform>`: devuelve la transform mundial de la entidad.
- Semántica de composición (TRS local, padre→hijo):
  - `world_scale = parent_world_scale * local_scale` (componente a componente)
  - `world_rotation = normalize(parent_world_rotation * local_rotation)` (cuaternión Hamilton, xyzw; se normaliza para estabilidad numérica)
  - `world_translation = parent_world_translation + parent_world_rotation.rotate(parent_world_scale * local_translation)`
  - Para una raíz, la transform mundial es la local.
- Robustez:
  - id inexistente => `None`
  - padre ausente/ciclo detectado durante el recorrido => `None` (no panic). Las escenas válidas no contienen ciclos/padres ausentes (`Scene::validate()` lo garantiza), pero la consulta es defensiva.
  - componentes no finitos no se normalizan de forma especial; se componen aritméticamente (resultado puede no ser finito) — la validez de datos sigue siendo responsabilidad de la escena/autor.
- Se expone en `lunar_bridge` como API aditiva (sin tocar PODs/firmas existentes):
  - `WorldTransformCpp { valid: bool, tx,ty,tz,qx,qy,qz,qw,sx,sy,sz: f32 }`
  - `scene_entity_world_transform(index: u32) -> WorldTransformCpp` (por índice; usa la entidad en ese índice).
- No se cambia el esquema v2, ni `Transform`, ni símbolos existentes.

## Consecuencias

- C++ puede obtener la pose mundial headless sin reimplementar composición.
- La composición es determinista y testeable en CPU.
- Se evita dependencia nueva (matemática mínima local en `lunar_scenes`).
- Fuera de alcance: matrices 4x4 en API, shear, transform inversa, mutación, física.
