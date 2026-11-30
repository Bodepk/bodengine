# ADR-094: Partición de `app.rs`: assets y GUID (E82)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-093](ADR-093-particion-app-rs-sidecars.md) (corte anterior), [ADR-034](ADR-034-guids-assets-editor.md) (GUID de assets)

## Contexto

Tras E81, `app.rs` todavía concentra la coordinación de la biblioteca de assets y del índice de GUIDs. Tres grupos son autocontenidos: (1) refrescar, regenerar y reescribir rutas resueltas por GUID; (2) crear una entidad desde un asset; (3) cargar/guardar opciones del `.meta` y sondear cambios en disco. Los dos últimos solo necesitan promover a visibilidad de crate los campos `asset_options_path` y `reimport`, sin alterar su contenido ni su política.

## Decisión

- E82 mueve a `guids.rs` tres funciones `pub(crate)` que reciben `&mut EditorApp`: `refresh`, `rebuild_for` y `rewrite_paths` (`rebuild` ya existía con firma `(root, entries)` y conserva ese nombre). `EditorApp::refresh_guids`, `rebuild_guids` y `rewrite_asset_paths` quedan como delegados de una línea.
- E82 mueve a `assets.rs` cuatro funciones `pub(crate)`: `create_entity`, `refresh_options`, `save_options` y `tick_reimport`, con las mismas firmas que los métodos actuales. `EditorApp` conserva los delegados `create_entity_from_asset`, `refresh_asset_options`, `save_asset_options` y `tick_reimport`.
- Los campos `asset_options_path` y `reimport` pasan a `pub(crate)`. Es un cambio de visibilidad, sin efecto en el estado persistido ni en el sondeo cooperativo.
- `EditorApp::reload_assets` permanece en `app.rs`: coordina biblioteca, GUIDs, materiales, estado y preferencias, y debe seguir siendo el único punto de entrada de «Recargar».
- Se duplican tests puros de reescritura por GUID y de creación desde asset en los módulos destino; los tests de `app.rs` siguen intactos.
- La mutación de la escena continúa pasando por `EditorApp::apply`/`EditorDocument::apply`; `guids::rebuild` sigue siendo el único camino que crea `.meta` e índice. Sin GPU, hilos, dependencias nuevas ni `lunar_bridge`; ABI `0.2.0` y esquema v2 intactos.

## Consecuencias

- Los módulos `assets.rs` y `guids.rs` pasan a contener toda la lógica de su dominio, incluidas las interacciones con el frente que no requieren campos privados.
- `app.rs` queda reducido a orquestación, ciclo de escena, transacciones multi-sidecar y dibujo.
- El último corte previsto es E83 (play/replay), con la misma verificación completa.
