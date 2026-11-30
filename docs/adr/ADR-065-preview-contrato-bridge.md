# ADR-065: Contrato de vista previa compatible con la bridge (E57)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-028](ADR-028-diagnostics-replay.md) (replay y hashes), [ADR-029](ADR-029-release-0-2-0.md) (ABI `0.2.0`), [ADR-048](ADR-048-fuera-fase-shaders-gpu.md) (GPU fuera de fase), [ADR-057](ADR-057-api-fisica-y-guardado-editor.md) (historial y guardado), [ADR-058](ADR-058-cierre-informe-tecnico.md) (determinismo acotado), [ADR-059](ADR-059-fase-4-alcance.md) (E57), [ADR-063](ADR-063-barra-viewport-iconos-ayuda.md) (controles compartidos)
- Supersede: nada. Cierra E57 y completa la Fase 4 del editor sin tocar el esquema v2 ni la ABI C++ `0.2.0`.

## Contexto

[ADR-059](ADR-059-fase-4-alcance.md) define E57 como «evolución del Play actual (`play.rs`) hacia una vista previa conectada a la bridge, sin GPU ni hilos nuevos». El Play actual es una simulación local en `crates/lunar_editor_ui/src/play.rs`: integra gravedad vertical sobre entidades con `Collider2D` dinámico y escribe posiciones en un mapa `preview` que consumen el lienzo 2D y la vista 3D. Nunca muta el documento, bloquea la edición mientras juega y descarta la vista previa al detener.

La bridge ya expone un contrato headless útil para este fin: `new_engine`/`new_game_engine`, reloj manual con `tick(elapsed_ns)`, input inyectado, `ReplayFrameCpp`, `FrameStats` y `state_hash()` ([ADR-028](ADR-028-diagnostics-replay.md)). Sin embargo, `lunar_bridge` depende de `lunar_platform(render)`, `lunar_render`, física, audio y assets, y `editor_ui` tiene prohibido añadir dependencias. Enlazar la bridge desde la GUI rompería literalmente el límite de la Fase 4 y arrastraría capacidades GPU a un editor que [ADR-048](ADR-048-fuera-fase-shaders-gpu.md) mantiene fuera de fase.

La opción acordada es un **contrato sin enlace**: la lógica determinista vive en `lunar_editor`, que es una dependencia ya permitida de `editor_ui` y de la propia bridge. Así el Play puede hablar el mismo lenguaje de frames, input, reloj manual y huella de estado sin crear ventanas, dispositivos GPU, hilos ni símbolos ABI nuevos.

## Decisión

- Se añade el módulo `preview` en `lunar_editor` con un contrato puro y sin dependencias nuevas:
  - `PreviewInput` conserva máscaras de teclado (`bit = code - 1`, códigos `1..=9` de la bridge), ratón (`bit = button - 1`, botones `1..=5`), cursor y scroll.
  - `PreviewFrame` es el POD equivalente a `ReplayFrameCpp`: `elapsed_ns`, `keys`, `mouse`, `cursor_x`, `cursor_y`, `scroll_x` y `scroll_y`. Solo se aceptan frames con cursor y scroll finitos, igual que `load_replay_frames` en [ADR-028](ADR-028-diagnostics-replay.md).
  - `PreviewSession` captura una instantánea de la escena, deriva los ids dinámicos y el suelo, y avanza con reloj manual de paso fijo: `16_666_667` ns por substep y hasta 5 substeps por frame, los mismos valores que `lunar_core::FIXED_DT`/`MAX_SUBSTEPS`. El editor sigue limitando el `dt` entrante a `1/15` s para evitar tirones, como ya hacía el Play actual.
  - `PreviewStep` devuelve las transformaciones resultantes, `substeps` y `alpha`; la sesión nunca escribe en `EditorDocument`.
  - La sesión registra frames con tope acotado, permite cargarlos, iniciar/detener una reproducción y reiniciar el estado desde la instantánea. Durante la reproducción el frame entrante se ignora y se consume el grabado, como `start_replay_playback()`.
  - `state_hash()` usa FNV-1a 64 con semilla `0xcbf29ce484222325` sobre contadores, input, substeps, tiempo descartado, estados ordenados por id y el JSON canónico de la escena. Es la misma forma de hashing que [ADR-028](ADR-028-diagnostics-replay.md), con bits `f32`; no promete igualdad numérica con la bridge porque la integración local no es Rapier. El determinismo queda acotado a la misma compilación y plataforma, según [ADR-058](ADR-058-cierre-informe-tecnico.md).
- `crates/lunar_editor_ui/src/play.rs` pasa a ser un adaptador delgado: mantiene `PlayState` y sus etiquetas, traduce el input de `egui` a `PreviewInput` con los códigos de la bridge y entrega cada frame a `PreviewSession`. `EditorApp` sustituye velocidades, suelo e instantánea dispersos por una única sesión; `preview` sigue siendo el mapa de transformaciones que dibujan ambos viewports.
- El input se captura solo mientras la sesión está en juego, desde el `Context` que ya posee `draw()`, sin hooks globales ni hilos. `Espacio` y `Esc` conservan su comportamiento de [ADR-063](ADR-063-barra-viewport-iconos-ayuda.md): alternar juego/pausa y detener.
- `Stop` descarta la sesión y la vista previa. La instantánea solo se reinserta en el documento si algo la modificó fuera del contrato, igual que en el Play actual, de modo que el historial de undo/redo no se ensucia en el camino normal. Toda mutación real sigue pasando por `EditorDocument::apply`/`EditorApp::apply` ([ADR-059](ADR-059-fase-4-alcance.md), [ADR-057](ADR-057-api-fisica-y-guardado-editor.md)).
- No se enlaza `lunar_bridge` desde `editor_ui`, no se añaden dependencias en ningún manifiesto, no se abre ventana ni dispositivo, no se crean hilos y no se llama a `run()` ni `flush_render()`. La ABI C++ `0.2.0` con `ExactVersion` y el esquema v2 siguen intactos ([ADR-029](ADR-029-release-0-2-0.md)).
- La compatibilidad se demuestra con tests headless: mismos códigos de frame, validación de frames finitos, reproducibilidad del hash desde la misma sesión y desde frames cargados, congelación en pausa, sin mutación de escena y conservación del historial al detener.

## Consecuencias

- E57 cierra la Fase 4: `H22` pasa a completada cuando toda la verificación esté en verde.
- La vista previa ya no es una simulación aislada del editor: expone un contrato que la bridge puede reutilizar sin cambiar su ABI ni arrastrar `egui` al motor.
- El enlace real entre `editor_ui` y la bridge queda como decisión futura; E57 no lo activa ni lo promete. La continuación observacional se define en [ADR-066](ADR-066-fase-5-conexion-observacional.md).
- La entrada y los frames quedan disponibles para diagnóstico y replay dentro del editor, pero la física del preview sigue siendo la integración vertical acotada de siempre: no aparece Rapier, audio ni render en la GUI.
- La huella de estado es comparable entre ejecuciones equivalentes del contrato, no entre motores distintos; cualquier comparación con la bridge debe hacerse por forma de contrato, no por valor absoluto.
