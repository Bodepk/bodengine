# ADR-066: Fase 5 del editor — conexión observacional del Play

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-059](ADR-059-fase-4-alcance.md) (Fase 4), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-028](ADR-028-diagnostics-replay.md) (replay y estado), [ADR-029](ADR-029-release-0-2-0.md) (ABI `0.2.0`), [ADR-048](ADR-048-fuera-fase-shaders-gpu.md) (GPU fuera de fase)
- Supersede: nada. Amplía el editor después de cerrar `H22` con E57.

## Contexto

E57 cerró la Fase 4 con un contrato determinista en `lunar_editor`: `PreviewInput`, `PreviewFrame`, `PreviewSession` y `state_hash()` ([ADR-065](ADR-065-preview-contrato-bridge.md)). El Play de `editor_ui` ya habla ese lenguaje sin enlazar `lunar_bridge`, sin GPU, hilos ni dependencias nuevas. Falta demostrar que el contrato es realmente reutilizable por la bridge y dar al usuario herramientas para observar, guardar y recuperar una sesión de juego.

La bridge ya tiene `ReplayFrameCpp`, `load_replay_frames()` y `state_hash()` con la misma forma de POD y hashing ([ADR-028](ADR-028-diagnostics-replay.md)). La separación elegida en E57 permite acercar los dos mundos sin mover la GUI hacia `lunar_bridge` ni tocar la ABI C++.

## Decisión

- Se define la **Fase 5 del editor** como cinco hitos incrementales, cada uno con ADR previa, commit Conventional Commits y verificación completa:
  - **E58**: adaptador Rust de frames entre `lunar_editor::preview` y `ReplayFrameCpp`, sin símbolos ABI nuevos (ADR-067).
  - **E59**: panel de diagnóstico del Play con frames, substeps y `state_hash()`, sin windows ni preferencias nuevas (ADR-068).
  - **E60**: exportación de la grabación del Play a `<escena>.preview.txt`, texto plano determinista y con nombre único, sin sobrescribir (ADR-069).
  - **E61**: importación de ese fichero y reproducción determinista desde la instantánea de la escena (ADR-070).
  - **E62**: comandos de consola `preview` y validación del fichero, además del cierre documental de la fase (ADR-071).
- El contrato de E57 sigue siendo la única fuente de verdad de la simulación del editor. La bridge solo recibe conversiones del mismo POD; no se enlaza desde `editor_ui`, no se abre `run()` ni `flush_render()`, no se crean hilos y no se añaden dependencias.
- La ABI C++ `0.2.0` con `ExactVersion`, el esquema v2 y las firmas/POD existentes permanecen intactos ([ADR-029](ADR-029-release-0-2-0.md)). Las funciones nuevas de E58 son helpers Rust dentro de `lunar_bridge`, no methods de `#[cxx::bridge]`.
- Los ficheros `.preview.txt` son artefactos de diagnóstico, no datos de escena: no entran en `EditorDocument`, no cambian el esquema v2, no se cargan automáticamente con la escena y no participan en undo/redo. Se escriben con nombre único cuando el destino existe, como el informe de [ADR-062](ADR-062-validacion-accionable.md).
- Toda mutación de escena sigue pasando por `EditorDocument::apply`/`EditorApp::apply`. Las acciones de preview (grabar, exportar, importar, reproducir, detener) solo tocan la sesión y sus ficheros de diagnóstico.
- `H23` se marca como completada solo cuando E58–E62 estén cerrados y verificados; hasta entonces `README.md` muestra el avance parcial.

## Consecuencias

- La compatibilidad con la bridge deja de ser solo documental: E58 demuestra que los frames del editor entran por la API existente de la bridge sin tocar C++.
- El usuario puede inspeccionar y transportar una sesión de Play entre ejecuciones del editor, dentro del determinismo acotado de la misma compilación y plataforma.
- La fase no habilita render GPU, audio, ventanas de runtime, scripts C++ nuevos ni consumo en runtime de la UI editor-owned de E56; esas decisiones requieren sus propias ADR.
- Cada hito mantiene la auditoría headless y los gates de árbol como red de seguridad; la GUI sigue siendo solo `egui`/`eframe` 0.37 sobre `winit`.
