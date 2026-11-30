# ADR-088: Consolidación de la exportación del informe de validación (E76)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-046](ADR-046-validacion-escena-editor.md) (validación), [ADR-069](ADR-069-exportacion-replay-preview.md) (nombre único), [ADR-084](ADR-084-fase-8-productividad-editor.md)

## Contexto

El botón «Exportar informe» ya existe desde E55 (`validation.rs::export_report`) y elige un nombre fresco con sufijo `-N` (`report_path`). Sin embargo, duplica la lógica de nombres de `preview_io::unique_path` y escribe con `std::fs::write` en lugar de `scripts::atomic_write`. Además no es accesible desde la consola, a diferencia del replay.

## Decisión

- `report_path` delega en `preview_io::unique_path`, conservando exactamente el patrón `<stem>.validation[-N].txt`.
- `export_report` usa `scripts::atomic_write` para que un fallo a mitad de escritura no deje un informe truncado; la política de no sobrescritura se mantiene.
- `EditorApp::export_validation_report()` centraliza la exportación y devuelve la ruta escrita como mensaje de estado.
- Se añade `validation export [ruta]` a la consola: sin argumento usa la ruta derivada; con ruta explícita la normaliza a `.validation.txt` y aplica `unique_path`. Ninguna de las dos sobrescribe un fichero existente.
- `report_text` y el formato del informe no cambian; los tests existentes de nombre fresco y determinismo se conservan y amplían.

## Consecuencias

- La exportación de replay y de validación comparten la misma política de nombres y escritura atómica.
- El informe puede exportarse desde la GUI o desde la consola sin duplicar implementación.
- La ABI `0.2.0`, el esquema v2 y las dependencias no cambian.
