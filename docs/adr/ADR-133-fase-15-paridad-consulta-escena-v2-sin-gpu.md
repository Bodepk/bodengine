# ADR-133: Fase 15 - paridad de consulta de escena v2 sin GPU

- Estado: Aceptada
- Fecha: 2026-12-10
- Relacionada: [ADR-132](ADR-132-cierre-fase-14.md) (cierre Fase 14), [ADR-127](ADR-127-fase-14-runtime-datos-sin-gpu.md) (Fase 14), [ADR-130](ADR-130-read-model-escena-v2-cpp.md) (read-model v2), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

La Fase 14 cerró la paridad mínima de datos 2D headless: muestreo de animación (H55), instanciación de prefabs (H56), read-model v2 base (H57) y smoke C++ (H58). El read-model C++ sigue incompleto para consumidores reales: no expone colisionadores 2D/3D ni mallas, no hay lookup por id de entidad (solo por índice), no hay forma de consultar existencia sin ambigüedad (`EntityInfoV2` no tiene `valid` y no puede cambiarse sin riesgo ABI), y no hay transform mundial calculado para jerarquías.

No hay GPU disponible. El trabajo debe seguir siendo determinista, headless y testeable sin ventana/surface/device/render.

## Decisión

Se define la **Fase 15** como hitos incrementales de paridad de consulta de escena v2 sin GPU:

- **H60 (ADR-134)**: completar read-model v2 aditivo en bridge para `Collider2D`, `Collider3D` y `Mesh`, más lookup por id y consulta de existencia. Solo PODs/símbolos nuevos; sin tocar structs/firmas existentes.
- **H61 (ADR-135)**: transform mundial determinista en CPU (`lunar_scenes`) y exposición aditiva en bridge, componiendo TRS local siguiendo la jerarquía padre→hijo.
- **H62 (ADR-136)**: extensión del smoke C++ headless para cubrir H60/H61 y cierre documental de la fase.

Restricciones:

- **Sin GPU**: no ventanas, surfaces, devices, adapters ni renders reales; no ejecutar ejemplos gráficos.
- ABI C++ `0.2.0` intacta: no se modifican structs, firmas ni símbolos existentes; solo adiciones.
- No se cambia `EntityInfo` ni `EntityInfoV2` (ya expuestos); las nuevas capacidades usan PODs/funciones nuevas.
- `editor_ui` no enlaza `lunar_bridge`/`lunar_render`/GPU/hilos.
- Lógica pura/determinista en crates testeables; tests sin GPU.
- No se cambia el esquema v2 ni sidecars.
- Cada hito requiere ADR previa, commit Conventional Commits atómico y verificación reproducible (`fmt`, `clippy -D warnings`, `test --workspace`, `check -p lunar --all-features`).

Fuera de alcance:

- Render GPU, materiales/luces/texturas en runtime GPU, ejemplos con ventana.
- Mutación de componentes desde C++ (más allá de lo ya existente).
- Cambios de ABI/semver C++ o bump de versión.
- Física runtime nueva; solo consulta de datos de escena.

## Consecuencias

- C++ podrá inspeccionar escenas v2 completas (incl. colisionadores/mallas/jerarquía) en modo headless.
- La API crece de forma aditiva y compatible.
- La base queda lista para lógica de juego/headless tests sin bloquearse por GPU.
- La Fase 17 (GPU) sigue diferida.
