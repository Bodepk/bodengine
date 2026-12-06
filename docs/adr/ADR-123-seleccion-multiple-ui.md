# ADR-123: Selección múltiple y alineación de widgets de UI (E109)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-121](ADR-121-fase-13-editor-ui-prefabs.md) (Fase 13), [ADR-064](ADR-064-editor-ui-editor-owned.md) (editor de UI), [ADR-117](ADR-117-alinear-distribuir-seleccion.md) (alineación de entidades), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt` y snap), [ADR-045](ADR-045-historial-editor.md) (historial)

## Contexto

El editor de UI permite crear, duplicar, borrar y editar un widget cada vez. Colocar varios botones en una fila, varias etiquetas en una columna o repartir widgets con separaciones iguales exige cambiar sus coordenadas de uno en uno. La ventana de validación y el resto del editor ya trabajan con selección múltiple de entidades, pero el documento de UI sigue limitado a un único `ui_selected_guid`.

Los widgets guardan `x`, `y`, `w`, `h`, `anchor`, `z` y campos propios en `ui.map.txt`. No hay un rectángulo común ni componentes de runtime: la alineación puede resolverse sobre los datos editor-owned sin tocar el esquema v2 ni la ABI.

## Decisión

- `EditorApp` sustituye `ui_selected_guid: Option<String>` por `ui_selection: Vec<String>`. El último GUID de la lista es la selección primaria que alimenta los campos del inspector; el orden de la lista conserva el orden de selección y no se persiste. Al cargar, crear o descartar un documento, la selección queda vacía.
- En la lista de widgets, un clic normal reemplaza la selección; `Ctrl`/`Cmd` alterna un widget; `Shift` extiende el rango en orden del documento desde la última selección hasta el widget pulsado. Añadir un widget deja seleccionado solo el nuevo. La vista previa resalta todos los widgets seleccionados.
- «Duplicar» clona cada widget seleccionado con GUID nuevo, el mismo desplazamiento de 16 píxeles por eje y `z` por encima de los demás, y deja seleccionadas las copias. «Borrar» elimina todos los seleccionados y renumera `z` en orden del documento. «Subir» y «Bajar» solo se habilitan con una selección única para no definir un orden ambiguo entre varios widgets.
- Un módulo puro dentro de `ui` define `UiAxis::{X, Y}`, reutiliza `align::AlignMode` y añade `UiDocument::align_selection` y `UiDocument::distribute_selection`. No abren ventanas, no escriben en disco y no dependen de GPU, assets ni bridge.
- **Alinear** exige al menos dos widgets. Calcula el mínimo, el centro `(mínimo + máximo) / 2` o el máximo de las coordenadas `x` o `y` almacenadas y asigna ese valor a todos los seleccionados. **Distribuir** exige al menos tres: ordena por la coordenada del eje y, en empates, por GUID; conserva los dos extremos y reparte linealmente las posiciones intermedias. Si el intervalo es cero o no finito, no cambia nada.
- La alineación usa `x` e `y` tal como los muestra el inspector, sin compensar `anchor`, `w` ni `h`. El ancla y el tamaño no cambian; la semántica es la misma que la alineación de orígenes locales de ADR-117 y evita introducir cálculos de rectángulos visuales en el editor.
- Si el snap global de `settings.txt` está activo, la coordenada destino se cuantiza al paso de rejilla existente de 0.25; en una distribución solo se cuantizan las posiciones intermedias. No se añade una preferencia nueva ni un paso distinto para UI.
- La ventana ofrece una fila por eje con «Mín», «Centro» y «Máx», y otra con «Distribuir X/Y». Los botones de alineación se deshabilitan con menos de dos widgets y los de distribución con menos de tres. Los tooltips indican que se usan las coordenadas almacenadas y el snap activo.
- Cada operación modifica una copia de `ui_document`; si cambió algo, se envía con `EditorApp::commit_ui`, que produce un único `EditorCommand::UiEdit` con undo/redo y escribe `ui.map.txt`. Un no-op no llama a `commit_ui`, no crea historial y no marca el sidecar. La selección se conserva tras la operación.
- No cambian el formato de `ui.map.txt`, el esquema v2, la ABI C++ `0.2.0`, los POD, los sidecars, las dependencias ni las features de los gates. La UI sigue sin consumirse en runtime y sin GPU ni hilos.

## Consecuencias

- El editor de UI gana los mismos flujos de selección y alineación que las entidades, sin cambiar los datos persistidos.
- La semántica se limita a coordenadas almacenadas y anclas existentes: es predecible y barata, aunque no calcula el rectángulo visual de un widget con ancla distinta.
- El snap reutiliza una preferencia ya persistida y probada, sin ampliar `settings.txt`.
- Los tests cubren las dos coordenadas, los tres modos, la distribución con extremos fijos, el snap, los no-ops, los mínimos de selección, el duplicado y borrado múltiple y el rango de selección.
