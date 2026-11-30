# ADR-068: HUD de diagnóstico del Play (E59)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-063](ADR-063-barra-viewport-iconos-ayuda.md) (barra del viewport), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5), [ADR-067](ADR-067-adaptador-frames-bridge.md) (adaptador de frames)
- Supersede: nada. Añade un overlay de solo lectura al editor.

## Contexto

E57 dejó una `PreviewSession` con reloj manual, contadores de frames/ticks/substeps, pérdida de tiempo, último input y `state_hash()` ([ADR-065](ADR-065-preview-contrato-bridge.md)). E58 demostró que esos frames entran en la bridge con el mismo significado ([ADR-067](ADR-067-adaptador-frames-bridge.md)). Sin embargo, el usuario del editor solo ve la etiqueta «En juego» y el movimiento en el lienzo: no puede comprobar de un vistazo si el contrato avanza ni con qué huella.

El viewport ya tiene overlays locales: `ViewportHint::paint` dibuja una caja arriba a la derecha y el texto de cursor abajo a la izquierda, sin ventanas nuevas ([ADR-063](ADR-063-barra-viewport-iconos-ayuda.md)). La Fase 5 prohibió expresamente añadir ventanas o preferencias nuevas ([ADR-066](ADR-066-fase-5-conexion-observacional.md)).

## Decisión

- Se añade `preview_hud` en `viewport_bar.rs`: una función pura que recibe `Option<&PreviewSession>` y pinta, dentro del `Rect` del viewport, un panel compacto arriba a la izquierda con:
  - estado del Play y tiempo simulado (`play_time`),
  - frames, ticks y último `substeps`,
  - frames grabados y estado de grabación/reproducción,
  - `dropped_ns`,
  - máscaras de teclado/ratón y `state_hash()` en hexadecimal.
- El panel se dibuja solo cuando hay sesión; sin sesión no ocupa espacio ni muestra información. Se usa `egui::Painter`, `Color32` y `FontId::proportional` ya disponibles. No es interactivo, no abre `egui::Window`, no añade preferencias ni dependencias.
- Se invoca desde `canvas.rs` y `view3d.rs` justo después de la capa de dibujo del viewport y antes de `ViewportHint::paint`, para que los avisos sigan siendo prioritarios. El texto de cursor existente se mantiene intacto.
- El HUD es observacional: no consulta `lunar_bridge`, no inicia ticks, no muta la sesión y no toca la escena. Toda la información sale de los accesores públicos de `PreviewSession` definidos en E57.

## Consecuencias

- El usuario puede verificar en ambos viewports que la simulación avanza a 60 Hz y que el hash es estable, sin salir del editor ni abrir ventanas.
- Los tests de `viewport_bar.rs` siguen siendo headless: comprueban que el panel se genera solo con sesión y que el texto contiene los contadores y el hash esperados.
- No hay cambios de ABI, esquema, `settings.txt` ni dependencias; el árbol de `editor_ui` se mantiene igual.
- E60 podrá usar el mismo `state_hash()` del HUD como cabecera del fichero de replay.
