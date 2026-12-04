# ADR-116: Ocultar y bloquear entidades (E103)

- Estado: Aceptada
- Fecha: 2026-12-04
- Relacionada: [ADR-115](ADR-115-fase-12-productividad-editor.md) (Fase 12), [ADR-008](ADR-008-scenes.md) (formato de escenas), [ADR-019](ADR-019-editor-ui.md) (editor GUI), [ADR-034](ADR-034-guids-assets-editor.md) (sidecars editor-owned)

## Contexto

La jerarquía y los viewports dibujan todas las entidades de la escena. Una entidad de referencia, una luz de edición o un decorado grande pueden estorbar mientras se edita otra cosa, y no hay forma de sacarla de la vista sin borrarla. Tampoco existe protección frente a arrastrar, borrar o reemplazar por accidente una entidad ya terminada.

Añadir campos `hidden` o `locked` a `SceneEntity` cambiaría el esquema v2 y obligaría a migrar escenas y a revisar la ABI. La fase 12 debe resolverlo solo con estado del editor, como ya hacen `scripts.map.txt`, `materials.map.txt`, `lights.map.txt` o `ui.map.txt`.

## Decisión

- Un módulo puro `editor_flags` define `Flags { hidden, locked }`, `FlagMap = HashMap<u64, Flags>` y las funciones `is_hidden`, `is_locked`, `set_hidden`, `set_locked`, `encode` y `decode`. Los valores por defecto son `false`, de modo que una entidad sin entrada se considera visible y editable.
- El estado se persiste en el sidecar editor-owned `editor.map.txt`, junto al archivo de escena, con líneas `hidden=<id>` y `locked=<id>` ordenadas por id y sin duplicados. Solo se escriben las banderas activas. `decode` ignora comentarios, claves desconocidas, ids no numéricos y líneas duplicadas; un sidecar ausente o inválido deja todas las entidades visibles y editables.
- `EditorApp` gana `entity_flags: FlagMap`. El mapa se lee al abrir, recargar o cargar desde consola una ruta existente, y se vacía al crear una escena nueva. Se guarda en la misma cadena de sidecars que `save_to` y `console_save` ya usan; si falla la escritura, se informa con el mismo criterio que los sidecars existentes. No se escribe nada hasta un guardado explícito.
- La jerarquía ofrece dos controles pequeños por entidad: «Ocultar»/«Mostrar» y «Bloquear»/«Desbloquear». Las entidades ocultas aparecen atenuadas en la jerarquía, pero siguen listadas y se pueden seleccionar desde ella. Las bloqueadas muestran su estado y siguen siendo visibles y seleccionables.
- Los cambios de banderas son estado editorial: no envían `EditorCommand`, no entran en el historial de undo/redo, no marcan `is_dirty` y se revierten pulsando el mismo control. La escena y sus sidecars actuales no se tocan.
- El viewport 2D excluye las entidades ocultas de dibujo, picking y encuadre con `F`; el viewport 3D las excluye de `paint_entities`, `entity_at`, superposiciones de colisionadores y `fit_points`. Las entidades ocultas siguen existiendo en el documento y se pueden mostrar de nuevo.
- `EditorApp::apply` consulta `entity_flags` antes de despachar cualquier comando que nombre entidades: si alguno de sus objetivos está bloqueado, rechaza el comando, informa en la barra de estado y no crea entrada de historial. Los comandos que solo crean entidades nuevas no tienen objetivo bloqueado y se permiten; pegar dentro de una entidad bloqueada se rechaza. La selección, la copia y la inspección de entidades bloqueadas no se restringen.
- No cambian la ABI C++ `0.2.0`, el esquema v2, los POD, las dependencias ni las features de los gates. `editor_ui` sigue sin enlazar `lunar_bridge` ni `lunar_render`.

## Consecuencias

- Se puede limpiar el viewport y proteger entidades sin alterar el archivo de escena ni el formato.
- El bloqueo es cooperativo y central: cubre GUI, consola y cualquier acción que pase por `apply`, y deja un mensaje claro cuando se intenta editar una entidad protegida.
- Las banderas no son undoables porque son preferencias de edición, no cambios del documento; el usuario las revierte con el mismo toggle.
- Los tests cubren codificación y lectura tolerante, persistencia en un directorio temporal, exclusión de entidades ocultas en 2D/3D y rechazo de comandos sobre entidades bloqueadas.
