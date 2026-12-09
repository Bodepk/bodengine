# ADR-128: Evaluación de animación de sprites en CPU (H55)

- Estado: Aceptada
- Fecha: 2026-12-09
- Relacionada: [ADR-127](ADR-127-fase-14-runtime-datos-sin-gpu.md) (Fase 14), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-060](ADR-060-timeline-editable.md) (timeline), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

`Component::Sprite` (escena v2) ya contiene `SpriteMeta` y `AnimationClip`s, pero no hay una función de runtime que evalúe qué fotograma corresponde a un tiempo dado. La timeline del editor reproduce clips con su propio reloj de GUI; esa semántica no está disponible como lógica pura reutilizable por el runtime ni por la bridge C++.

Se necesita una evaluación determinista, sin GPU, que pueda usarse en tests headless y exponerse después por C++. No debe cambiar el esquema v2 ni la ABI existente.

## Decisión

- La evaluación de animación vive como lógica pura en `lunar_scenes`, junto a los tipos de escena, sin dependencias nuevas ni acceso a reloj del sistema/GPU.
- Se añade una API pura para evaluar un clip:
  - entrada: `SpriteMeta`, `AnimationClip` (o referencia) y tiempo transcurrido en nanosegundos (`u64`) / ticks explícitos;
  - salida: índice de celda (`u32`) y estado `finished` (`bool`).
- Semántica:
  - `fps <= 0.0` o no finito es inválido (rechazado por validación existente; la evaluación devuelve error/`None` ante datos inválidos).
  - `frames` vacío es inválido.
  - Cada frame fuera del rango `0..meta.frame_count()` es inválido.
  - Para `loop == true`, el índice avanza módulo `frames.len()`.
  - Para `loop == false`, el índice se clampa al último frame y `finished == true` cuando el tiempo supera la duración del clip.
  - `t = 0` devuelve el primer frame del clip.
  - La duración de un frame se calcula como `1_000_000_000 / fps` en nanosegundos usando aritmética entera determinista para el avance (sin acumular `f32` frame a frame).
- `lunar_bridge` expondrá una API C++ **aditiva** (nuevos símbolos) para evaluar un clip por datos POD (fps, loop, frames, meta) o por componente de escena cargada, devolviendo un struct POD con `frame` y `finished`. No se modifican firmas ni POD existentes.
- El editor no se refactoriza en este hito para consumir la nueva función (evita riesgo de regresión UI); la paridad se garantiza por tests que cubren los mismos casos de la timeline.

## Consecuencias

- Hay una única semántica de evaluación reusable para runtime, bridge y futuros consumidores.
- Los tests pueden verificar animación sin ventana/GPU, con tiempos explícitos.
- El uso de aritmética entera para el tiempo evita deriva por acumulación flotante.
- Se añade superficie API pequeña en la bridge (aditiva, ABI 0.2.0 compatible).
- Queda fuera: eventos de animación, blending, curvas, reproducción stateful dentro del motor de render y refactor de la timeline del editor.
