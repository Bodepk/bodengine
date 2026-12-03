# ADR-113: Aviso de cambios externos en la escena abierta (E101)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-109](ADR-109-fase-11-pulido-editor.md) (Fase 11), [ADR-036](ADR-036-import-options-reimport.md) (huellas y reimportación), [ADR-098](ADR-098-particion-app-rs-draw-scene-io.md) (ciclo de escena), [ADR-107](ADR-107-recarga-escena-disco.md) (recarga desde disco)

## Contexto

La recarga del E96 relee la ruta actual solo cuando el usuario la pide. Si otra herramienta, un control de versiones o el propio runtime modifican el archivo mientras el editor lo tiene abierto, la GUI sigue mostrando la versión antigua y un guardado puede sobrescribir el cambio externo sin aviso. El editor ya usa `import_options::stamp` para detectar cambios de assets y escenas, pero no lo aplica a la escena abierta.

## Decisión

- `EditorApp` gana `scene_stamp: Option<u64>`, una huella de modificación del archivo de escena. Se rellena tras una carga correcta y tras un guardado correcto; queda en `None` para una escena nueva sin ruta en disco, de modo que un `scene.json` preexistente no genera falsos avisos.
- `EditorApp::scene_changed_on_disk()` compara la huella guardada con `import_options::stamp(&self.path)`. Si la ruta desaparece, también informa del cambio. Es una lectura de metadatos por frame, sin hilos, watchers ni dependencias nuevas.
- La barra superior muestra un botón de aviso **⟳ Recargar desde disco** cuando la huella no coincide, con un texto que distingue si hay cambios sin guardar. Al pulsarlo se usa `request_reload`: con el documento limpio recarga directamente; con cambios pendientes abre el diálogo existente de guardar/no guardar/cancelar. La entrada del menú **Archivo** se mantiene.
- Recargar o guardar refresca la huella, de modo que el aviso desaparece cuando el editor vuelve a estar sincronizado. No se recarga automáticamente: descartar cambios locales sin confirmación sería destructivo.
- El aviso no escribe en la escena, no toca los sidecars, no añade claves a `settings.txt` y no cambia el esquema v2, la ABI ni las dependencias.

## Consecuencias

- El usuario ve que el archivo cambió antes de guardar encima y puede recargar en un clic.
- La detección es cooperativa y barata, coherente con el sondeo de assets existente.
- Los tests usan escenas temporales: cargar fija la huella, una escritura externa la invalida, recargar la refresca y una escena nueva no avisa.
