# ADR-067: Adaptador Rust de frames entre el preview y la bridge (E58)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-028](ADR-028-diagnostics-replay.md) (`ReplayFrameCpp` y replay), [ADR-029](ADR-029-release-0-2-0.md) (ABI `0.2.0`), [ADR-059](ADR-059-fase-4-alcance.md) (límite de GUI), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de E57), [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5)
- Supersede: nada. Añade helpers Rust en `lunar_bridge`; no toca la ABI C++ ni el esquema v2.

## Contexto

E57 definió `PreviewFrame` en `lunar_editor` con exactamente los campos de `ffi::ReplayFrameCpp`: `elapsed_ns`, máscaras de teclado y ratón, cursor y scroll. La bridge ya puede cargar frames externos con `load_replay_frames()` y comparar estados con `state_hash()` ([ADR-028](ADR-028-diagnostics-replay.md)), pero hoy solo C++ construye esos POD. Falta demostrar desde Rust que el contrato del editor entra por la misma puerta sin convertir la GUI en cliente de la bridge.

`lunar_bridge` ya depende de `lunar_editor`, así que el adaptador no añade aristas ni crates. `editor_ui` no debe ganar `lunar_bridge`: la compatibilidad se prueba en el crate de la bridge, donde ya viven los tests headless del motor.

## Decisión

- Se añade el módulo Rust `preview_adapter` en `lunar_bridge` con dos conversiones puras:
  - `replay_frame_from_preview(PreviewFrame) -> ReplayFrameCpp`.
  - `preview_frame_from_replay(ReplayFrameCpp) -> PreviewFrame`.
- `ReplayFrameCpp` se reexporta en la raíz de `lunar_bridge` únicamente para que las firmas Rust sean nombrables. No se añade ningún `fn` al bloque `#[cxx::bridge]`, no cambia `include/lunar_bridge/game.h`, no aparece un símbolo nuevo en la staticlib y la versión sigue siendo `0.2.0` con `ExactVersion` ([ADR-029](ADR-029-release-0-2-0.md)).
- Las conversiones copian los siete campos sin normalizarlos: los bits `code - 1` y `button - 1`, el tiempo en nanosegundos y los cuatro `f32` se conservan bit a bit. Para ello `lunar_editor::preview` gana un constructor `PreviewFrame::from_parts` y accesores de cursor/scroll; son aditivos, no cambian el contrato ni añaden dependencias. La validación de cursor y scroll finitos sigue siendo responsabilidad de `PreviewFrame::is_finite()` y de `Engine::load_replay_frames()`.
- Se usa el mismo esquema en ambos sentidos para que E60/E61 puedan transportar grabaciones del editor a la bridge y viceversa sin otro formato intermedio.
- Los tests headless de la bridge comprueban ida y vuelta de todos los campos, que `load_replay_frames()` acepta frames convertidos, que un frame con `NaN` se rechaza en ambos lados y que dos motores equivalentes que reproducen la misma secuencia terminan con el mismo `state_hash`. No se abre ventana ni dispositivo: se usa `new_engine` y `tick(elapsed_ns)`.
- `editor_ui` no cambia sus dependencias ni su código de Play en este hito. La conexión sigue siendo de contrato, sin enlace directo ([ADR-065](ADR-065-preview-contrato-bridge.md)).

## Consecuencias

- La bridge puede consumir grabaciones del editor con su API pública existente; un futuro adaptador C++ no necesita nuevos POD.
- El riesgo ABI es nulo: las funciones son Rust-only y no cruzan `cxx`.
- El determinismo observado es el ya acotado por [ADR-028](ADR-028-diagnostics-replay.md) y [ADR-058](ADR-058-cierre-informe-tecnico.md): mismo build y plataforma, con bits `f32` y Rapier sin `enhanced-determinism`.
- E59 podrá mostrar el hash del editor sabiendo que tiene el mismo significado estructural que el de la bridge.
