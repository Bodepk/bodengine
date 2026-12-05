# ADR-117: Alinear y distribuir la selección (E104)

- Estado: Aceptada
- Fecha: 2026-12-05
- Relacionada: [ADR-115](ADR-115-fase-12-productividad-editor.md) (Fase 12), [ADR-116](ADR-116-ocultar-bloquear-entidades.md) (ocultar y bloquear), [ADR-041](ADR-041-snap-rotacion-escala.md) (snap), [ADR-045](ADR-045-historial-undo-redo-etiquetas.md) (historial), [ADR-092](ADR-092-particion-app-rs-seleccion-comandos.md) (comandos de selección)

## Contexto

La selección múltiple ya permite mover, rotar, escalar y duplicar entidades como un bloque, pero colocar varias entidades en una fila, una columna o con separaciones iguales exige arrastrarlas de una en una. No existe ninguna operación de alineación ni de distribución.

La escena v2 guarda una `Transform` local por entidad, sin un rectángulo envolvente común para sprites, mallas y colisionadores. Calcular los límites visuales de cada componente introduciría dependencias del editor hacia assets, geometría y render, algo que la Fase 12 no necesita para resolver el problema de productividad.

## Decisión

- Un módulo puro `align` define los ejes `X`, `Y` y `Z`, los modos de alineación `Mínimo`, `Centro` y `Máximo`, y las funciones `align` y `distribute`. No abre ventanas, no toca el documento y no depende de GPU, assets ni bridge.
- **Alinear** exige al menos dos entidades. Calcula el mínimo, el centro `(mínimo + máximo) / 2` o el máximo de las traslaciones actuales en el eje elegido y asigna esa coordenada a todas las entidades seleccionadas. Solo cambia `translation`; rotación, escala y los otros dos ejes quedan intactos.
- **Distribuir** exige al menos tres entidades. Ordena las entidades por la coordenada del eje elegido (empates por id ascendente) y reparte las posiciones intermedias de forma lineal entre el mínimo y el máximo actuales. Los dos extremos conservan exactamente su coordenada original. Si el intervalo es cero o no finito, la operación no cambia nada.
- La alineación y la distribución usan la traslación local tal como la muestra el inspector. No compensan la rotación ni la escala de los padres: la jerarquía sigue siendo responsabilidad del usuario y no se introduce un cálculo de transformaciones globales en el editor.
- El snap existente de `settings.txt` (`Snap 0.25 / 15°`, ADR-041) es la única configuración de snap. No se añade un paso numérico nuevo. Con snap activo, la coordenada destino de una alineación se cuantiza a 0.25; en una distribución se cuantizan solo las posiciones intermedias, mientras los extremos siguen fijos.
- Las dos operaciones se ofrecen en el inspector cuando hay más de una entidad seleccionada: una fila por eje con los botones «Mín», «Centro», «Máx» y «Distribuir». Los botones de alineación se deshabilitan con menos de dos entidades y «Distribuir» con menos de tres. Los tooltips indican que la operación usa los orígenes locales y que el snap se aplica si está activo.
- `EditorApp::align_selection` y `EditorApp::distribute_selection` delegarán en `commands`, que calcula las transformaciones y las envía como un único `EditorCommand::SetTransforms` en orden de jerarquía. La operación completa deja una sola entrada de undo/redo y conserva la selección.
- Si ninguna transformación cambia, no se envía comando, no se marca la escena como sucia y el estado informa de que la selección ya estaba alineada o distribuida. Si falta selección, se informa del mínimo requerido.
- El rechazo central de entidades bloqueadas de ADR-116 sigue vigente: si la selección incluye una entidad bloqueada, la operación no se aplica y no crea historial. Las entidades ocultas incluidas en la selección sí participan, porque la ocultación solo afecta a los viewports.
- No cambian la ABI C++ `0.2.0`, el esquema v2, los sidecars, los POD, las dependencias ni las features de los gates. `editor_ui` sigue sin enlazar `lunar_bridge` ni `lunar_render`.

## Consecuencias

- Alinear y distribuir deja de ser un trabajo manual repetitivo sin tocar el formato de escena ni el motor.
- La semántica se limita a orígenes locales: es predecible, barata y coherente con el inspector y los gizmos existentes, aunque no tenga en cuenta el tamaño visual de los sprites o las mallas.
- El snap reutiliza una preferencia ya persistida y probada, sin ampliar `settings.txt` ni duplicar reglas de cuantización.
- Los tests cubren los tres ejes y modos, la conservación de extremos y del resto de la transformación, el snap, los no-ops, el undo atómico y el rechazo por bloqueo.
