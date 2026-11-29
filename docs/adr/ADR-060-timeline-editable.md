# ADR-060: Timeline de animación editable

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: ADR-020 (fuera de alcance del MVP), ADR-030 (inspector), ADR-042 (timeline de reproducción), ADR-045 (historial), ADR-046 (validación), ADR-059 (alcance de Fase 4)

## Contexto

ADR-042 añadió una timeline de solo lectura: reproduce clips de `Component::Sprite`, resalta la celda actual y deja explícitamente fuera el *scrub* con arrastre y la edición de clips desde la ventana. ADR-030 permite editar los campos `AnimationClip` en el inspector, pero obliga a abandonar la previsualización para cambiar un fotograma. ADR-020 excluyó la edición de fotogramas del MVP y ADR-059 la incorpora ahora a la Fase 4.

El esquema v2 ya serializa `AnimationClip { name, frames, fps, looping }` y `Scene::validate` comprueba nombres no vacíos y únicos, `fps >= 0` finito y celdas dentro de la hoja. No hace falta ampliar el JSON ni la ABI C++ `0.2.0`.

## Decisión

- `lunar_editor` gana el comando aditivo `EditorCommand::SetAnimationClips { id, index, animations }`, con etiqueta estable «Editar clips de animación». Sustituye solo el vector `animations` del `Component::Sprite` señalado; conserva `asset` y `meta`. Un índice que no corresponda a un sprite devuelve `EditorError::NotSprite`. La validación existente rechaza clips vacíos, nombres duplicados y celdas fuera de la hoja antes de entrar en el historial.
- La timeline permite añadir y borrar clips, renombrarlos, ajustar `fps`, alternar `looping`, alternar celdas con clic y hacer *scrub* arrastrando sobre la rejilla. Cada cambio se envía como un único comando a través de `EditorApp::apply`, con undo/redo; la edición pausa la reproducción de la vista.
- Un clip nuevo usa un nombre único, `frames = [0]`, `looping = true` y `fps` del `SpriteMeta` cuando es válido, o `8.0` como respaldo. Quitar la última celda se rechaza: `Scene::validate` no admite clips sin fotogramas.
- La rejilla mantiene la semántica de ADR-042: **clic** alterna la celda en el clip; **arrastrar** mueve el tiempo al inicio de la celda bajo el puntero. El reloj sigue siendo el `stable_dt` de `eframe`, no el bucle de 60 Hz ni el replay de C++.
- `selected_clips` devuelve también sprites sin clips para que la timeline pueda crear el primero; `tick_timeline` sigue siendo inerte cuando el vector está vacío.
- No se añaden dependencias, tipos FFI, campos al esquema v2 ni generación de texturas GPU. La reproducción de audio/vídeo y la edición de `SpriteMeta` desde la timeline quedan fuera de alcance.

## Consecuencias

- Se puede construir y afinar una animación completa sin salir de la ventana de previsualización.
- El historial muestra pasos etiquetados por edición de animación y `Scene::validate` evita guardar clips inválidos.
- La edición sigue siendo pura y testeable sin ventana: los cálculos de celdas, nombres y tiempos viven en funciones headless de `timeline.rs`.
