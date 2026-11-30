# ADR-072: Fase 6 del editor — cierre del ciclo del Play

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5), [ADR-071](ADR-071-comandos-preview-y-validacion.md) (cierre de la Fase 5)

## Contexto

La Fase 5 dejó un contrato de Play observable: grabación, HUD, exportación, importación, reproducción, comandos de consola y validación ([ADR-066](ADR-066-fase-5-conexion-observacional.md), [ADR-071](ADR-071-comandos-preview-y-validacion.md)). Quedan pequeñas asimetrías: la exportación solo se acciona desde un botón, la sesión no se descarta explícitamente al cambiar de escena, no hay atajos para el ciclo de replay y la ruta elegida no se recuerda entre sesiones.

## Decisión

- Se define la **Fase 6 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:
  - **E63**: `preview export` en la consola y `EditorApp::export_preview_replay()` como único acceso a la exportación (ADR-073).
  - **E64**: descarte explícito de la sesión, la huella, las incidencias `Preview` y la ruta de replay al crear, abrir o cargar otra escena (ADR-074).
  - **E65**: atajos con modificadores para exportar, reproducir y validar el replay, sin ventanas nuevas (ADR-075).
  - **E66**: soltar un `.preview.txt` desde el sistema de archivos sobre el editor carga y reproduce el replay (ADR-076).
  - **E67**: persistencia de la última ruta de replay en `settings.txt` con valor ausente o inválido que cae al derivado de la escena, y cierre documental de la fase (ADR-077).
- Se mantienen las restricciones de las fases anteriores: sin GPU, hilos, dependencias nuevas en `editor_ui`, ABI C++ `0.2.0`, esquema v2 ni enlace con `lunar_bridge`. Las mutaciones de escena siguen pasando por `EditorDocument::apply`/`EditorApp::apply`.
- Los ficheros `.preview.txt` siguen siendo artefactos de diagnóstico con nombre único: nunca se sobrescriben y nunca entran en el documento ni en su historial.
- `H24` se marca completada solo cuando E63–E67 estén cerrados y verificados.

## Consecuencias

- El ciclo «grabar → exportar → validar → reproducir → detener → cambiar de escena» queda cubierto desde botones, consola y atajos.
- La sesión de Play no puede filtrarse entre escenas distintas ni arrastrar una huella de una escena a otra.
- Cada hito conserva los gates de árbol, la auditoría ABI y la GUI headless de 5 segundos como red de seguridad.
