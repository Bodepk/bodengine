# ADR-119: Reparación de dependencias de assets y GUIDs (E106)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-115](ADR-115-fase-12-productividad-editor.md) (Fase 12), [ADR-008](ADR-008-scenes.md) (formato de escenas), [ADR-020](ADR-020-visual-editor.md) (content browser), [ADR-027](ADR-027-scene-v2-sprites.md) (escenas v2), [ADR-034](ADR-034-guids-assets-editor.md) (GUIDs de assets), [ADR-036](ADR-036-import-options-reimport.md) (reimportado), [ADR-046](ADR-046-validacion-escena-editor.md) (validación de escena)

## Contexto

La validación informa de referencias rotas en componentes y en el documento de UI, pero no ofrece ninguna forma de repararlas. Además, los `.meta` ausentes solo se crean al recargar el content browser: una escena puede apuntar a una ruta que ya no existe aunque el asset se haya movido, y el usuario no tiene una acción explícita para reconstruir el índice de GUIDs y aplicar los alias sin recargar toda la biblioteca.

La Fase 12 pide reparar dependencias de assets y GUIDs sin tocar el esquema v2, la ABI C++ ni los archivos originales de forma silenciosa. El editor no puede adivinar qué asset sustituye a una referencia rota, no puede descartar una ruta sin consentimiento y no puede añadir dependencias, hilos ni enlazar `lunar_bridge` o `lunar_render`.

## Decisión

- Un módulo `repair` del editor detecta de forma pura las dependencias rotas de la escena abierta y del documento de UI, y expone acciones explícitas para repararlas. No hay reparación automática al abrir, validar o guardar.
- Se consideran dependencias rotas las rutas de `Component::Mesh`, `Image`, `Sprite` y `Audio` que no existen en la biblioteca cargada ni resuelven a una ruta actual por GUID, y los `asset_guid` de widgets de UI que no pertenecen al índice. Se usa el mismo criterio de existencia que la validación. Las plantillas de prefab no se editan en este hito: las instancias de la escena sí, porque son entidades normales.
- Las dependencias se agrupan por tipo de asset y referencia rota. Un grupo puede afectar a varias entidades o widgets y todas sus apariciones se reparan juntas.
- La ventana de validación muestra una sección «Dependencias rotas» con un selector de reemplazo por grupo. Los candidatos son assets de la biblioteca del mismo tipo que la dependencia (imagen, audio o malla); para un `asset_guid` de UI solo se ofrecen imágenes con GUID conocido. Sin una elección válida la acción «Reparar» no se habilita.
- Cada reparación de escena sustituye todas las apariciones del grupo en un único `EditorCommand::SetComponents`, reutilizando `guids::with_asset_path`, de modo que conserva el resto de campos del componente y produce un solo paso de undo. Una entidad bloqueada cancela el lote completo y se informa en la barra de estado.
- Cada reparación de UI cambia el `asset_guid` de todos los widgets del grupo en una copia del documento y la envía con `EditorApp::commit_ui` como un único `EditorCommand::UiEdit`, conservando undo/redo y el guardado del sidecar `ui.map.txt`.
- «Reparar todas» aplica en orden los grupos con reemplazo elegido. Cada grupo conserva su propia atomicidad y su propio paso de undo; un grupo inválido no impide intentar los demás y el estado final resume reparados y fallidos.
- Tras una reparación o una revisión de GUIDs se recalcula el informe de validación con el estado actual, sin abrir ni cerrar ventanas ni tocar la escena por una vía distinta a los comandos.
- La acción «Revisar GUIDs» escanea la biblioteca cargada, crea los `.meta` ausentes, reescribe `guid_index.txt` con el índice estable y aplica los alias de rutas movidas mediante `rewrite_paths`, también en un solo `SetComponents`. No borra `.meta`, no reasigna GUIDs existentes y no elimina alias. Es la vía explícita para reconstruir GUIDs sin recargar texturas ni opciones de importación.
- Las elecciones de reemplazo son estado efímero del editor y no se escriben en preferencias ni en sidecars. Tras una reparación o una revisión de GUIDs se descartan las elecciones que ya no correspondan.
- No cambian la ABI C++ `0.2.0`, el esquema v2, los POD, los sidecars existentes, las dependencias ni las features de los gates. `editor_ui` sigue sin GPU, hilos, `lunar_bridge` ni `lunar_render`.

## Consecuencias

- El usuario puede reconstruir el índice de GUIDs y reemplazar referencias rotas con un asset existente de forma explícita, verificable y deshacible.
- El editor no inventa sustituciones ni modifica archivos del proyecto fuera de `.meta` e `guid_index.txt` cuando el usuario pide revisar GUIDs; las reparaciones de escena y UI solo viven en el documento y se persisten con el guardado normal.
- Las plantillas de prefab sin instancias siguen fuera de alcance; ampliarlas exigiría editar definiciones de plantilla y queda para una fase posterior.
- Los tests cubren la detección de rutas y GUIDs rotos, el filtrado de candidatos, la reparación agrupada de escena y UI, el respeto al bloqueo, la revisión de `.meta`/índice y la ausencia de reparaciones silenciosas.
