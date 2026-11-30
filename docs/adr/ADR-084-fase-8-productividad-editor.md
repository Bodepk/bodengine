# ADR-084: Fase 8 del editor — productividad y trazabilidad

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-083](ADR-083-cierre-fase-7.md) (cierre de la Fase 7), [ADR-058](ADR-058-cierre-informe-tecnico.md) (deuda técnica diferida)

## Contexto

Con la Fase 7 cerrada, el ciclo del Play y su replay son fiables y trazables ([ADR-083](ADR-083-cierre-fase-7.md)). Queda una deuda deliberada de ADR-058: la partición de `app.rs`, que el usuario pidió diferir y que se retomará en otro momento. Mientras tanto conviene avanzar en productividad del editor sin tocar esa zona de alto riesgo.

## Decisión

- Se define la **Fase 8 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:
  - **E73**: filtro de búsqueda en la jerarquía (ADR-085).
  - **E74**: selección de entidades desde la consola (ADR-086).
  - **E75**: contadores de incidencias por categoría en el informe de validación (ADR-087).
  - **E76**: exportación del informe de validación a texto con nombre único (ADR-088).
  - **E77**: cierre documental de la fase (ADR-089).
- Se mantienen las restricciones de las fases anteriores: sin GPU, hilos, dependencias nuevas en `editor_ui`, ABI C++ `0.2.0`, esquema v2 ni enlace con `lunar_bridge`. La mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply`.
- El filtro de jerarquía y los contadores son estado de sesión: no se persisten en `settings.txt`.
- La partición de `app.rs` queda **expulsada de esta fase** y se recuerda para una decisión posterior.
- `H26` se marca completada solo cuando E73–E77 estén cerrados y verificados.

## Consecuencias

- La jerarquía y la validación ganan herramientas de uso diario sin cambiar el documento ni la ABI.
- El informe de validación puede conservarse como artefacto de diagnóstico junto a la escena, con la misma política de no sobrescritura que el replay.
- Cada hito conserva los gates de árbol, la auditoría ABI y la GUI headless de 5 segundos como red de seguridad.
