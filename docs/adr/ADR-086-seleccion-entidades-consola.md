# ADR-086: Selección de entidades desde la consola (E74)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-071](ADR-071-comandos-preview-y-validacion.md) (consola), [ADR-084](ADR-084-fase-8-productividad-editor.md)

## Contexto

La consola permite crear, borrar y modificar entidades por id (`spawn`, `destroy`, `set`, `get`), pero no hay forma de enfocar una entidad existente sin usar el ratón en la jerarquía. Tras `spawn`, `console.rs` llama a `EditorDocument::select` directamente y no fija `selection_anchor`, por lo que el ancla de rango y el gizmo local pueden quedar desincronizados.

## Decisión

- Se añade `select <id>` a la consola, con `parse_id` y los mismos tokens que el resto de comandos.
- `execute` delega en `EditorApp::select_clicked(id, false, false)`, que ya mantiene `selection_anchor`, la selección múltiple con Ctrl y los rangos con Shift. No se llama a `EditorDocument::select` directamente.
- Un id inexistente devuelve un error accionable y deja la selección intacta. La selección es efímera: no entra en el historial ni muta la escena.
- `select` se documenta en `help` y se incluye en la lista de autocompletado.

## Consecuencias

- Se puede localizar y enfocar una entidad por id desde la consola sin depender del ratón.
- El ancla de rango y el gizmo local permanecen coherentes con la selección.
- La ABI, el esquema v2 y las preferencias no cambian.
