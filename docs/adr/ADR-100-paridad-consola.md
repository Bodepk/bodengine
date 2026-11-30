# ADR-100: Paridad de comandos de la consola (E90)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-039](ADR-039-consola-comandos-editor.md) (consola), [ADR-074](ADR-074-descarte-preview-cambio-escena.md) (apertura con cambios sin guardar), [ADR-085](ADR-085-filtro-busqueda-jerarquia.md) (productividad del editor)

## Contexto

La consola del editor permite crear, seleccionar, borrar, leer y escribir campos, guardar, cargar, exportar el informe de validación y controlar el preview. Las operaciones que más se usan desde el menú Editar y desde la jerarquía —deshacer, rehacer, duplicar, copiar, cortar, pegar, cambiar de padre y reordenar— no tienen comando. `load` existe, pero el nombre que usan otros editores es `open`.

Esta asimetría obliga a mezclar ratón y teclado para tareas repetitivas y deja la consola incompleta para automatizar pruebas y flujos headless.

## Decisión

Se añaden estos comandos, con parseo puro, ayuda, autocompletado y ejecución que reutiliza los métodos de `EditorApp`:

| Comando | Uso | Efecto |
| --- | --- | --- |
| `undo` | `undo [n]` | Deshace una operación o hasta dejar `n` pendientes. |
| `redo` | `redo [n]` | Rehace una operación o hasta dejar `n` pendientes. |
| `duplicate` | `duplicate` | Duplica la selección como un solo paso de undo. |
| `copy` | `copy` | Copia la selección al portapapeles en memoria. |
| `cut` | `cut` | Copia y borra la selección como un solo paso. |
| `paste` | `paste` | Pega el portapapeles con ids nuevos. |
| `parent` | `parent <id> <id\|none>` | Cambia el padre de una entidad. |
| `move` | `move <id> <índice>` | Reordena una entidad en la escena. |
| `open` | `open <ruta>` | Abre una escena; si hay cambios sin guardar, pide confirmación como la GUI. |

`undo`/`redo` usan `undo_to`/`redo_to` con el número indicado y, sin argumento, un solo paso. Los comandos que mutan respetan el bloqueo de Play mediante `ensure_editable` y los métodos existentes; no se añade ninguna vía nueva a `EditorDocument`. `open` comparte la implementación de `load`, que se conserva como alias documentado. `parent` y `move` validan los ids y el índice a través de `EditorCommand`.

La ayuda enumera los comandos nuevos y `complete` solo completa prefijos inequívocos, como hasta ahora. Los mensajes de error siguen en español y nombran el uso correcto.

## Consecuencias

- La consola cubre el mismo conjunto de operaciones cotidianas que el menú Editar y la jerarquía.
- No cambian el esquema v2, la ABI, las preferencias ni las dependencias.
- Los comandos nuevos se prueban con parseo y ejecución headless, sin ventana ni GPU.
