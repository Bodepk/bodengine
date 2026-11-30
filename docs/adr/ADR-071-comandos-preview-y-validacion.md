# ADR-071: Comandos de consola `preview` y validación de replays (E62)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-066](ADR-066-fase-5-conexion-observacional.md) (Fase 5), [ADR-062](ADR-062-validacion-accionable.md) (validación accionable), [ADR-065](ADR-065-preview-contrato-bridge.md) (contrato de preview), [ADR-069](ADR-069-exportacion-replay-preview.md) (exportación), [ADR-070](ADR-070-importacion-reproduccion-preview.md) (importación)
- Supersede: nada. Cierra la Fase 5 del editor con E58–E62.

## Contexto

Los hitos E57–E61 dejaron un contrato determinista, un adaptador Rust en la bridge, un HUD, exportación e importación de `<escena>.preview.txt`. Todas esas acciones se accionan con botones de la barra del Play ([ADR-066](ADR-066-fase-5-conexion-observacional.md)). Falta un acceso no modal para inspeccionar la sesión, detenerla y volver a cargar un artefacto, además de exponer los errores del codec en el pipeline de validación ya existente ([ADR-062](ADR-062-validacion-accionable.md)).

La consola del editor ya ejecuta comandos locales sobre `EditorApp`, y la validación ya agrupa diagnósticos por categoría. Reutilizar ambos mecanismos evita ventanas, preferencias y dependencias nuevas, y mantiene la GUI sobre `egui`/`eframe` y `winit`.

## Decisión

- La consola acepta el prefijo `preview` con estos subcomandos:
  - `preview status`: informa del estado de `PlayState` y de si la sesión está grabando o reproduciendo, además de tiempo, frames, ticks, substeps, descartes, input y `state_hash()`; si no hay sesión, lo indica sin error.
  - `preview record`: equivale a «Play»; captura la escena actual y comienza una grabación determinista.
  - `preview replay [ruta]`: valida y reproduce el fichero indicado, o la ruta sugerida por defecto si se omite; delega en `import_preview_replay()` para que la reproducción siga saliendo de la instantánea de la escena actual.
  - `preview validate [ruta]`: valida un `.preview.txt` sin cambiar la sesión activa; publica los errores del codec en la categoría `Preview`.
  - `preview stop`: equivale a «Detener» y descarta la vista previa y la huella esperada.
- Los argumentos con espacios se aceptan entre comillas; las rutas relativas se resuelven desde el directorio de trabajo del editor. Un subcomando desconocido devuelve ayuda con la lista de subcomandos, sin afectar a la sesión.
- Se añade la categoría `Preview` al pipeline de validación. `preview validate` y la importación de E61 publican en ella los errores localizados del parseo, la ausencia de frames y la divergencia de hash; los mensajes son accionables e incluyen ruta y número de incidencia cuando está disponible. La validación de preview es un diagnóstico, no un bloqueo de guardado ni una mutación de escena.
- `preview status`, `record`, `replay` y `stop` escriben también en el canal de estado, de modo que el HUD y la consola coinciden. Todas las acciones siguen ejecutándose en el hilo de la GUI; no se crean hilos, ventanas ni tareas en segundo plano.
- El formato de fichero, la ABI C++ `0.2.0`, el esquema v2 y las dependencias de `editor_ui` permanecen intactos. `editor_ui` sigue sin enlazar `lunar_bridge`; la compatibilidad continúa siendo de contrato.
- Al cerrar E62 se actualizan `README.md` y `CHANGELOG.md`, se marca `H23` como completada y se ejecuta la verificación completa antes del commit y push finales de la Fase 5.

## Consecuencias

- El ciclo completo de la Fase 5 se puede ejercer desde la consola sin ratón: grabar, inspeccionar, validar, reproducir y detener.
- Los fallos de un replay son visibles tanto al importar como al validar de forma explícita, con la misma categoría `Preview`.
- La validación no sustituye a las comprobaciones de integridad del documento ni abre la puerta a cargar replays automáticamente con la escena.
- La huella sigue demostrando igualdad solo dentro del determinismo acotado de la misma compilación y plataforma.
