# ADR-091: Partición de `app.rs`: preferencias (E79)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-090](ADR-090-particion-app-rs-helpers.md) (corte anterior), [ADR-031](ADR-031-preferencias-editor.md) (preferencias)

## Contexto

Tras E78 los helpers puros ya viven en `scripts.rs` y `guids.rs`. El siguiente bloque con acoplamiento bajo es el de preferencias: `EditorApp::editor_settings()` es una proyección de 23 campos todos `pub(crate)`, y `sync_panel_sizes()` solo acota cuatro tamaños con `layout.rs`. Ambos son lógica de `settings.rs` que hoy reside en `app.rs`. `sync_window_flags()` y `remember_preview_path()` tocan estado privado (`persisted_windows`, `preview_path_text`) y conviene dejarlos para un corte posterior.

## Decisión

- E79 mueve a `settings.rs` dos funciones `pub(crate)`:
  - `snapshot(app: &EditorApp) -> EditorSettings`, con el cuerpo exacto de `editor_settings()`.
  - `sync_panel_sizes(app: &mut EditorApp, hierarchy, assets, inspector, console) -> bool`, con el mismo acotamiento y valor de retorno.
- `EditorApp::sync_panel_sizes()` queda como delegado de una línea: sus llamadores no cambian. `EditorApp::editor_settings()` desaparece porque, tras mover `save_settings`, solo lo usaban cuatro tests: esos tests pasan a llamar directamente a `settings::snapshot`.
- `EditorApp::save_settings()` delega en `settings::save` a través de un helper del módulo, sin cambiar su firma ni su política de fallo silencioso.
- `sync_window_flags()` y `remember_preview_path()` permanecen en `app.rs`: dependen de campos privados que se promoverán en otro corte.
- Se duplican en `settings.rs` los tests puros de proyección y acotamiento; los tests de `app.rs` siguen intactos.
- No cambian las claves de `settings.txt`, el orden de dibujo, la ABI `0.2.0` ni las dependencias. Sin GPU, hilos ni `lunar_bridge`.

## Consecuencias

- `app.rs` se reduce otro bloque sin modificar la API observable ni las preferencias del usuario.
- El patrón de «cuerpo en módulo + delegado en `EditorApp`» queda confirmado para los métodos `pub(crate)` usados por otros módulos.
- Los cortes siguientes (E80 selección/comandos, E81 sidecars, E82 assets/GUID, E83 play/replay) seguirán la misma verificación completa.
