# ADR-059: Fase 4 del editor — alcance y límites

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: ADR-020 (editor visual), ADR-031/044 (preferencias y vistas), ADR-042 (timeline), ADR-045/046 (historial y validación), ADR-048 (fuera de fase GPU), ADR-058 (cierre del informe técnico)

## Contexto

`H21` cerró la Fase 3 del editor con materiales, luces, entorno, primitivas y depuración de colisionadores (ADR-047…053). El informe técnico externo quedó cerrado en ADR-058 y el repositorio no define todavía una Fase 4. El usuario pidió continuar con el editor, y las restricciones acordadas permiten ahora animación, preferencias/layout y editor de UI del juego, que antes quedaban fuera de fase.

Sigue sin autorización el render GPU del editor: ADR-048 exige una ADR nueva y explícita para shader graph, compilación de shaders, texturas de material, z-buffer y PBR GPU. Tampoco se han autorizado sombras, IBL/HDRI ni lightmapping.

## Decisión

- La **Fase 4 del editor** se organiza como hitos incrementales, cada uno con su ADR previa, commit Conventional Commits y verificación completa:
  - **E53**: timeline de animación editable (ADR-060).
  - **E54**: persistencia de layout y estado de vista (ventanas, tamaños de panel, vista 2D/3D y cámara 3D).
  - **E55**: validación accionable (filtros y exportación del informe, sin auto-reparación silenciosa).
  - **E56**: editor de UI del juego como datos editor-owned, con sidecar y GUID; el consumo en runtime exigirá otra ADR. Se concreta en [ADR-064](ADR-064-editor-ui-editor-owned.md).
  - **E57**: evolución del Play actual (`play.rs`) hacia una vista previa conectada a la bridge, sin GPU ni hilos nuevos. Se concreta en [ADR-065](ADR-065-preview-contrato-bridge.md) como contrato compatible sin enlazar `lunar_bridge`.
- Toda mutación de escena sigue pasando por `EditorDocument::apply` o `EditorApp::apply`, con validación y undo/redo. Los sidecars siguen el patrón de marcadores de historial ya usado por materiales, luces y entorno.
- El stack de la GUI no cambia: solo `egui`/`eframe` 0.37 sobre `winit`, sin `rfd`, `glow`, `lunar_render` ni dependencias nuevas. La ABI C++ `0.2.0` (`ExactVersion`) y el esquema v2 no se tocan sin ADR específica.
- Quedan fuera de Fase 4 salvo autorización explícita: shader graph, shaders de usuario, PBR GPU, sombras, IBL/HDRI, lightmapping, texturas de material y z-buffer.
- Cada lote actualiza `CHANGELOG.md`; la fila `H22` de `README.md` se marca como completada cuando cierre toda la fase, no a medias.

## Consecuencias

- La Fase 4 avanza por lotes pequeños y verificables sin introducir capacidades de render no autorizadas.
- Los datos de animación y UI siguen siendo propiedad del editor o del esquema v2 ya aprobado; no se añaden tipos a la FFI.
- Los gates de features y la auditoría headless de la interfaz siguen siendo la red de seguridad de cada lote.
