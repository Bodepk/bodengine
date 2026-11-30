# ADR-090: Primera partición de `app.rs`: helpers puros (E78)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-058](ADR-058-cierre-informe-tecnico.md) (deuda diferida), [ADR-089](ADR-089-cierre-fase-8.md) (fase anterior)

## Contexto

`crates/lunar_editor_ui/src/app.rs` supera las 4.000 líneas. ADR-058 difirió su partición por alto riesgo de regresión en la GUI y ADR-084/089 la mantuvieron fuera de la Fase 8. El usuario ha decidido retomarla ahora. El análisis del archivo muestra que el riesgo no es uniforme: `try_apply`, `undo`/`redo`, el ciclo de escena y `draw()` forman un núcleo fuertemente acoplado, mientras que existen helpers puros sin `self`, sin GUI y sin preferencias que pueden salir primero.

## Decisión

- E78 extrae dos helpers puros, sin cambiar ninguna firma observable:
  - `sidecar_path(scene, name)` pasa a `scripts.rs` como `pub(crate) fn sidecar_path`.
  - `describe_guid_changes(rewritten, broken)` pasa a `guids.rs` como `pub(crate) fn describe_guid_changes`.
- Se eliminan los cuerpos de `impl EditorApp` y se sustituyen sus nueve y seis llamadas internas por llamadas directas a los módulos. No se añaden delegados: eran métodos privados sin llamadores fuera de `app.rs`.
- Los métodos `pub(crate)` que sí son usados por otros módulos conservarán su firma; cuando se extraigan en cortes posteriores se dejará un delegado de una línea en `EditorApp`.
- Se duplican tests puros en los módulos destino; los tests originales de `app.rs` permanecen como red de seguridad.
- El núcleo (`try_apply`, `undo`/`redo`, ciclo de escena, input y `draw()`) no se toca en este corte.
- Sin GPU, hilos, dependencias nuevas ni enlace a `lunar_bridge`. La mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply`. ABI `0.2.0`, esquema v2 y preferencias intactos.

## Consecuencias

- `app.rs` pierde su primera porción de lógica sin cambiar el comportamiento de la GUI ni la API de los módulos hermanos.
- Queda establecido el patrón para los siguientes cortes: preferencias (E79), selección/comandos de entidad (E80), sidecars (E81), assets/GUID (E82), play/replay (E83), dejando el núcleo para el final.
- Cada corte posterior exigirá su propia ADR y la verificación completa antes del commit.
