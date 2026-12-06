# ADR-120: Cierre de la Fase 12 del editor (E107)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-115](ADR-115-fase-12-productividad-editor.md) (Fase 12), [ADR-116](ADR-116-ocultar-bloquear-entidades.md) (E103), [ADR-117](ADR-117-alinear-distribuir-seleccion.md) (E104), [ADR-118](ADR-118-autoguardado-recuperacion.md) (E105), [ADR-119](ADR-119-reparacion-dependencias-assets.md) (E106)

## Contexto

Con E103–E106 implementados y verificados, falta el cierre documental de la Fase 12: el README debe reflejar los hitos terminados y el CHANGELOG debe resumir las decisiones y los cambios. El cierre no introduce código nuevo ni modifica el formato de escenas, la ABI C++ o las dependencias aprobadas.

## Decisión

- E107 actualiza `README.md` y `CHANGELOG.md`: `H45` a `H49` quedan marcadas como completadas, el estado global pasa a **H0 a H49**, la Fase 12 se declara cerrada y el resumen enlaza ADR-116…119.
- Se registra ADR-120 como cierre de la fase y se corrige el enlace roto de ADR-117 hacia el ADR-045 real (`ADR-045-historial-editor.md`).
- Se ejecuta la verificación reproducible disponible en este checkout: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, la auditoría headless de `lunar_editor_ui`, `cargo check -p lunar --all-features`, el build de `lunar_editor_ui` y la comprobación de enlaces locales de los ADR.
- Se comprueba que el árbol queda limpio tras el commit salvo los archivos del usuario ya modificados o sin seguimiento, y que `scene.json` y `examples/sprite_platformer/assets/platformer.scene.json` conservan sus hashes.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2, los POD, los sidecars existentes y las dependencias del workspace permanecen intactos.

## Consecuencias

- El roadmap y el registro de decisiones reflejan la Fase 12 terminada sin ambigüedad.
- La siguiente fase parte de un árbol limpio y de una red de seguridad verde; cualquier trabajo nuevo vuelve a exigir ADR previa.
- No se crea una release nueva en este hito: el cierre es documental y de verificación.
