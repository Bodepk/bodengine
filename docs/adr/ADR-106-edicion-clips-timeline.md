# ADR-106: Duplicado y reordenación de clips (E95)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-103](ADR-103-fase-10-flujo-escenas-animacion.md) (Fase 10), [ADR-060](ADR-060-timeline-editable.md) (timeline editable), [ADR-101](ADR-101-sprite-meta-timeline.md) (edición de `SpriteMeta`)

## Contexto

La timeline permite crear, borrar, renombrar, ajustar `fps`/bucle y alternar fotogramas, pero no duplicar un clip ni cambiar su orden. Duplicar es la forma natural de crear una variante de un clip existente, y reordenar ayuda a agrupar animaciones relacionadas. Ambas operaciones son puramente de edición y pueden reutilizar `EditorCommand::SetAnimationClips` sin cambiar el esquema v2.

## Decisión

- `timeline::duplicate_clip(clip, clips)` devuelve una copia con los mismos fotogramas, `fps` y bucle, y un nombre único dentro de `clips`: primero `<nombre> copia`, después `<nombre> copia 2`, `<nombre> copia 3`, etc. Un nombre vacío usa `clip` como base.
- `timeline::move_clip(clips, from, to)` devuelve una lista reordenada; si `from` o `to` están fuera de rango o son iguales, devuelve la lista sin cambios. No muta la escena.
- La GUI añade los botones **Duplicar**, **Subir** y **Bajar** junto a los controles de clip. Duplicar inserta la copia justo después del clip actual y la selecciona; subir/bajar mueven el clip seleccionado y ajustan el índice. Los botones se deshabilitan en los extremos o cuando no hay clip.
- Toda escritura sigue pasando por `apply_animations`, es decir, por `EditorCommand::SetAnimationClips` validado, con una sola entrada de undo y el bloqueo de Play existente. Los fotogramas fuera de la hoja se siguen rechazando como hasta ahora.
- No se cambian el formato de escena, la ABI ni las dependencias. Las funciones puras se cubren con tests de nombres únicos, orden, límites y no-op.

## Consecuencias

- Crear variantes y ordenar animaciones deja de exigir borrar y volver a introducir fotogramas a mano.
- El historial trata cada duplicado o movimiento como una operación atómica y reversible.
- El esquema v2 y el runtime no cambian: los clips siguen siendo datos del componente `Sprite`.
