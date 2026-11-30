# ADR-092: Partición de `app.rs`: selección y comandos de entidad (E80)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-091](ADR-091-particion-app-rs-preferencias.md) (corte anterior), [ADR-020](ADR-020-visual-editor.md) (editor visual)

## Contexto

E78 y E79 ya sacaron helpers puros y preferencias de `app.rs`. El siguiente bloque con límites claros es la selección compartida (`select_clicked`, `clear_selection`) y los comandos de entidad que solo usan `ensure_editable`, `apply` y `set_status` (borrar, duplicar, copiar, cortar y pegar). Las plantillas y el portapapeles comparten campo privado, pero las operaciones de selección y portapapeles son autocontenidas si se promueve `clipboard` a visibilidad de crate.

## Decisión

- E80 crea `commands.rs` con funciones `pub(crate)` que reciben `&mut EditorApp`: selección (`select_clicked`, `clear_selection`) y comandos de entidad (`delete_selected`, `duplicate_selected`, `copy_selected`, `cut_selected`, `paste_clipboard`, `has_clipboard`).
- `EditorApp` conserva todos los métodos con delegados de una línea; ninguno de sus 40 llamadores cambia.
- El campo `clipboard` pasa de privado a `pub(crate)`; es un cambio de visibilidad sin efecto en comportamiento ni en preferencias.
- Las plantillas (`save_prefab`, `instantiate_prefab`, etc.) y el resto del ciclo de escena permanecen en `app.rs` para un corte posterior.
- Se duplican tests puros de selección en `commands.rs`; los tests originales de `app.rs` siguen intactos.
- La mutación sigue pasando por `EditorApp::apply`/`EditorDocument::apply`, con validación y undo/redo. Sin GPU, hilos, dependencias nuevas ni `lunar_bridge`. ABI y esquema v2 intactos.

## Consecuencias

- La lógica de interacción con entidades deja de vivir en el orquestador sin alterar atajos, ancla de rango ni portapapeles.
- Queda un módulo reutilizable para los comandos que después puedan exponerse en la consola.
- Los siguientes cortes (E81 sidecars, E82 assets/GUID, E83 play/replay) mantienen la verificación completa.
