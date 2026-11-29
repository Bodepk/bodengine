# ADR-056: Recursos ECS y tiempo para sistemas del motor

- Estado: Aceptada
- Fecha: 2026-11-28
- Relacionada: ADR-002 (fachada ECS), ADR-005 (paso fijo), ADR-054 (contrato de flancos)

## Contexto

El informe técnico externo (H-04) señala que `lunar_ecs` reexporta `Res`/`ResMut`, pero su `World` solo expone entidades: no hay `insert_resource`, `resource` ni `resource_mut`. `InputState` vive como campo de `Engine`, fuera del `World`, y no existe un recurso de tiempo. Por tanto los sistemas añadidos a `Engine.schedule` no pueden leer entrada ni `dt`, y ningún ejemplo demuestra el uso del ECS.

## Decisión

- `lunar_ecs::World` gana `insert_resource`, `get_resource` y `get_resource_mut`, con acceso `Option` en lugar de panic si el recurso falta, y reexporta `Resource`.
- `InputState` pasa a ser **único recurso** del `World`, insertado en `Engine::new`. `Engine::input()` e `input_mut()` delegan en él, así que no hay dos copias que puedan divergir. `input_mut()` devuelve `Mut<'_, InputState>` (reexportado por `lunar_ecs`), por lo que quien guarde el resultado debe declararlo `mut`. La limpieza de flancos sigue ocurriendo tras el primer substep (ADR-054).
- Nuevo recurso `lunar_core::Time` con `delta = FIXED_DT`, `elapsed` acumulado **simulado**, `substep` (índice dentro del frame) y `alpha` de interpolación. Se actualiza antes de cada `schedule.run`, de modo que todos los sistemas del frame ven el mismo valor.
- `examples/minimal_game` registra un sistema que lee `Res<InputState>` y `Res<Time>` y acumula el tiempo simulado y las pulsaciones en un componente, con test headless en el propio ejemplo.
- No se añaden dependencias, no se tocan los POD de `lunar_bridge` ni el esquema v2, y la ABI sigue siendo `ExactVersion 0.2.0`.

## Consecuencias

- Los sistemas ECS pueden reaccionar a pulsaciones y al paso fijo sin acceder a la plataforma ni a `Engine`.
- `Engine::input()` deja de ser `const` porque consulta el `World`; las firmas de `press`/`release` de la bridge no cambian.
- `Time::elapsed` es tiempo de simulación, no reloj de pared: es determinista bajo el reloj inyectado y apto para replay. `reset_timing()` también reinicia el recurso.
- No se añade ninguna dependencia nueva al workspace: `lunar_core` y `minimal_game` declaran `bevy_ecs` como dependencia directa para los derives de `Resource`/`Component`, ya presente en el grafo a través de `lunar_ecs`.
- El código que guardaba un `InputState` propio debe usar `get_resource` o los accesores de `Engine`.
