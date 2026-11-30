# ADR-087: Contadores por categoría en la validación (E75)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-046](ADR-046-validacion-escena-editor.md) (validación), [ADR-071](ADR-071-comandos-preview-y-validacion.md) (categoría `Preview`), [ADR-084](ADR-084-fase-8-productividad-editor.md)

## Contexto

El panel de validación muestra contadores globales de errores y avisos (`validation.rs::validation_ui`), pero para saber qué tipo de problema domina hay que leer toda la lista o aplicar filtros uno a uno. Las categorías ya están modeladas en `IssueCategory::ALL` y tienen etiqueta propia.

## Decisión

- Un helper puro `category_counts(&[Issue]) -> [(IssueCategory, usize); 8]` recorre `IssueCategory::ALL` y devuelve el número de incidencias por categoría, sin mutar nada.
- `validation_ui` muestra esos contadores junto a los globales existentes, usando las etiquetas de `IssueCategory::label()`. Solo aparecen las categorías con incidencias para no saturar el panel.
- Los contadores respetan el filtro activo: se calculan sobre el resultado de `filter_issues`, igual que la lista visible.
- Son estado de sesión: no se añaden claves a `settings.txt` y no cambian el formato de `report_text`.

## Consecuencias

- Un vistazo al panel indica si los problemas son de escena, entidad, prefab, asset, sprite, script, UI o preview.
- El informe exportado mantiene su formato determinista actual.
- La lógica es pura y se comprueba con tests headless.
