# ADR-111: Copiar y pegar clips entre sprites (E99)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-109](ADR-109-fase-11-pulido-editor.md) (Fase 11), [ADR-060](ADR-060-timeline-editable.md) (edición de la timeline), [ADR-101](ADR-101-sprite-meta-timeline.md) (edición de la hoja), [ADR-106](ADR-106-edicion-clips-timeline.md) (duplicado y reordenación)

## Contexto

La timeline permite crear, borrar, renombrar, duplicar y reordenar clips dentro del sprite seleccionado. Un clip útil (por ejemplo, «idle» de otro personaje) no se puede llevar a otro sprite sin volver a marcar sus fotogramas. El portapapeles de entidades (`EditorApp::clipboard`) no sirve porque guarda entidades completas y no clips.

## Decisión

- `EditorApp` gana `clipboard_clip: Option<AnimationClip>`, transitorio y ajeno a `settings.txt` y a la escena. Sobrevive a cambiar de selección y de escena durante la sesión; no se persiste entre arranques.
- `timeline::pasted_clip(clip, clips)` es una función pura que reutiliza el nombre único de `duplicate_clip` («<nombre> copia», «<nombre> copia 2», …; un nombre vacío usa «clip») y copia fotogramas, `fps` y bucle. Pegar no modifica el portapapeles y puede repetirse.
- La timeline muestra **Copiar** y **Pegar** junto a **Duplicar**. Copiar guarda una instantánea del clip seleccionado e informa en la barra de estado; pegar exige un sprite seleccionado y un portapapeles no vacío.
- Pegar comprueba el `SpriteMeta` de destino con `valid_clip`: si los fotogramas no caben en la hoja o el clip no tiene fotogramas, no se envía ningún comando y se informa del motivo. Si cabe, el clip se inserta después del seleccionado (o al principio si el sprite aún no tiene clips), se selecciona y se envía un único `EditorCommand::SetAnimationClips` con undo/redo y pausa de la reproducción.
- Copiar y pegar no tocan `scene.json`, los sidecars, el esquema v2, la ABI ni las dependencias.

## Consecuencias

- Reutilizar animaciones entre personajes deja de ser manual y conserva el undo/redo existente.
- El portapapeles de clips es independiente del de entidades y del de texto del sistema.
- Un clip incompatible se rechaza antes de mutar el documento; la escena nunca queda a medias.
- La lógica se cubre con tests puros de nombres y compatibilidad y con tests de la app para el pegado entre sprites y el rechazo.
