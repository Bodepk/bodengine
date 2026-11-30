# ADR-079: Exportación del replay a una ruta explícita (E68)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-069](ADR-069-exportacion-replay-preview.md) (exportación), [ADR-073](ADR-073-exportacion-replay-consola.md) (comando `preview export`), [ADR-078](ADR-078-fase-7-fiabilidad-replay.md)

## Contexto

`preview export` y el botón «Guardar replay» escriben siempre `<escena>.preview.txt` (o su sufijo libre) junto al documento activo ([ADR-073](ADR-073-exportacion-replay-consola.md)). Cuando se quiere conservar una grabación en otro directorio hay que copiar el fichero a mano. La consola ya acepta rutas entre comillas en `load`, `replay` y `validate`, así que ampliar `export` resulta natural sin abrir ventanas nuevas.

## Decisión

- `preview_io::unique_path(base)` extrae la lógica de sufijos de `export_path`: devuelve `base` si no existe y `base.preview-N.txt` (o el sufijo antes de `.txt`) si el destino está ocupado. Nunca sobrescribe.
- `export_path(scene)` pasa a construir `<directorio>/<stem>.preview.txt` y delega en `unique_path`. `export_replay_to(app, path: Option<&str>)` usa la ruta indicada, normalizada con `file_picker::with_preview_extension`, o la derivada de la escena cuando no hay argumento.
- `EditorApp::export_preview_replay(path: Option<&str>)` y `preview export [ruta]` comparten esa única implementación. La ruta escrita se recuerda con `remember_preview_path`, de modo que el siguiente `preview replay` la proponga por defecto.
- Una ruta explícita existente no se sobrescribe: se escribe el sufijo libre y el mensaje de estado indica la ruta real. Sin sesión o sin frames se devuelve un error accionable y no se toca ningún fichero.
- La ABI `0.2.0`, el esquema v2, las dependencias y el formato del replay no cambian.

## Consecuencias

- Grabar y archivar una grabación fuera del directorio de la escena es posible desde la consola y desde los atajos sin diálogos nativos.
- El botón existente conserva su comportamiento: sigue exportando junto a la escena con nombre único.
- La política de no sobrescritura se aplica igual a rutas derivadas y explícitas.
