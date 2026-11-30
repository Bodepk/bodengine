# ADR-070: Importación y reproducción del replay del Play (E61)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-020](ADR-020-visual-editor.md) (explorador integrado), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5), [ADR-069](ADR-069-exportacion-replay-preview.md) (exportación)
- Supersede: nada. Añade importación de un artefacto de diagnóstico.

## Contexto

E60 escribe grabaciones del Play en `<escena>.preview.txt` con los siete campos del POD de la bridge y un hash de cabecera ([ADR-069](ADR-069-exportacion-replay-preview.md)). El codec ya sabe parsearlas con tolerancia a comentarios y errores localizados, pero el editor todavía no puede volver a cargarlas. Sin importación, el formato no cierra el ciclo entre ejecuciones.

El editor ya tiene un explorador integrado sin diálogo nativo ni dependencias nuevas ([ADR-020](ADR-020-visual-editor.md)). Su filtro solo acepta `.json`, así que hay que especializarlo para `.preview.txt` y `.preview-N.txt` sin cambiar el flujo de escenas. La Fase 5 prohíbe mezclar estos ficheros con los datos de escena y exige que reproduzcan desde la instantánea de la escena actual ([ADR-066](ADR-066-fase-5-conexion-observacional.md)).

## Decisión

- `PickerMode::OpenPreview` añade una tercera modalidad al explorador existente. Lista carpetas y ficheros `.preview.txt`/`.preview-N.txt`, usa el mismo cuadro de texto y el mismo botón «Aceptar», y no altera los modos `Open`/`Save` de escenas. El nombre propuesto por defecto se deriva de la escena activa.
- `EditorApp::import_preview_replay()` lee la ruta elegida, llama a `preview_io::parse`, rechaza la operación si hay errores de parseo o no hay frames, y crea una `PreviewSession` nueva desde la escena actual del documento. Nunca abre ni guarda escenas y no registra comandos de edición.
- La sesión importada carga los frames con `load_frames()` y entra en reproducción con `start_replay()`. El reloj sigue siendo manual: `tick_play()` pasa el frame calculado, pero `PreviewSession::step()` consume el frame grabado, por lo que la secuencia es idéntica a la original. La reproducción avanza en el mismo hilo de la GUI y termina cuando se agotan los frames.
- Si la cabecera trae `# hash`, se guarda como huella esperada. Al terminar la reproducción se compara con `state_hash()` de la sesión y se informa de coincidencia o divergencia por el canal de estado. No se modifica la escena aunque haya divergencia.
- El botón «Cargar replay» se añade a la barra compartida de Play y solo aparece con la reproducción detenida. Detener, empezar un Play normal o cargar otra escena descarta la huella esperada. No se añade ventana, preferencia ni dependencia: se reutiliza el explorador y el HUD de E59/E60.
- Los errores de lectura o parseo se muestran como errores de estado, con las primeras incidencias y el número total; la sesión anterior queda intacta si la importación falla.

## Consecuencias

- Una grabación exportada se puede reproducir exactamente en el mismo build y plataforma, partiendo de la escena actual y sin tocar el documento.
- El Pipeline de validación de E62 podrá reutilizar los errores del codec como categoría `Preview`.
- La compatibilidad con la bridge se mantiene de contrato: los frames importados tienen la misma forma que `ReplayFrameCpp`, pero `editor_ui` sigue sin enlazar `lunar_bridge`.
- La huella solo demuestra igualdad dentro del determinismo ya acotado por ADR-028/058; no implica portabilidad entre compilaciones ni plataformas.
