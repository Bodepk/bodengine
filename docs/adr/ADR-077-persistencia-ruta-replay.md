# ADR-077: Persistencia de la ruta de replay y cierre de la Fase 6 (E67)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-031](ADR-031-preferencias-editor.md) (preferencias), [ADR-061](ADR-061-persistencia-layout-vistas.md) (decodificación tolerante), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (importación), [ADR-072](ADR-072-fase-6-cierre-ciclo-play.md)

## Contexto

`settings.txt` conserva la raíz de assets, vistas, cámaras y ventanas, pero no la última ruta de replay usada. Cada reinicio del editor vuelve a proponer `<escena>.preview.txt` aunque el usuario haya estado trabajando con `<escena>.preview-3.txt`, lo que obliga a repetir la búsqueda en el explorador. ADR-061 exige que cualquier clave nueva sea tolerante con ficheros antiguos y con valores inválidos.

## Decisión

- `EditorSettings` gana `preview_path: String`, serializada como `preview_path=<ruta>` y decodificada recortando saltos de línea. Una clave ausente, vacía o no válida no modifica el resto de preferencias.
- Si la preferencia está vacía, `EditorApp` sigue derivando la ruta inicial de `preview_io::import_path(&path)`. Si contiene texto, se usa tal cual como sugerencia; la importación real sigue validando el fichero.
- Al crear, abrir o cargar otra escena se recalcula la sugerencia derivada y se guarda en la preferencia; el usuario puede volver a elegir otra ruta desde el explorador, la consola o los ficheros soltados.
- El formato de `settings.txt` sigue siendo texto plano `clave=valor`, sin dependencias nuevas. No se persiste la sesión del Play, sus incidencias ni el hash esperado.
- Al cerrar E67 se actualizan `README.md` y `CHANGELOG.md`, se marca `H24` como completada y se ejecuta la verificación completa antes del commit y push finales de la Fase 6.

## Consecuencias

- El último replay elegido sobrevive al reinicio sin mezclarse con los datos de la escena ni con el historial de undo/redo.
- Los `settings.txt` existentes, incluidas las preferencias explícitas de prueba con vistas 2D/3D y cámara rotada, siguen siendo válidos sin migración.
- La sugerencia nunca sobrescribe ficheros: sigue rigiéndose por las reglas de nombres únicos de ADR-069.
