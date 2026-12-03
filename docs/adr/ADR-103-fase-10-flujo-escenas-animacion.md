# ADR-103: Fase 10 del editor — flujo de escenas y animación

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-102](ADR-102-reconciliacion-prefabs.md) (cierre de la Fase 9), [ADR-089](ADR-089-cierre-fase-8.md) (cierre de la Fase 8), [ADR-019](ADR-019-editor-ui.md) (editor GUI)

## Contexto

La Fase 9 cerró la partición de `app.rs`, la persistencia básica de la sesión, la paridad de la consola, la edición de `SpriteMeta` y la reconciliación de prefabs. El editor ya cubre creación, edición, guardado, Play y diagnóstico, pero quedan fricciones de uso diario que no exigen GPU ni cambios de formato:

- Las escenas recientes solo se pueden abrir; no se pueden quitar ni limpiar.
- La timeline pierde el clip y el tiempo al cerrar el editor, aunque la ventana sí se restaura.
- Los clips se pueden crear y borrar, pero no duplicar ni reordenar.
- Recargar la escena actual desde disco obliga a abrirla de nuevo o a reiniciar el editor.

## Decisión

Se define la **Fase 10 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:

- **E93 / H35**: gestión de escenas recientes (ADR-104).
- **E94 / H36**: persistencia del estado de la timeline (ADR-105).
- **E95 / H37**: duplicado y reordenación de clips (ADR-106).
- **E96 / H38**: recarga de la escena desde disco (ADR-107).
- **E97 / H39**: cierre documental de la fase (ADR-108).

Se mantienen las restricciones de las fases anteriores:

- `editor_ui` no gana GPU, hilos, ABI nueva ni dependencias; sigue sin enlazar `lunar_bridge` ni `lunar_render`.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2 y los POD no cambian.
- Toda mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply`; los sidecars conservan sus transacciones y su undo/redo.
- Ningún hito escribe por su cuenta en escenas, sidecars o assets del usuario. La recarga solo lee; guardar sigue siendo una acción explícita.
- La verificación de cada hito incluye formato, clippy, tests de `lunar_editor`/`lunar_editor_ui`, los 13 gates de árbol, `cargo test --workspace` con fixture/restauración, enlaces ADR, auditoría ABI, build de la GUI y auditoría headless de 5 segundos.

ADR-105 sustituye únicamente la exclusión de la timeline en [ADR-099](ADR-099-persistencia-sesion-editor.md); el resto de estados excluidos en esa ADR sigue siendo transitorio.

## Consecuencias

- El editor gana un flujo de trabajo más completo alrededor de las escenas y la animación sin tocar el motor, la ABI ni el esquema.
- La fase se puede revisar y revertir hito a hito; cada uno deja tests puros y una verificación reproducible.
- `H35` a `H39` se marcan completadas solo al cerrar E97 con la verificación completa y el árbol limpio salvo los archivos del usuario.
