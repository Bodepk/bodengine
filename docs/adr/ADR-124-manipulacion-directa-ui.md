# ADR-124: Manipulación directa de widgets en el lienzo de UI (E110)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-121](ADR-121-fase-13-editor-ui-prefabs.md) (Fase 13), [ADR-064](ADR-064-editor-ui-editor-owned.md) (editor de UI), [ADR-123](ADR-123-seleccion-multiple-ui.md) (selección múltiple y alineación), [ADR-045](ADR-045-historial-editor.md) (historial)

## Contexto

H51 añadió selección múltiple, alineación y distribución, pero el lienzo de vista previa del editor de UI sigue siendo solo un dibujo: para mover o cambiar el tamaño de un widget hay que usar los campos numéricos. La escena 2D ya resuelve la selección, el arrastre y los tiradores del gizmo con un estado de gesto que se confirma al soltar, de modo que un arrastre completo deja una sola entrada de historial.

El documento de UI es editor-owned y guarda `x`, `y`, `w`, `h`, `anchor`, `text`, `color`, `asset_guid`, `z` y claves futuras en `ui.map.txt`. La manipulación directa no necesita cambiar el formato, el esquema v2, la ABI ni el runtime.

## Decisión

- Se añade a `EditorApp` un estado efímero `UiDrag` con las variantes `None`, `Move { start, originals }`, `Resize { guid, handle, original }` y `Select { start, current, additive, base }`. No se persiste y se limpia al cargar, crear o restaurar un documento, y al deshacer o rehacer.
- El lienzo de vista previa pasa a tener respuesta de clic y arrastre. Las coordenadas de pantalla se convierten a coordenadas lógicas del lienzo usando la misma escala con letterbox que el dibujo; el hit-test recorre los widgets en orden inverso de `z` para elegir el superior.
- Un clic normal selecciona el widget superior; `Ctrl`/`Cmd` alterna su presencia y `Shift` extiende el rango en orden del documento desde la última selección. Un clic en vacío sin modificadores limpia la selección. Arrastrar desde vacío crea un rectángulo de selección; al soltar, los widgets cuyos rectángulos visuales lo intersectan se añaden a la base si `Shift` o `Ctrl` estaban activos.
- Arrastrar un widget seleccionado mueve todos los seleccionados. Si el widget no estaba seleccionado, primero se aplica la misma semántica de selección del clic y después se arrastra el conjunto resultante. El movimiento conserva `w`, `h`, `anchor`, `z` y el resto de campos.
- El desplazamiento se calcula sobre el borde superior izquierdo visual y se traduce a `x`/`y` según el ancla: `TopLeft`/`BottomLeft` y `Center` suman el delta horizontal; `TopRight`/`BottomRight` lo restan. En vertical, `TopLeft`/`TopRight` y `Center` suman el delta; `BottomLeft`/`BottomRight` lo restan. Así el widget sigue al puntero con todas las anclas.
- Con el snap global activo, la posición visual del borde superior izquierdo se cuantiza al paso existente de 0.25 antes de traducirse a `x`/`y`. La alineación de H51 sigue usando las coordenadas almacenadas; el arrastre es WYSIWYG y usa la posición visual porque el usuario está manipulando el rectángulo dibujado.
- Con una selección única se dibujan cuatro tiradores en las esquinas del widget. Arrastrar uno redimensiona ese widget; la selección múltiple solo se mueve en grupo, no se redimensiona en grupo. El tirador mueve los bordes correspondientes y conserva fijo el borde opuesto.
- El tamaño mínimo es de 8 píxeles lógicos por eje. Los bordes izquierdo y superior se limitan para no cruzar el borde opuesto; los derechos e inferiores se limitan al mínimo. No se permiten anchos o altos negativos.
- Con snap activo se cuantiza cada borde que mueve el tirador (izquierdo, derecho, superior o inferior) al paso de 0.25; el borde opuesto no cambia. El nuevo `w`/`h` y la nueva posición visual se convierten de vuelta a `x`/`y`/`w`/`h` según el ancla. El ancla, el texto, el color, el asset y `z` no cambian.
- Durante un gesto se modifica la copia del documento de la ventana, pero no se llama a `commit_ui`. Al soltar, si el documento difiere del guardado, se envía una sola vez a `commit_ui`, que produce un único `EditorCommand::UiEdit` con undo/redo y escribe `ui.map.txt`. Un clic, un rectángulo de selección o un arrastre sin movimiento no crean historial.
- El rectángulo de selección y los tiradores son solo pintura del editor. La vista previa sigue siendo editor-owned y no se compila, no se envía al juego y no se consume en runtime.
- No cambian `ui.map.txt`, el esquema v2, la ABI C++ `0.2.0`, los POD, los sidecars, las dependencias ni las features de los gates. `editor_ui` sigue sin GPU, hilos, `lunar_bridge` ni `lunar_render`.

## Consecuencias

- Colocar y dimensionar widgets deja de exigir editar números y se vuelve comparable al lienzo de escena, con la misma garantía de un solo paso de undo por gesto.
- El movimiento respeta todas las anclas y el snap sin modificar el formato persistido.
- La redimensión múltiple y la rotación de widgets quedan fuera porque el formato no tiene rotación y un gesto de tamaño conjunto necesitaría una semántica de grupo que no se ha acordado.
- Los tests cubren la conversión ancla ↔ borde visual, el movimiento en las cinco anclas, el snap, la redimensión de cada esquina, el tamaño mínimo y el commit único de un gesto.
