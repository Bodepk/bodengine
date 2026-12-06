# ADR-126: Cierre de la Fase 13 del editor (E112)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-121](ADR-121-fase-13-editor-ui-prefabs.md) (Fase 13), [ADR-122](ADR-122-reparacion-prefabs.md) (E108), [ADR-123](ADR-123-seleccion-multiple-ui.md) (E109), [ADR-124](ADR-124-manipulacion-directa-ui.md) (E110), [ADR-125](ADR-125-autoguardado-configurable.md) (E111)

## Contexto

Con E108–E111 implementados y verificados, falta el cierre documental de la Fase 13: el README debe reflejar los hitos terminados y el CHANGELOG debe resumir las decisiones y los cambios. El cierre no introduce código nuevo ni modifica el formato de escenas, `ui.map.txt`, el paquete de recuperación, la ABI C++ o las dependencias aprobadas.

## Decisión

- E112 actualiza `README.md` y `CHANGELOG.md`: `H50` a `H54` quedan marcadas como completadas, el estado global pasa a **H0 a H54**, la Fase 13 se declara cerrada y el resumen enlaza ADR-122…125.
- Se registra ADR-126 como cierre de la fase y se añade al índice de ADR.
- Se ejecuta la verificación reproducible disponible en este checkout: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, la auditoría headless de `lunar_editor_ui`, `cargo check -p lunar --all-features`, el build de `lunar_editor_ui` y la comprobación de enlaces locales de los ADR y documentos.
- El gate externo `h20_tree_gates.ps1` no está presente en este checkout y el binario `cargo audit` no está instalado; no se simulan sus resultados. La cobertura disponible se limita a la auditoría headless y a la verificación del workspace.
- No hay un `scene.json` en la raíz del repositorio; se comprueba el hash de `examples/sprite_platformer/assets/platformer.scene.json`.
- La ABI C++ `0.2.0`, el header, `ExactVersion`, el esquema v2, los POD, los sidecars existentes, el formato de `ui.map.txt` y las dependencias del workspace permanecen intactos.

## Consecuencias

- El roadmap y el registro de decisiones reflejan la Fase 13 terminada sin ambigüedad.
- La siguiente fase parte de un árbol limpio y de una red de seguridad verde; cualquier trabajo nuevo vuelve a exigir ADR previa.
- No se crea una release nueva en este hito: el cierre es documental y de verificación.
