# ADR-121: Fase 13 del editor - cierre de assets y edición visual de UI

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-120](ADR-120-cierre-fase-12.md) (cierre de la Fase 12), [ADR-119](ADR-119-reparacion-dependencias-assets.md) (reparación de dependencias), [ADR-064](ADR-064-editor-ui-editor-owned.md) (editor de UI), [ADR-035](ADR-035-prefabs-editor.md) (prefabs), [ADR-118](ADR-118-autoguardado-recuperacion.md) (autoguardado y recuperación), [ADR-008](ADR-008-scenes.md) (formato de escenas)

## Contexto

La Fase 12 cerró la reparación de dependencias de escena y UI, pero dejó una deuda explícita: las plantillas de prefab no se validan ni se reparan, de modo que una referencia rota puede reaparecer cada vez que se instancia la plantilla. Además, el editor de UI sigue limitado a una selección única y a editar posición y tamaño con campos numéricos; no hay alineación, distribución ni manipulación directa en el lienzo. El autoguardado, por último, usa un intervalo fijo de 30 segundos y no ofrece ajustes ni una gestión visible de la copia pendiente.

Ninguna de estas mejoras necesita GPU, hilos ni cambios en el motor. El esquema v2, los sidecars existentes, la ABI C++ `0.2.0` y las dependencias aprobadas deben permanecer intactos.

## Decisión

Se define la **Fase 13 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:

- **E108 / H50**: validar y reparar dependencias de assets en plantillas de prefab (ADR-122). Cierra la deuda de ADR-119 sin ampliar el esquema ni propagar cambios a las instancias de forma automática.
- **E109 / H51**: selección múltiple, alineación y distribución de widgets en el editor de UI (ADR-123). Reutiliza la semántica de alineación de H46, mantiene el formato de `ui.map.txt` y envía un único `EditorCommand::UiEdit` por acción.
- **E110 / H52**: seleccionar, arrastrar y redimensionar widgets directamente en el lienzo de UI (ADR-124). Cada gesto termina en un único `UiEdit` con undo/redo; la vista sigue siendo editor-owned y no se envía al runtime.
- **E111 / H53**: autoguardado configurable y gestión visible de la recuperación (ADR-125). El intervalo se persiste en `settings.txt` con lectura tolerante y el formato del paquete de recuperación no cambia.
- **E112 / H54**: cierre documental de la fase (ADR-126).

Se mantienen las restricciones de las fases anteriores:

- `editor_ui` no gana GPU, hilos, ABI nueva ni dependencias; sigue sin enlazar `lunar_bridge` ni `lunar_render`.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2, los POD, los sidecars existentes y las features de los gates no cambian.
- Toda mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply` y conserva undo/redo. Las ediciones de UI siguen pasando por `EditorApp::commit_ui` y `EditorCommand::UiEdit`.
- Las reparaciones son explícitas: no hay reemplazos automáticos al abrir, validar, guardar o instanciar. El editor no inventa sustituciones.
- Las plantillas de prefab externas, los prefabs anidados y el consumo de `ui.map.txt` en runtime quedan fuera de esta fase porque exigirían cambios de esquema o de ABI.
- La verificación de cada hito incluye formato, clippy, tests del workspace, los gates de árbol disponibles en el checkout, `cargo check -p lunar --all-features`, enlaces ADR, auditoría ABI, build de `lunar_editor_ui`, auditoría headless y comprobación de los hashes de las escenas del usuario.

## Consecuencias

- Las dependencias rotas quedan cubiertas en escena, UI y plantillas de prefab, sin que una instancia nueva reintroduzca referencias que la validación ya conocía.
- El editor de UI gana flujos de trabajo comparables a los de la escena (selección múltiple, alineación y manipulación directa) sin cambiar sus datos persistidos.
- El autoguardado se adapta al ritmo del usuario y la copia pendiente deja de ser un estado oculto.
- Cada hito se revisa y se revierte por separado y deja tests puros y una verificación reproducible.
- `H50` a `H54` se marcan completadas solo al cerrar E112 con la verificación completa y el árbol limpio salvo los archivos del usuario.
