# ADR-098: Partición de `app.rs`: dibujo y ciclo de escena (E86–E88)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-090](ADR-090-particion-app-rs-helpers.md) … [ADR-095](ADR-095-particion-app-rs-play-replay.md) (particiones previas), [ADR-061](ADR-061-persistencia-layout-vistas.md) (preferencias de layout), [ADR-064](ADR-064-editor-ui-editor-owned.md) (ventanas auxiliares)

## Contexto

Tras H27, `crates/lunar_editor_ui/src/app.rs` conserva dos responsabilidades que no pertenecen al núcleo transaccional:

1. El ensamblado de la ventana (`draw`, `eframe::App::ui`, `sync_inspector`) y la sincronización de ventanas auxiliares.
2. El ciclo de documento: crear, abrir, guardar, guardar como, recientes, acciones pendientes y los comandos de consola que leen o escriben escenas.

El núcleo transaccional —`try_apply`, undo/redo y la escritura de los cinco sidecars— debe seguir en un único lugar para que ninguna partición abra una vía de mutación sin validación. Mezclar ese núcleo con el dibujo y con la E/S de escenas hace que `app.rs` siga siendo el archivo más grande del crate y dificulta revisar los invariantes.

## Decisión

La Fase 9 particiona `app.rs` en tres subcortes sin cambiar comportamiento ni API pública:

- **E86 — `draw.rs`**: recibe `EditorApp::draw`, la implementación de `eframe::App::ui`, `sync_inspector` y `sync_window_flags`. `draw.rs` solo orquesta paneles, ventanas y el orden de un frame; no muta la escena directamente y sigue llamando a los módulos existentes (`hierarchy`, `assets`, `inspector`, `canvas`, `view3d`, `dialogs`, `status`, `validation`, `history`, `timeline`, `environment`, `ui`).
- **E87 — `scene_io.rs`**: recibe `request_new`, `request_open`, `open_path`, `open_recent`, `begin_save_as`, `begin_picker`, `commit_save_as`, `save`, `save_to`, `console_save`, `console_load`, `save_and_continue`, `discard_and_continue`, `cancel_pending`, `continue_pending`, `remember` y `new_document`. El módulo solo compone lecturas/escrituras de documentos y delega la escritura de sidecars en los métodos existentes.
- **E88 — cierre**: `app.rs` conserva el estado, `try_apply`, undo/redo, la proyección de preferencias, la carga de sidecars y sus escritores; se actualiza el párrafo obsoleto del README sobre la presentación GPU de mallas y se añaden comprobaciones de regresión de los límites de módulo.

Los escritores de sidecars (`write_scripts_for`, `write_materials_for`, `write_lights_for`, `write_environment_for`, `write_ui_for`) pasan a `pub(crate)` para que `scene_io.rs` pueda invocarlos, pero su lógica no se mueve. `PendingAction` y `ComponentEdit` siguen en `app.rs` porque describen estado del documento y del inspector.

## Consecuencias

- `app.rs` queda como estado + núcleo transaccional; el dibujo y la E/S de escenas son revisables por separado.
- No cambian `settings.txt`, el esquema v2, la ABI C++ `0.2.0`, las dependencias ni las features de `lunar_editor_ui`.
- Los tests existentes de la GUI siguen ejecutándose sin ventana real porque `draw` conserva su firma `pub(crate)`.
