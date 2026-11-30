# ADR-076: Soltar un replay en el editor (E66)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-020](ADR-020-visual-editor.md) (explorador integrado), [ADR-038](ADR-038-content-browser-vistas-dnd.md) (arrastrar assets), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (importación), [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md)

## Contexto

El editor acepta arrastrar assets desde su content browser ([ADR-038](ADR-038-content-browser-vistas-dnd.md)) y abrir replays con el explorador integrado ([ADR-020](ADR-020-visual-editor.md), [ADR-070](ADR-070-importacion-reproduccion-preview.md)). No acepta, en cambio, los archivos que el sistema operativo suelta sobre la ventana. Añadir ese camino para `.preview.txt` acerca el artefacto de diagnóstico al flujo normal del usuario sin diálogo nativo.

## Decisión

- Durante el update de `EditorApp` se leen los ficheros soltados por `egui`/`winit`. Una función pura `preview_path_from_dropped` selecciona el primero con extensión `.preview.txt` o `.preview-N.txt`, reutilizando `file_picker::is_preview_file`, y devuelve su ruta.
- La ruta encontrada se copia a `preview_path_text` y se delega en `EditorApp::load_preview_replay(None)`. Por tanto se aplican las mismas validaciones, categoría `Preview`, reproducción desde la instantánea y comprobación de hash que en el explorador y la consola.
- Si el Play no está detenido o no hay fichero de replay válido, se ignora el evento y se informa por el canal de estado; los assets arrastrados desde el content browser conservan su payload y prioridad.
- No se consume el payload tipado de assets, no se abre ningún diálogo nativo y no se añaden dependencias. La ABI C++ y el esquema v2 no cambian.

## Consecuencias

- Soltar la grabación exportada sobre el editor reproduce exactamente el mismo fichero que se cargaría con «Cargar replay».
- La pureza de la selección de ruta permite tests headless sin crear ventanas.
- Los ficheros soltados distintos de un replay no alteran la escena ni la sesión.
