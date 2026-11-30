# ADR-102: Reconciliación estructural de prefabs (E92)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-035](ADR-035-prefabs-editor.md) (prefabs), [ADR-043](ADR-043-propagar-prefabs.md) (propagación de cambios), [ADR-027](ADR-027-scene-v2-sprites.md) (prefabs en escenas v2)

## Contexto

`ApplyPrefab` propaga transformaciones y componentes a las instancias cuya estructura coincide con la plantilla. Si una instancia tiene un hijo de menos, un hijo de más o una jerarquía distinta, se omite y solo se informa del número de grupos omitidos. `UpdatePrefab` reconstruye la plantilla desde una instancia, pero no repara las demás instancias.

Hoy la única salida para reparar una instancia divergente es borrarla y volver a instanciarla, lo que pierde su colocación y puede dejar referencias externas apuntando a ids borrados. Hace falta una reconciliación estructural explícita, acotada y undoable.

## Decisión

- `crate::prefabs::reconcile(scene, name)` es una función pura que detecta las raíces de instancia por `PrefabRef` y, para cada grupo cuya estructura no coincide, prepara una sustitución completa a partir de la plantilla. Las sustituciones usan ids nuevos y conservan **solo la traslación de la raíz**; la rotación, la escala y los componentes de la raíz y de los descendientes salen de la plantilla. La raíz nueva conserva el `PrefabRef` de procedencia.
- Se omiten y se cuentan como ambiguos los grupos con raíces anidadas del mismo prefab, ciclos, ids repetidos o una raíz sin correspondencia única. Nunca se toca una instancia que ya coincide. Las referencias externas a entidades del grupo sustituido se reasignan a los ids nuevos cuando el padre estaba dentro del grupo; las referencias desde fuera se conservan y se informan como rotas por la validación existente.
- `lunar_editor` añade `EditorCommand::ReconcilePrefab { name, replacements }`, donde cada reemplazo contiene la raíz y las entidades ya remapeadas. El comando valida que el prefab exista, que cada raíz sea una instancia del prefab, que cada reemplazo tenga una sola raíz, que sus ids sean únicos y que no colisionen con entidades fuera del grupo sustituido. Solo entonces retira los grupos antiguos e inserta los nuevos, todo en un paso de undo con etiqueta «Reconciliar plantilla».
- La GUI expone «Reconciliar» junto a «Aplicar» y «Actualizar» en los menús de prefabs. El botón informa de cuántas instancias se sustituyeron y cuántas se omitieron; sin cambios no crea una entrada de historial. `ApplyPrefab` y `UpdatePrefab` se mantienen sin cambios.

## Consecuencias

- Una instancia divergente puede volver a la estructura de su plantilla sin perder su colocación en el mundo.
- La reconciliación es estructural y destructiva dentro del grupo: los componentes locales de la instancia se reemplazan por los de la plantilla. Es una acción explícita, undoable y con recuento de ambigüedades.
- No cambian el esquema v2, la ABI C++ `0.2.0`, las dependencias ni las features de los gates de árbol.
