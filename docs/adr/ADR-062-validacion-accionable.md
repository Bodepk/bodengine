# ADR-062: Validación accionable del editor

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: ADR-046 (validación de escena), ADR-059 (alcance de Fase 4), ADR-061 (preferencias transitorias)
- Supersede parcialmente: el apartado «No hay filtros, ni autoreparación, ni escritura en la escena» de ADR-046 solo en lo relativo a filtros y exportación; la regla de no autoreparación sigue vigente

## Contexto

ADR-046 concentra en una ventana los problemas de escena, assets, plantillas, sprites y scripts, pero solo permite recalcular y leer una lista plana. Con informes grandes, el usuario no puede acotar por severidad, texto o categoría ni llevarse el resultado fuera del editor. ADR-059 define E55 como «validación accionable (filtros y exportación del informe, sin auto-reparación silenciosa)».

La función `validate` ya es pura y no escribe ficheros. Puede enriquecerse con metadatos de presentación sin tocar el esquema v2 ni la bridge C++, y la ventana puede ofrecer filtros y un informe en texto plano usando solo `egui`/`std`.

## Decisión

- `Issue` incorpora `category` (`Escena`, `Entidad`, `Plantilla`, `Asset`, `Sprite`, `Script`) y `entity: Option<u64>` con el id de escena implicado cuando existe. Son metadatos del informe, no ids de GUI ni campos del esquema v2. `Severity` gana una etiqueta estable (`Error`/`Aviso`) para el informe exportado.
- `ValidationFilter` es estado transitorio de `EditorApp`: dos conmutadores de severidad (activos por defecto), una búsqueda textual sin distinción de mayúsculas y un selector de categoría con «Todas» por defecto. El filtrado es una función pura sobre el informe ya calculado; no vuelve a analizar la escena ni cambia `validation_issues`.
- La cabecera muestra totales y cuántas filas pasan el filtro. Cada fila muestra categoría, severidad y mensaje. No hay botones de reparación: cada problema sigue resolviéndose con comandos normales y su undo correspondiente.
- «Exportar informe» escribe en texto plano el informe **completo**, con la ruta de la escena, totales y una línea por problema, sin marcas de tiempo. El destino se deriva de la escena (`<nombre>.validation.txt`) y, si ya existe, se añade un sufijo `-1`, `-2`, etc.: nunca sobrescribe un fichero del usuario. El botón informa la ruta escribida en la barra de estado; un fallo de escritura solo informa, sin alterar la escena.
- Los filtros, el informe y el fichero exportado no se persisten en `settings.txt` (ADR-061). La validación sigue sin mutar la escena, sin autoreparar y sin viajar a la bridge. No se añaden dependencias, diálogos nativos, tipos FFI ni campos al esquema v2.

## Consecuencias

- Un informe largo se reduce a errores, avisos, texto y categoría sin perder el informe completo original.
- La exportación permite adjuntar el resultado a un ticket o compararlo entre sesiones, con nombre predecible y sin riesgo de sobrescribir archivos existentes.
- La ausencia de reparación automática conserva la regla de que toda mutación pase por `EditorApp::apply` y tenga undo/redo.
