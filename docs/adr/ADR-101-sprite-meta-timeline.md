# ADR-101: Edición de `SpriteMeta` desde la timeline (E91)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-042](ADR-042-timeline-animaciones.md) y [ADR-060](ADR-060-timeline-editable.md) (timeline), [ADR-027](ADR-027-scene-v2-sprites.md) (`SpriteMeta` en escenas v2), [ADR-030](ADR-030-inspector-componentes.md) (inspector de componentes)

## Contexto

La timeline ya edita clips, fotogramas, `fps` y bucle, pero el recorte de la hoja (`frame_width`, `frame_height`, `columns`, `rows`) y el `fps` por defecto de `SpriteMeta` solo se pueden cambiar desde el inspector. Al preparar una animación es habitual ajustar el recorte viendo la rejilla de celdas, y cambiar de ventana rompe el flujo.

Escribir `SpriteMeta` directamente desde la timeline sin un comando dedicado obligaría a reconstruir el componente completo y a validar en la GUI, duplicando reglas que ya viven en `lunar_scenes`.

## Decisión

- `lunar_editor` añade `EditorCommand::SetSpriteMeta { id, index, meta }`. El comando exige que el componente en `index` sea `Component::Sprite`, sustituye solo su `meta` y conserva `asset` y `animations`. La validación reutiliza las reglas del esquema v2: dimensiones y celdas mayores que cero, `fps` finito y no negativo, y clips existentes dentro del nuevo `frame_count`. Un meta inválido o unos clips que dejarían de caber fallan sin mutar la escena. La etiqueta de historial es «Editar hoja de sprites».
- La timeline muestra controles de `frame_width`, `frame_height`, `columns`, `rows` y `fps` junto a la rejilla. Los valores se acotan en la GUI (enteros ≥ 1, `fps` ≥ 0) y se envían con `try_apply` solo cuando cambian de forma comprometida; el error se muestra en la barra de estado y la escena queda intacta.
- El `fps` editado en `SpriteMeta` es el valor por defecto de los clips nuevos, no reescribe los `fps` de los clips existentes. El resto de la timeline conserva su comportamiento y su estado efímero.
- No se añaden campos al esquema v2 (los cinco campos ya existen), ni tipos nuevos en la FFI, ni dependencias.

## Consecuencias

- El recorte y el `fps` por defecto se ajustan viendo la misma rejilla que los fotogramas, sin cambiar de ventana.
- Toda escritura sigue pasando por `EditorDocument::apply`, con validación y undo/redo.
- Los clips que no caben en el nuevo recorte se rechazan de forma explícita en lugar de recortarse en silencio.
