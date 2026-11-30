# ADR-095: Partición de `app.rs`: play y replay (E83)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-094](ADR-094-particion-app-rs-assets-guid.md) (corte anterior), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de vista previa)

## Contexto

Con E78–E82 fuera, el mayor bloque que queda en `app.rs` es el ciclo de Play y el manejo de replay: captura de input, exportación, validación, carga desde fichero, arranque, pausa, parada, avance de la sesión del contrato y archivos soltados. Es lógica de `play.rs`/`preview_io.rs` que hoy reside en el orquestador. Solo tres campos son privados (`preview_session`, `preview_input` y `expected_preview_hash`); promoverlos a visibilidad de crate basta para mover el bloque sin cambiar el comportamiento.

## Decisión

- E83 mueve a `play.rs` diez operaciones `pub(crate)` que reciben `&mut EditorApp`: captura de input, exportar/validar/importar/cargar replay, arrancar, alternar pausa, detener, avanzar un paso y gestionar archivos soltados.
- `EditorApp` conserva los mismos métodos como delegados de una línea; los dos métodos privados de entrada (`capture_play_input` y `handle_dropped_preview_files`) también delegan. Ninguno de sus llamadores cambia.
- Los campos `preview_session`, `preview_input` y `expected_preview_hash` pasan a `pub(crate)`, y lo mismo `EditorApp::clear_preview_issues`. Es un cambio de visibilidad sin efecto en el contrato ni en el estado persistido.
- Permanecen en `app.rs` los accessors de sesión, `set_preview_issues`, `discard_preview_for_scene_change`, `tick_timeline` y `export_validation_report`: pertenecen al ciclo de escena o a otros dominios.
- Se duplican en `play.rs` tests de arranque/parada y de carga/verificación de replay; los tests de `app.rs` siguen intactos.
- No cambian el contrato `PreviewFrame`/`ReplayFrameCpp`, la ABI C++ `0.2.0`, el esquema v2, las preferencias ni las dependencias. Sin GPU ni hilos.

## Consecuencias

- La partición planificada de `app.rs` queda completa: el orquestador conserva el núcleo (`try_apply`, undo/redo, ciclo de escena, transacciones de sidecars y `draw`) y delega el resto en módulos de dominio.
- `editor_ui` sigue sin enlazar `lunar_bridge`; toda la verificación del replay es Rust puro.
- Tras E83 se cierra H27 con la verificación completa y el informe final del roadmap.
