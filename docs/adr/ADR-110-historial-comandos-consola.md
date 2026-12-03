# ADR-110: Historial de comandos acotado y persistente (E98)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-109](ADR-109-fase-11-pulido-editor.md) (Fase 11), [ADR-039](ADR-039-consola-comandos-editor.md) (consola de comandos), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt`), [ADR-091](ADR-091-particion-app-rs-preferencias.md) (preferencias)

## Contexto

La consola recuerda los comandos enviados en `EditorApp::console_history` para recorrerlos con `↑`/`↓`, pero el vector no tiene límite y se pierde al cerrar el editor. Una sesión larga puede acumular miles de líneas y el usuario pierde sus comandos habituales entre arranques. El historial de mensajes (`MAX_LOG`, 50 entradas) es otra estructura y no se toca.

## Decisión

- `console::MAX_COMMAND_HISTORY` vale 100. `console::remember` conserva la deduplicación consecutiva existente y, al superar el límite, descarta las entradas más antiguas; sigue siendo una función pura.
- `EditorSettings` gana `console_history: Vec<String>` y lo serializa como una línea `console_history=<comando>` por entrada, de la más antigua a la más reciente. `encode` elimina `\r` y `\n` de cada comando; `decode` ignora líneas vacías, acumula en orden y acota a `MAX_COMMAND_HISTORY`. Un archivo ausente o inválido deja el historial vacío, como el resto de preferencias.
- `EditorApp::new` restaura el historial desde `settings.txt`. `console_history_index` y `console_draft` siguen siendo estado de sesión.
- La GUI guarda el historial solo al enviar una línea (`EditorApp::remember_console_command`), no al navegar con las flechas ni al escribir. `snapshot` proyecta el historial actual, de modo que cualquier guardado posterior de preferencias lo conserva.
- El comando se registra tal como se ejecuta (sin espacios exteriores); no se persisten la salida, los filtros ni el borrador.

## Consecuencias

- El historial no crece sin control y los comandos habituales sobreviven al reinicio.
- `settings.txt` sigue siendo texto plano clave-valor; las claves repetidas solo se usan para el historial y el resto mantiene su lectura tolerante.
- No cambian la escena, los sidecars, el esquema v2, la ABI ni las dependencias.
- La lógica se cubre con tests puros de límite, deduplicación, codificación y round-trip de preferencias.
