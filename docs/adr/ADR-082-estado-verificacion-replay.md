# ADR-082: Estado de verificación del replay en la sesión y el HUD (E71)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-068](ADR-068-hud-diagnostico-preview.md) (HUD), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (verificación por hash), [ADR-078](ADR-078-fase-7-fiabilidad-replay.md)

## Contexto

Al terminar una reproducción, `EditorApp` compara el `state_hash()` de la sesión con la huella de la cabecera y escribe «Replay verificado» o «Replay divergente» en el canal de estado ([ADR-070](ADR-070-importacion-reproduccion-preview.md)). Ese mensaje desaparece en cuanto llega otro evento y el HUD solo muestra la huella calculada ([ADR-068](ADR-068-hud-diagnostico-preview.md)), así que no hay forma de saber de un vistazo si la última reproducción coincidió.

## Decisión

- `play::PreviewVerification` modela `Pending`, `Verified { expected, actual }` y `Divergent { expected, actual }` con `PartialEq` y `Default` para poder compararlo en tests sin GUI.
- `EditorApp` guarda el último estado en `preview_verification`. Se reinicia a `Pending` al empezar un Play, cargar un replay, detener o cambiar de escena, y se fija al terminar la reproducción con los dos hashes.
- `preview status` añade una línea con el estado y los hashes; el HUD de los viewports 2D y 3D añade otra línea con la misma información abreviada. La comparación real sigue siendo la de E61: no se cambia el algoritmo ni el contrato de frames.
- No se añade ventana, preferencia, dependencia ni símbolo ABI. Las incidencias `Preview` siguen publicándose igual que antes.

## Consecuencias

- El resultado de la verificación sobrevive al mensaje de estado y puede consultarse mientras la escena sigue abierta.
- La divergencia entre huellas es visible en ambos viewports sin abrir el informe de validación.
- Los tests headless pueden comprobar los tres estados del ciclo sin crear ventanas.
