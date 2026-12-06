# ADR-122: Reparación de dependencias en plantillas de prefab (E108)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-121](ADR-121-fase-13-editor-ui-prefabs.md) (Fase 13), [ADR-119](ADR-119-reparacion-dependencias-assets.md) (reparación de escena y UI), [ADR-035](ADR-035-prefabs-editor.md) (prefabs), [ADR-043](ADR-043-propagar-prefabs.md) (propagación de prefabs), [ADR-046](ADR-046-validacion-escena-editor.md) (validación de escena), [ADR-008](ADR-008-scenes.md) (formato de escenas)

## Contexto

ADR-119 reparó las dependencias rotas de las entidades de la escena y de los widgets de UI, pero dejó fuera las plantillas de prefab. La validación actual solo comprueba ids duplicados y referencias `PrefabRef` a plantillas inexistentes: no revisa las rutas de `Mesh`, `Image`, `Sprite` o `Audio` dentro de `scene.prefabs[].entities`. Una plantilla con una referencia rota sigue pareciendo válida y cada instancia nueva vuelve a introducir el problema.

Reparar una plantilla exige editar definiciones de plantilla, algo que la Fase 12 evitó deliberadamente. El esquema v2 ya contiene esas definiciones y el comando `UpdatePrefab` ya las sustituye con undo, así que no hace falta ampliar el formato ni la ABI. Tampoco se debe propagar nada automáticamente a las instancias: esa decisión sigue siendo explícita mediante `ApplyPrefab`/`ReconcilePrefab`.

## Decisión

- La validación recorre cada plantilla de prefab y comprueba las rutas de `Component::Mesh`, `Image`, `Sprite` y `Audio` con el mismo criterio de existencia que las entidades de escena. Cada referencia rota produce una incidencia de categoría `Prefab` con el mensaje `Plantilla «nombre»: asset no encontrado «ruta»`; no se usa un id de entidad porque los ids de plantilla son locales y pueden coincidir con los de la escena.
- `repair::DependencyTarget` gana una variante `Prefab(String)`. `broken_dependencies` incluye los componentes de las plantillas y la clave de agrupación pasa a incluir el destino, el tipo y la referencia rota, de modo que cada plantilla forma su propio grupo y nunca se mezcla con la escena.
- La sección «Dependencias rotas» muestra los grupos de plantilla con la etiqueta `Plantilla «nombre»`. Los candidatos son assets de la biblioteca del mismo tipo que la dependencia, igual que en escena; no hay candidatos para UI en este camino. Sin una elección válida, «Reparar» no se habilita.
- Reparar un grupo de plantilla clona las entidades de esa plantilla, sustituye todas las apariciones del grupo con `guids::with_asset_path` y envía exactamente un `EditorCommand::UpdatePrefab { name, entities }`. El resto de componentes, entidades, plantillas e instancias queda intacto y la operación produce un solo paso de undo.
- Si la plantilla ya no existe o el comando falla, el grupo completo no se escribe y se informa en la barra de estado. Las plantillas no participan del bloqueo de entidades, que sigue siendo una propiedad de la escena.
- La reparación de plantilla no propaga cambios a las instancias existentes. Esas instancias son entidades normales y siguen reparándose con los grupos de escena de E106; actualizarlas desde la plantilla sigue siendo una acción explícita del usuario con `ApplyPrefab` o `ReconcilePrefab`.
- «Reparar todas» incluye los grupos de plantilla. Cada grupo conserva su propia atomicidad y su propio paso de undo; un grupo inválido no impide intentar los demás y el estado final resume reparados y fallidos.
- Las elecciones de reemplazo siguen siendo estado efímero y se descartan cuando dejan de corresponder. No se escriben en preferencias ni en sidecars.
- No cambian el esquema v2, `ui.map.txt` ni los demás sidecars, la ABI C++ `0.2.0`, los POD, las dependencias, las features de los gates ni el comportamiento del runtime. Las plantillas externas y los prefabs anidados siguen fuera de alcance.
- Los tests cubren la validación de assets en plantillas, la inclusión de grupos `Prefab`, el filtrado de candidatos, la reparación de una plantilla con un único undo, la conservación del resto de la escena y la ausencia de escrituras cuando la reparación falla.

## Consecuencias

- Las plantillas de prefab dejan de reintroducir referencias rotas al instanciarse y la validación cubre ya escena, UI y plantillas.
- Las instancias existentes pueden seguir divergiendo hasta que el usuario las repare o propague la plantilla; esa decisión sigue siendo explícita y verificable.
- El editor no inventa sustituciones, no modifica assets ni toca el esquema o la ABI.
- Los prefabs externos, los prefabs anidados y la recarga en caliente quedan para decisiones posteriores.
