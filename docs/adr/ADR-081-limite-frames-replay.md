# ADR-081: Límite de frames al cargar un replay (E70)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato del Play), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (importación), [ADR-078](ADR-078-fase-7-fiabilidad-replay.md)

## Contexto

`preview_io::parse` acumula sin límite todos los frames que encuentra. Un fichero grande o corrupto puede agotar memoria antes de que la validación informe del problema. La grabación normal usa `kFixedDtNs = 16'666'667`, así que 10 000 frames cubren más de dos minutos y medio de partida; superar esa cifra no es un uso legítimo del diagnóstico.

## Decisión

- Se define `preview_io::MAX_REPLAY_FRAMES = 10_000`. `parse` deja de aceptar frames a partir de ese número y registra un error `demasiados frames (máximo 10000)` con la línea donde se detectó.
- El análisis del resto de líneas continúa para recoger otros errores, pero no se almacenan más frames. `preview replay` y `preview validate` rechazan el fichero por la vía existente de incidencias `Preview`.
- El límite se aplica solo al codec de texto del editor: no cambia `PreviewFrame`, `ReplayFrameCpp`, la bridge ni el esquema v2.
- No se abre ningún diálogo, no se usa otro hilo y no se escribe fichero alguno al detectar el exceso.

## Consecuencias

- Una carga desmesurada se convierte en un error accionable en lugar de un consumo de memoria imprevisible.
- Los replays normales, incluidos los exportados en E60–E67, no se ven afectados.
- El límite es una constante pública del crate `editor_ui`, documentada y verificable sin GUI.
