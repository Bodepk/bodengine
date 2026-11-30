# ADR-075: Atajos del ciclo de replay (E65)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-039](ADR-039-consola-comandos-editor.md) (consola), [ADR-063](ADR-063-barra-viewport-iconos-ayuda.md) (barra compartida), [ADR-073](ADR-073-exportacion-replay-consola.md) (exportación), [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md)

## Contexto

La barra compartida de Play y la consola ya cubren grabar, exportar, validar, reproducir y detener. El teclado solo tiene `Espacio` para alternar juego/pausa y `Esc` para detener ([ADR-063](ADR-063-barra-viewport-iconos-ayuda.md)). Repetir los otros tres accesos con `Ctrl+Mayús` no abre ventanas ni cambia preferencias y hace el ciclo utilizable sin ratón.

## Decisión

- `ShortcutKeys`/`ShortcutActions` ganan tres acciones: `export_preview` (`Ctrl+Mayús+E`), `replay_preview` (`Ctrl+Mayús+R`) y `validate_preview` (`Ctrl+Mayús+V`). Todas exigen `command && shift` y se resuelven en `shortcuts::resolve`, con tests de exclusión.
- Los atajos llaman respectivamente a `EditorApp::export_preview_replay()`, `EditorApp::load_preview_replay(None)` y `EditorApp::validate_preview_replay()`. No duplican lógica de ficheros ni de validación: comparten el camino de la consola y el botón.
- Se ignoran cuando la consola u otro control de texto quiere el teclado, igual que el resto de atajos globales. No se registra ninguna combinación que colisione con guardar como (`Ctrl+Mayús+S`) o rehacer (`Ctrl+Mayús+Z`).
- No se añade una ventana de ayuda ni una clave en `settings.txt`: las etiquetas y los hovers de la barra siguen siendo la guía visual.

## Consecuencias

- El ciclo completo de replay puede ejecutarse desde el teclado sin perder el estado del documento.
- La resolución de atajos sigue siendo una función pura y testeable sin GUI.
- La ABI, el esquema v2 y el stack de dependencias permanecen intactos.
