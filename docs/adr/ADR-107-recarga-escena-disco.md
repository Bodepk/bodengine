# ADR-107: Recarga de la escena desde disco (E96)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-103](ADR-103-fase-10-flujo-escenas-animacion.md) (Fase 10), [ADR-098](ADR-098-particion-app-rs-draw-scene-io.md) (ciclo de escena), [ADR-057](ADR-057-api-fisica-y-guardado-editor.md) (guardado atómico), [ADR-020](ADR-020-editor-ui.md) (editor GUI)

## Contexto

El editor puede abrir otra escena o crear una nueva, pero no volver a leer la escena actual desde disco. Si el JSON cambia por fuera del editor —otra herramienta, un script o una copia restaurada— la única salida es abrir la misma ruta desde el diálogo o reiniciar. Hace falta una recarga explícita que respete los cambios sin guardar y que no escriba nada por su cuenta.

## Decisión

- `PendingAction` gana la variante `Reload`. `EditorApp::request_reload()` comprueba el bloqueo de Play y, si el documento tiene cambios sin guardar, abre el diálogo existente de **Cambios sin guardar** con la acción «recargar la escena desde disco». Guardar y continuar guarda primero y luego recarga; no guardar descarta los cambios en memoria y recarga; cancelar no hace nada.
- `EditorApp::reload_document()` lee la ruta actual con `EditorDocument::load_from_path` y, solo si la lectura es correcta, instala el documento con el estado «Recargada». Una lectura fallida deja intacto el documento en memoria y muestra el error.
- La instalación de un documento se centraliza en un helper compartido por abrir, cargar desde consola y recargar: actualiza ruta, selección, revisión, sidecars, GUIDs y rutas de assets. Abrir y cargar desde consola siguen recordando la ruta en `recent.txt` y actualizando la ruta de replay; recargar no escribe en recientes ni cambia la ruta de replay.
- La recarga descarta el Play y la vista previa en memoria, limpia la selección y el historial de undo/redo, y vuelve a leer los cinco sidecars. No guarda, no crea `.meta` y no escribe en la escena ni en sus sidecars.
- El menú **Archivo** añade **Recargar desde disco**. No se añade atajo nuevo para no ampliar la tabla de `shortcuts.rs`.
- Se cubre con tests la etiqueta de la acción pendiente, el aviso con cambios sin guardar y la sustitución del documento por la versión del disco.

## Consecuencias

- El usuario puede sincronizar el editor con cambios externos sin cerrar la ventana ni perder la ruta actual.
- La recarga es una operación de lectura explícita; ninguna ruta del flujo escribe en archivos del usuario sin una acción de guardado previa.
- El documento recargado empieza con historial vacío, coherente con abrir una escena desde cero.
