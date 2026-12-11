# ADR-136: Smoke C++ headless de consulta v2 (colliders/mesh/lookup/world transform) y cierre Fase 15 (H62)

- Estado: Aceptada
- Fecha: 2026-12-10
- Relacionada: [ADR-133](ADR-133-fase-15-paridad-consulta-escena-v2-sin-gpu.md) (Fase 15), [ADR-134](ADR-134-read-model-v2-colliders-mesh-lookup.md) (H60), [ADR-135](ADR-135-world-transform-escena-v2-cpu.md) (H61), [ADR-131](ADR-131-smoke-cpp-headless-escena-v2.md) (smoke H58), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

H60/H61 añadieron consulta headless v2 en bridge (colliders 2D/3D, mesh, lookup por id) y world transform determinista en CPU. Falta una verificación de integración C++ que cubra estas APIs y el cierre documental de la Fase 15. No hay GPU disponible.

## Decisión

- Se extiende `examples/cpp_smoke` (fixture `smoke_v2.scene.json` + `main.cpp`) para verificar sin GPU:
  - `scene_entity_exists` / `scene_entity_index_by_id` (incluye sentinela `u32::MAX`);
  - read-model de `Collider2D`, `Collider3D` y `Mesh`;
  - `scene_entity_world_transform` con composición padre→hijo determinista (valores esperados);
  - casos inválidos devuelven structs `valid=false` / sentinela.
- El smoke sigue siendo headless: no abre ventana, surface ni device, no ejecuta render real.
- No se cambia ABI C++ `0.2.0`, esquema v2, PODs/firmas existentes ni dependencias.
- H62 cierra la Fase 15 (H60-H62) con verificación reproducible: fmt/clippy/test/check workspace y compilación+ejecución del smoke C++ headless.

## Consecuencias

- El consumo C++ headless de la escena v2 queda cubierto end-to-end para la paridad de consulta.
- La validación GPU/visual sigue diferida a Fase 17.
