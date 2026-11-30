# ADR-078: Fase 7 del editor — fiabilidad y trazabilidad del replay

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md) (Fase 6), [ADR-077](ADR-077-persistencia-ruta-replay.md) (cierre de la Fase 6)

## Contexto

La Fase 6 dejó el ciclo del Play completo: grabar, exportar, validar, reproducir, detener, cambiar de escena y recordar la ruta elegida ([ADR-072](ADR-072-fase-6-cierre-ciclo-play.md), [ADR-077](ADR-077-persistencia-ruta-replay.md)). Quedan cuatro asimetrías de fiabilidad: la exportación solo escribe junto a la escena activa, el codec tolera ficheros sin cabecera ni hash, no hay límite de frames al cargar y el resultado de la comparación de huellas solo aparece como mensaje efímero en el canal de estado.

## Decisión

- Se define la **Fase 7 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:
  - **E68**: `preview export [ruta]` con destino explícito y nombre único (ADR-079).
  - **E69**: cabecera y hash obligatorios en el codec de replay (ADR-080).
  - **E70**: límite de frames al parsear y al reproducir (ADR-081).
  - **E71**: estado de verificación persistente en la sesión y en el HUD (ADR-082).
  - **E72**: cierre documental de la fase (ADR-083).
- Se mantienen las restricciones de las fases anteriores: sin GPU, hilos, dependencias nuevas en `editor_ui`, ABI C++ `0.2.0`, esquema v2 ni enlace con `lunar_bridge`. Las mutaciones de escena siguen pasando por `EditorDocument::apply`/`EditorApp::apply`.
- El formato textual `<escena>.preview.txt` y los siete campos de `ReplayFrameCpp` no cambian; los ficheros generados por E60 siguen siendo válidos.
- Ningún replay se sobrescribe: los nombres explícitos o derivados reciben un sufijo `-N` cuando el destino ya existe.
- `H25` se marca completada solo cuando E68–E72 estén cerrados y verificados.

## Consecuencias

- El ciclo de replay queda acotado contra ficheros malformados o desmesurados sin afectar a la escena ni al historial.
- El resultado de la verificación deja de depender de leer el canal de estado antes de que se desplace.
- Cada hito conserva los gates de árbol, la auditoría ABI y la GUI headless de 5 segundos como red de seguridad.
