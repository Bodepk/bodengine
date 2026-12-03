# ADR-109: Fase 11 del editor — pulido de consola, timeline, vista 3D y disco

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-108](ADR-108-cierre-fase-10.md) (cierre de la Fase 10), [ADR-019](ADR-019-editor-ui.md) (editor GUI), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt`), [ADR-099](ADR-099-persistencia-sesion-editor.md) (persistencia de la sesión)

## Contexto

La Fase 10 cerró el flujo de escenas y animación: recientes gestionables, timeline persistente, clips duplicables y reordenables y recarga explícita desde disco. Quedan fricciones pequeñas de uso diario que tampoco exigen GPU, hilos, ABI nueva ni cambios de esquema:

- El historial de comandos de la consola no tiene límite ni se conserva: crece durante la sesión y se pierde al cerrar el editor.
- Un clip solo se puede duplicar dentro del mismo sprite; llevarlo a otro sprite obliga a recrearlo a mano.
- La vista 3D no tiene encuadre de la selección, aunque la vista 2D sí responde a `F`.
- La recarga del E96 es explícita: si el archivo de la escena cambia por fuera, el editor no lo indica y se puede guardar encima sin darse cuenta.

## Decisión

Se define la **Fase 11 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:

- **E98 / H40**: historial de comandos acotado y persistente (ADR-110).
- **E99 / H41**: copiar y pegar clips entre sprites (ADR-111).
- **E100 / H42**: encuadrar la vista 3D (ADR-112).
- **E101 / H43**: aviso de cambios externos en la escena abierta (ADR-113).
- **E102 / H44**: cierre documental de la fase (ADR-114).

Se mantienen las restricciones de las fases anteriores:

- `editor_ui` no gana GPU, hilos, ABI nueva ni dependencias; sigue sin enlazar `lunar_bridge` ni `lunar_render`.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2 y los POD no cambian.
- Toda mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply`; los sidecars conservan sus transacciones y su undo/redo.
- Ningún hito escribe por su cuenta en escenas, sidecars o assets del usuario. El aviso de cambios externos solo lee metadatos; guardar y recargar siguen siendo acciones explícitas.
- La verificación de cada hito incluye formato, clippy, tests de `lunar_editor`/`lunar_editor_ui`, los 13 gates de árbol, `cargo test --workspace` con fixture/restauración, enlaces ADR, auditoría ABI, build de la GUI y auditoría headless de 5 segundos.

## Consecuencias

- El editor gana memoria de comandos, movimiento de clips entre sprites, encuadre 3D y protección frente a cambios externos sin tocar el motor ni el formato.
- Cada hito se puede revisar y revertir por separado y deja tests puros y una verificación reproducible.
- `H40` a `H44` se marcan completadas solo al cerrar E102 con la verificación completa y el árbol limpio salvo los archivos del usuario.
