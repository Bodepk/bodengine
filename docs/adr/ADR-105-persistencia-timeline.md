# ADR-105: Persistencia del estado de la timeline (E94)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-103](ADR-103-fase-10-flujo-escenas-animacion.md) (Fase 10), [ADR-099](ADR-099-persistencia-sesion-editor.md) (sesión del editor), [ADR-060](ADR-060-timeline-editable.md) (timeline editable), [ADR-061](ADR-061-persistencia-layout-vistas.md) (persistencia del layout)

## Contexto

ADR-099 excluyó la timeline de `settings.txt` porque todavía era un estado auxiliar de bajo uso. Desde ADR-060 la timeline edita clips, `fps`, bucle y fotogramas, y desde ADR-101 edita también `SpriteMeta`. Al reabrir el editor, el usuario vuelve siempre al primer clip y al tiempo cero aunque la ventana de timeline siga abierta. Persistir el clip seleccionado y el tiempo de reproducción evita repetir ese trabajo sin tocar el documento.

## Decisión

- `EditorSettings` gana `timeline_clip: usize` y `timeline_elapsed: f32`, codificados como `timeline_clip` y `timeline_elapsed`. Los valores ausentes usan `0`; un entero no parseable o un `f32` no finito o negativo se ignoran. El tiempo no se acota a una duración concreta porque depende del clip seleccionado.
- `EditorApp::new` restaura `TimelineState { clip, elapsed }` desde `settings.txt`. La reproducción (`playing`) y el borrador del nombre siguen siendo transitorios: no se persisten.
- `settings::sync_timeline_state(app)` compara `(clip, elapsed)` con la última combinación persistida y devuelve `true` solo si cambió y la reproducción está detenida. Mientras la timeline reproduce no se escribe en disco; al pausar, reiniciar, hacer *scrub* o cambiar de clip se guarda una sola vez.
- La timeline sigue acotando el índice de clip cuando la entidad seleccionada tiene menos clips y el deslizador acota el tiempo a la duración real. Un `settings.txt` antiguo o incoherente no puede sacar el reloj de rango.
- No se persiste el estado por escena ni por entidad: es una preferencia global de la ventana, como el layout.
- Esta ADR sustituye solo la exclusión de la timeline en ADR-099; la selección, el historial, la consola, los informes, el Play y el portapapeles siguen sin persistirse.

## Consecuencias

- Reabrir el editor conserva el punto de trabajo de la timeline sin escribir en cada frame durante la reproducción.
- `settings.txt` sigue siendo texto plano `clave=valor` con decodificación tolerante y sin dependencias nuevas.
- La escena, sus clips y sus sidecars no cambian por restaurar la timeline.
