# ADR-115: Fase 12 del editor - productividad y recuperación

- Estado: Aceptada
- Fecha: 2026-12-04
- Relacionada: [ADR-114](ADR-114-cierre-fase-11.md) (cierre de la Fase 11), [ADR-019](ADR-019-editor-ui.md) (editor GUI), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt`), [ADR-008](ADR-008-scenes.md) (formato de escenas)

## Contexto

La Fase 11 cerró el pulido de consola, timeline, encuadre 3D y detección de cambios externos. Siguen apareciendo fricciones de uso diario que no dependen del render: no se puede ocultar una entidad que estorba en el viewport, no hay manera de proteger una entidad frente a ediciones accidentales, la selección múltiple no se puede alinear ni distribuir, no existe recuperación tras un cierre inesperado y las referencias rotas de assets solo se informan sin herramientas para repararlas.

La ausencia de GPU no bloquea ninguna de estas mejoras: toda la lógica es de datos, estado del editor y `egui`. El esquema v2, la ABI C++ `0.2.0` y las dependencias aprobadas deben permanecer intactos.

## Decisión

Se define la **Fase 12 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:

- **E103 / H45**: ocultar y bloquear entidades desde la jerarquía (ADR-116).
- **E104 / H46**: alinear y distribuir la selección, con snap configurable (ADR-117, por redactar).
- **E105 / H47**: autoguardado y recuperación tras cierre inesperado (ADR-118, por redactar).
- **E106 / H48**: reparación de dependencias de assets y GUIDs (ADR-119, por redactar). Se descarta incluir prefabs anidados en esta fase porque exigiría ampliar el esquema v2.
- **E107 / H49**: cierre documental de la fase (ADR-120, por redactar).

Se mantienen las restricciones de las fases anteriores:

- `editor_ui` no gana GPU, hilos, ABI nueva ni dependencias; sigue sin enlazar `lunar_bridge` ni `lunar_render`.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2, los POD y las features de los gates de árbol no cambian.
- Toda mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply` y conserva undo/redo. El estado puramente editorial (por ejemplo, visibilidad o bloqueo) vive en sidecars del editor y no altera la escena ni marca el documento como sucio.
- Los sidecars nuevos son editor-owned, se escriben solo al guardar y no sobrescriben `scene.json`, los `.meta`, `guid_index.txt`, `environment.txt`, `lights.map.txt`, `materials.map.txt`, `scripts.map.txt` ni `ui.map.txt`.
- El aviso de cambios externos de E101 y la huella de E98 siguen vigentes: cualquier escritura nueva debe ser explícita y verificable.
- La verificación de cada hito incluye formato, clippy, tests de `lunar_editor`/`lunar_editor_ui`, los 13 gates de árbol, `cargo test --workspace` con fixture/restauración, enlaces ADR, auditoría ABI, build de `lunar_editor_ui` y auditoría headless de 5 segundos, además de la comprobación de los hashes de las escenas del usuario.

## Consecuencias

- El editor gana control sobre la escena abierta sin tocar el formato ni el motor.
- Cada hito se revisa y se revierte por separado y deja tests puros y una verificación reproducible.
- `H45` a `H49` se marcan completadas solo al cerrar E107 con la verificación completa y el árbol limpio salvo los archivos del usuario.
