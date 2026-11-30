# ADR-080: Cabecera y hash obligatorios en el replay (E69)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato del Play), [ADR-069](ADR-069-exportacion-replay-preview.md) (formato textual), [ADR-078](ADR-078-fase-7-fiabilidad-replay.md)

## Contexto

`preview_io::parse` acepta cualquier fichero con líneas numéricas de siete campos: no exige la cabecera `# lunar preview 1` ni la línea `# hash <hex>`. Un fichero truncado o editado a mano puede reproducirse sin que exista una huella esperada y, por tanto, sin que `preview replay` pueda verificar el resultado ([ADR-070](ADR-070-importacion-reproduccion-preview.md)). Los ficheros escritos por E60 siempre incluyen ambas líneas.

## Decisión

- `parse` valida que la primera línea no vacía ni comentario sea exactamente `# lunar preview 1` y que exista una única línea `# hash <16 hexadecimales>`. Una cabecera ausente o desconocida y un hash ausente, duplicado o inválido se informan como errores localizados en la categoría `Preview`.
- Los frames se siguen parseando para que el informe de validación pueda mostrar todos los problemas a la vez; cualquier error impide iniciar la reproducción, igual que ocurre hoy con los campos inválidos.
- `parse_hash` conserva su firma y sigue devolviendo `Option<u64>`: los ficheros válidos siempre tienen hash y los inválidos se rechazan antes de crear la sesión.
- `encode` no cambia: escribe la cabecera y el hash con el mismo formato determinista de E60, por lo que todos los replays exportados hasta ahora siguen siendo válidos.
- No se versiona el formato, no se muta el documento y no se añaden dependencias.

## Consecuencias

- Un replay sin huella declarada ya no puede reproducirse «a ciegas».
- Los mensajes de error indican la línea afectada y viajan por el mismo canal que el resto de incidencias `Preview`.
- `preview validate` distingue entre fichero malformado y fichero válido sin frames.
