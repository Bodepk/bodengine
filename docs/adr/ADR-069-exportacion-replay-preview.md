# ADR-069: Exportación del replay del Play (E60)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-028](ADR-028-diagnostics-replay.md) (replay), [ADR-062](ADR-062-validacion-accionable.md) (nombres únicos), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5), [ADR-068](ADR-068-hud-diagnostico-preview.md) (HUD)
- Supersede: nada. Añade un artefacto de diagnóstico, no un formato de escena.

## Contexto

E57 creó grabaciones acotadas de `PreviewFrame` con el mismo POD que la bridge ([ADR-065](ADR-065-preview-contrato-bridge.md)), E58 demostró que esos frames entran por `load_replay_frames()` ([ADR-067](ADR-067-adaptador-frames-bridge.md)) y E59 expuso sus contadores y hash en el viewport ([ADR-068](ADR-068-hud-diagnostico-preview.md)). Hoy la grabación solo vive en memoria: se pierde al detener el Play y no se puede comparar entre ejecuciones.

El editor ya sabe escribir artefactos de texto deterministas con nombre único: el informe de validación usa `<stem>.validation.txt`, `-1`, `-2`, … y nunca sobrescribe ([ADR-062](ADR-062-validacion-accionable.md)). Los sidecars atómicos usan `scripts::atomic_write`. La Fase 5 exige que el replay sea diagnóstico, no dato de escena ([ADR-066](ADR-066-fase-5-conexion-observacional.md)).

## Decisión

- Se añade el módulo `preview_io` en `editor_ui` con un formato textual propio y determinista:
  - cabeceras `# lunar preview 1` y `# hash <state_hash>`;
  - una línea por frame con siete campos separados por espacios: `elapsed_ns keys mouse cursor_x cursor_y scroll_x scroll_y`;
  - `f32` formateados con `{}` de Rust, suficiente para round-trip exacto en la misma plataforma;
  - sin marcas de tiempo, rutas ni contadores de sesión.
- `parse` es tolerante: ignora líneas vacías, comentarios desconocidos y cabeceras parciales, devuelve los frames válidos y una lista de errores numerados. Rechaza timeouts no monótonos, máscaras fuera de rango y valores no finitos, con el mismo criterio que `PreviewFrame::is_finite()` y `PreviewSession::load_frames()`.
- La exportación toma `session.recorded_frames()` y `session.state_hash()`, usa `export_path(scene)` con sufijo `.preview.txt` y nombres `.preview-1.txt`, `.preview-2.txt`, … si ya existe, y escribe con `scripts::atomic_write`. Nunca sobrescribe un fichero del usuario.
- Se expone `EditorApp::export_preview_replay()` para usar desde el HUD y, en E62, desde la consola. Solo funciona con sesión activa; termina la grabación y deja la sesión en reproducible. No muta `EditorDocument`, no toca el historial ni guarda la escena.
- El botón «Guardar replay» vive en la barra de controles de Play compartida, junto a Play/Pausa/Stop, y usa el estado del HUD como feedback (número de frames exportados). No se añade ventana, diálogo nativo ni dependencia: la ruta se deriva de la escena activa, igual que el informe de validación.
- El sufijo `.preview.txt` distingue el artefacto de los sidecars existentes. No se registra en `guid_index.txt`, no se carga automáticamente y no entra en `EditorCommand`.

## Consecuencias

- Una sesión grabada se puede transportar y volver a cargar en E61 sin perder bits de input ni tiempo.
- El formato es legible y auditable en cualquier editor de texto; el hash de cabecera permite detectar sesiones distintas antes de reproducirlas.
- La exportación es segura frente a colisiones y no altera ningún fichero de escena ni sidecar del usuario.
- E61 reutilizará `parse` y `export_path` como espejo exacto; E62 conectará la consola y la validación.
