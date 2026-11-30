# ADR-074: Descarte del Play al cambiar de escena (E64)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato del Play), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (importación), [ADR-071](ADR-071-comandos-preview-y-validacion.md) (validación), [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md)

## Contexto

ADR-070 estableció que detener, empezar un Play normal o cargar otra escena descarta la huella esperada. Las dos primeras acciones ya limpian `expected_preview_hash`, pero `open_path`, `console_load` y `new_document` solo vaciaban el mapa de vista previa: podían conservar en memoria la sesión, las incidencias `Preview` y la ruta de replay de la escena anterior. Aunque `ensure_editable()` bloquea la edición durante el Play, la limpieza implícita no era explícita ni verificable.

## Decisión

- `EditorApp::discard_preview_for_scene_change(path)` centraliza el descarte: detiene el estado de Play, elimina `PreviewSession`, `expected_preview_hash`, el input capturado, el mapa de transforms, los arrastres 2D/3D, las incidencias `Preview` y su ruta; a continuación recalcula la ruta sugerida con `preview_io::import_path(path)`.
- Se llama desde `open_path`, `console_load` y `new_document` justo después de fijar la nueva ruta del documento y antes de cargar sidecars. No escribe ficheros, no muestra diálogos y no cambia el historial de la escena nueva.
- La validación conserva las incidencias de escena, assets, scripts y UI; solo retira las de categoría `Preview`. El comando `preview validate` sigue siendo la única forma de volver a publicarlas.
- La limpieza es idempotente: llamarla con el Play detenido y sin sesión no altera el estado ni el mensaje que luego fija cada llamador.
- No se añaden preferencias, ventanas, dependencias ni símbolos ABI. La sesión descartada nunca se guarda automáticamente.

## Consecuencias

- Una grabación o reproducción de una escena no puede filtrarse a otra aunque se abra en la misma sesión del editor.
- Las incidencias `Preview` desaparecen al cambiar de escena, igual que los filtros y el resto del estado transitorio.
- Tests headless pueden comprobar el descarte sin abrir ventanas ni tocar ficheros del usuario.
