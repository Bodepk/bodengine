# ADR-127: Fase 14 del editor/runtime - paridad de datos 2D sin GPU

- Estado: Aceptada
- Fecha: 2026-12-09
- Relacionada: [ADR-126](ADR-126-cierre-fase-13.md) (cierre de la Fase 13), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-035](ADR-035-prefabs-editor.md) (prefabs), [ADR-060](ADR-060-timeline-editable.md) (timeline), [ADR-065](ADR-065-preview-contrato-bridge.md) (preview/contrato bridge), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

Las Fases 1–13 cerraron el motor base, la bridge C++ y un editor maduro. El editor ya autoriza datos ricos de escena v2 (sprites con `SpriteMeta`, `AnimationClip`, prefabs) y el runtime C++/Rust ya puede cargar escenas, física, audio y órdenes de dibujo; pero falta paridad de *evaluación de datos* en runtime: la animación de sprites solo se reproduce en la timeline/editor como vista previa, y la instanciación/consulta de prefabs y componentes v2 no tiene una API de runtime C++ cómoda y headless.

Además, el desarrollo actual se hace **sin GPU disponible**. Por tanto no se puede validar ni extender el pase GPU, ni ejecutar ejemplos con ventana/surface/device real. El trabajo debe centrarse en lógica determinista, testeable sin GPU, y en APIs C++ aditivas que no rompan la ABI `0.2.0`.

## Decisión

Se define la **Fase 14** como hitos incrementales de paridad de datos 2D sin GPU:

- **H55 (ADR-128)**: evaluación determinista de animación de sprites en CPU (lógica pura en `lunar_scenes`) y exposición aditiva por C++ en `lunar_bridge`, sin render.
- **H56**: instanciación de prefabs desde la bridge/escena cargada en runtime, con remapeo de ids y errores claros, sin tocar archivos salvo guardado explícito.
- **H57**: consulta/read-model aditivo de escena v2 desde C++ (entidades y componentes clave como POD/handles), sin exponer tipos internos.
- **H58**: smoke C++ headless (`--headless`) que cargue escena v2, instancie prefab y avance animación N ticks verificando resultado determinista.
- **H59**: cierre documental de la fase.

Restricciones de la fase:

- **Sin GPU**: no abrir ventanas, surfaces, devices ni adapters; no ejecutar renders reales; no añadir dependencias ni rutas que requieran GPU en tests/CI local.
- La ABI C++ `0.2.0`, el header existente, los POD y símbolos existentes no cambian; solo se añaden símbolos nuevos cuando haga falta.
- `editor_ui` no enlaza `lunar_bridge`/`lunar_render` y no gana GPU/hilos/dependencias.
- La lógica nueva vive en crates testeables sin GPU; los tests son deterministas (paso fijo/ticks/ns explícitos).
- No se cambia el esquema v2 ni el formato de sidecars. La migración v1 existente sigue siendo explícita.
- Cada hito requiere ADR previa, commit Conventional Commits atómico y verificación reproducible (`fmt`, `clippy -D warnings`, `test --workspace`, `check -p lunar --all-features`).

Fuera de alcance en Fase 14:

- Render GPU nuevo (materiales/luces/entorno/texturas en runtime GPU), ejemplos con ventana, o validación visual.
- Dibujo runtime de `ui.map.txt`.
- Cambios de ABI/semver C++ o bump de versión.
- Shader graph, PBR GPU, editor de curvas de animación o dependencias nuevas.

## Consecuencias

- El runtime gana paridad de datos 2D útil para juegos C++ y tests headless, sin depender de GPU.
- La evaluación de animación queda definida como lógica pura y reutilizable, evitando duplicar semántica entre editor y runtime.
- La Fase 17 (trabajo GPU) queda explícitamente aplazada hasta disponer de GPU, con esta fase como base de datos/lógica.
- El riesgo se mantiene bajo: APIs aditivas, formatos estables y pruebas deterministas sin dispositivo.
