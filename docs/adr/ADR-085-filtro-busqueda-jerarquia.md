# ADR-085: Filtro de búsqueda en la jerarquía (E73)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-020](ADR-020-visual-editor.md) (jerarquía), [ADR-084](ADR-084-fase-8-productividad-editor.md)

## Contexto

La jerarquía lista todas las entidades recursivamente sin ningún filtro (`hierarchy.rs::hierarchy_ui`). En escenas grandes localizar una entidad por nombre o id obliga a desplegar manualmente cada rama. El panel de assets ya tiene un campo «Buscar…» con filtro puro (`assets.rs`), patrón que conviene reutilizar.

## Decisión

- `EditorApp` gana `hierarchy_query: String`, estado de sesión que **no** se persiste en `settings.txt`.
- `hierarchy_ui` muestra un `TextEdit::singleline` con pista «Buscar…» junto al encabezado, usando el mismo estilo que el panel de assets.
- Un predicado puro comprueba nombre e id (comparación insensible a mayúsculas). Al filtrar, se conservan **todos los ancestros** de cada coincidencia para que el resultado siga siendo navegable; una query vacía muestra el árbol completo sin cambios.
- El filtro solo afecta a la vista: no toca la selección, el ancla, el historial ni el documento. Arrastrar y soltar siguen funcionando sobre las filas visibles.

## Consecuencias

- Encontrar entidades por nombre o id deja de requerir desplegar ramas manualmente.
- El filtro es efímero: reinicia al abrir el editor y no altera las preferencias del usuario.
- La lógica de coincidencia es comprobable con tests headless sin ventana.
