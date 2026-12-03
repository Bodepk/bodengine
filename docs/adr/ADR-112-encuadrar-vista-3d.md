# ADR-112: Encuadrar la vista 3D (E100)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-109](ADR-109-fase-11-pulido-editor.md) (Fase 11), [ADR-032](ADR-032-vista-3d-cpu-editor.md) (vista 3D CPU), [ADR-037](ADR-037-modos-viewport.md) (modos de viewport)

## Contexto

La vista 2D encuadra la selección o la escena con `F`, pero la vista 3D solo ofrece órbita, paneo, zoom y «Restablecer cámara». En escenas grandes o tras mover una entidad lejos del origen, el usuario tiene que orbitar y ajustar la distancia a mano hasta encontrar lo seleccionado.

## Decisión

- `view3d::fit_camera(camera, points, rect)` es una función pura: calcula el centro de la caja envolvente de los puntos, el radio máximo desde el centro y una distancia que encaja ese radio en el menor de los campos de visión vertical y horizontal, con un margen del 20 %. Conserva `yaw` y `pitch`, fija `target` al centro y acota el resultado con `clamp_camera`. Sin puntos, centra el objetivo en el origen y conserva la distancia actual.
- La vista 3D añade el botón **Encuadrar (F)** y responde a `F` cuando el viewport 3D está activo y `egui` no está capturando texto. Se encuadran las entidades seleccionadas o, si no hay selección, todas las entidades de la escena.
- El encuadre usa las transformaciones que ya muestra el viewport (`displayed_transform`), incluidas las de Play, y las esquinas de `box_corners`; no altera la escena, la selección ni el historial. La cámara resultante se persiste con `save_settings`, como el resto de la cámara orbital.
- No se añaden dependencias, hilos, GPU, símbolos de bridge ni campos al esquema v2.

## Consecuencias

- Encontrar la selección en 3D es una sola pulsación, coherente con el `F` de la vista 2D.
- El encuadre es determinista y comprobable sin GPU; la cámara sigue siendo estado de preferencias, no del documento.
- Los tests cubren el centrado, el crecimiento de la distancia con el tamaño, los puntos no finitos y el caso sin entidades.
