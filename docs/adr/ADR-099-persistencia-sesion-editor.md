# ADR-099: Persistencia de la sesión del editor (E89)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-031](ADR-031-preferencias-editor.md) (preferencias), [ADR-061](ADR-061-persistencia-layout-vistas.md) (layout y ventanas), [ADR-062](ADR-062-validacion-accionable.md) (filtros de validación), [ADR-085](ADR-085-filtro-busqueda-jerarquia.md) (búsqueda de jerarquía)

## Contexto

`settings.txt` ya conserva el layout, la cámara, el modo 2D/3D y las ventanas auxiliares. Quedan tres estados de sesión que el usuario espera encontrar al reabrir el editor y que hoy se pierden:

1. El tamaño, la posición y el estado maximizado de la ventana principal.
2. Los filtros de la ventana de validación (severidad, texto y categoría).
3. La búsqueda de la jerarquía.

ADR-061 y ADR-062 excluyeron estos campos a propósito cuando aún no había una forma barata y tolerante de persistirlos. La codificación actual ya es texto plano `clave=valor` con decodificación por campo, así que ampliarla no exige dependencias nuevas.

## Decisión

`EditorSettings` gana estos campos, todos con valor por defecto y decodificación independiente:

- `window_size: [f32; 2]`, `window_position: Option<[f32; 2]>` y `window_maximized: bool`. Se codifican como `window_width`, `window_height`, `window_x`, `window_y` y `window_maximized`. Las dimensiones se acotan a `MIN_WINDOW_SIZE`; los valores no finitos se ignoran. La posición puede ser negativa para soportar monitores a la izquierda, pero solo se aplica si sus dos coordenadas son finitas.
- `validation_filter: ValidationFilter` con los cuatro campos actuales, codificados como `validation_errors`, `validation_warnings`, `validation_query` y `validation_category`. La categoría se guarda por un nombre estable en minúsculas (`scene`, `entity`, `prefab`, `asset`, `sprite`, `script`, `ui`, `preview`); un valor desconocido cae a «todas».
- `hierarchy_query: String`, codificado como `hierarchy_query` sin saltos de línea.

La ventana se restaura antes de crear el `NativeOptions`, con `with_inner_size`, `with_position` (solo si hay posición) y `with_maximized`. Durante el frame, `draw.rs` lee `ViewportInfo` (tamaño interior, posición y maximizado); si cambian y la ventana no está minimizada, actualiza el estado y guarda una sola vez. El estado maximizado no sustituye al tamaño restaurado: al desmaximizar se recupera el último tamaño no maximizado.

No se persisten la selección, el historial de undo/redo, la consola, los informes de validación, las incidencias de preview, el estado de Play, la timeline ni el portapapeles. Tampoco se persiste el contenido de la escena: eso sigue siendo responsabilidad del JSON y sus sidecars.

## Consecuencias

- Reabrir el editor restaura la ventana y los filtros de trabajo sin tocar la escena ni los sidecars.
- Un `settings.txt` antiguo sigue siendo válido: cada clave ausente usa su valor por defecto.
- La persistencia de ventana no escribe en cada frame: solo cuando la geometría o el estado maximizado cambian de forma observable.
- Sin dependencias nuevas ni cambios en la ABI, el esquema v2 o las features de los gates de árbol.
