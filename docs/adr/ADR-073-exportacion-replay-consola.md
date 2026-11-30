# ADR-073: Exportación del replay desde la consola (E63)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-069](ADR-069-exportacion-replay-preview.md) (exportación del Play), [ADR-071](ADR-071-comandos-preview-y-validacion.md) (comandos `preview`), [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md) (Fase 6)

## Contexto

ADR-069 previó exponer `EditorApp::export_preview_replay()` para usar desde la GUI y desde la consola en E62. La implementación de E60 dejó la escritura en `preview_io::export_replay` y el botón de la barra de Play como único acceso; E62 añadió `status`, `record`, `replay`, `validate` y `stop`, pero no `export`. La asimetría impide cerrar el ciclo grabar→exportar sin ratón.

## Decisión

- `preview_io::export_replay_to(app)` devuelve `Result<(PathBuf, usize), String>` con la ruta escrita y el número de frames. Conserva las reglas de ADR-069: requiere sesión activa con frames, congela la grabación con `end_recording()`, calcula el hash desde `state_hash()` y elige un nombre nuevo con `export_path`.
- `preview_io::export_replay(app)` pasa a ser un envoltorio que traduce ese resultado al canal de estado, para que el botón existente no cambie de comportamiento.
- `EditorApp::export_preview_replay()` es el acceso público del crate: llama al mismo camino, escribe el estado y devuelve el mensaje para la consola y los atajos. No hay una segunda implementación de escritura.
- La consola acepta `preview export` sin argumentos: exporta junto a la escena activa con nombre único y nunca sobrescribe. Si no hay sesión o no hay frames, devuelve un error accionable y no toca ningún fichero.
- La ABI C++ `0.2.0`, el esquema v2, las dependencias y las preferencias no cambian. `editor_ui` sigue sin enlazar `lunar_bridge`.

## Consecuencias

- Grabar y exportar se pueden encadenar desde la consola y desde futuros atajos con una sola implementación.
- El botón «Guardar replay» y el comando comparten ruta, formato, hash y política de no sobrescritura.
- Una exportación fallida deja la grabación en memoria y el documento intacto.
