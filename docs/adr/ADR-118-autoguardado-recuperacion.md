# ADR-118: Autoguardado y recuperación tras un cierre inesperado (E105)

- Estado: Aceptada
- Fecha: 2026-12-05
- Relacionada: [ADR-115](ADR-115-fase-12-productividad-editor.md) (Fase 12), [ADR-008](ADR-008-scenes.md) (formato de escenas), [ADR-019](ADR-019-editor-ui.md) (editor GUI), [ADR-031](ADR-031-preferencias-editor.md) (configuración del editor), [ADR-057](ADR-057-api-fisica-y-guardado-editor.md) (guardado atómico), [ADR-113](ADR-113-aviso-cambios-externos.md) (cambios externos), [ADR-116](ADR-116-ocultar-bloquear-entidades.md) (sidecars editor-owned)

## Contexto

El editor guarda solo cuando el usuario pulsa «Guardar» o «Guardar como». Si el proceso termina de forma inesperada, se pierden todos los cambios desde el último guardado, incluidos los sidecars editor-owned que forman parte del estado de trabajo: enlaces de scripts, materiales, luces, entorno, UI y banderas de ocultar/bloquear.

La Fase 12 pide recuperar la escena tras un cierre inesperado sin tocar el esquema v2, la ABI C++ ni los archivos originales. El autoguardado no puede escribir junto a la escena porque los sidecars solo se actualizan en un guardado explícito y no debe confundirse con una escritura del usuario. Tampoco puede añadir dependencias, hilos ni enlazar `lunar_bridge` o `lunar_render`.

## Decisión

- Un módulo `recovery` del editor mantiene una copia de recuperación fuera de la carpeta de la escena, dentro del directorio de configuración del usuario (`LunarEditor/recovery`). Si no hay directorio de configuración, usa `lunar_editor_recovery` en el directorio actual, con el mismo criterio de respaldo que `recent.txt`.
- La copia de recuperación es un paquete de directorios generacionales. Cada escritura usa una generación inactiva (`0` o `1`), escribe allí `scene.json`, `meta.txt` y los sidecars `scripts.map.txt`, `materials.map.txt`, `lights.map.txt`, `environment.txt`, `ui.map.txt` y `editor.map.txt`, y solo al final actualiza de forma atómica `current.txt` para apuntar a la nueva generación. Una interrupción antes de ese último paso deja intacta la generación anterior.
- `meta.txt` guarda la ruta original de la escena en una línea `path=`. Un paquete sin generación actual válida, sin `scene.json` o sin ruta original se considera ausente y no se ofrece al usuario.
- El autoguardado se ejecuta cada 30 segundos y solo cuando hay cambios desde el último autoguardado: una revisión nueva del documento, la escena sucia o banderas de editor distintas de las últimas copiadas. La comprobación se hace por frame con un reloj monótono y `request_repaint_after`, sin hilos ni temporizadores del sistema.
- La escritura de la copia no modifica el documento en memoria: serializa `document.scene()` sin llamar a `EditorDocument::save_to_path`, por lo que `is_dirty` sigue siendo verdadero y el usuario conserva la diferencia respecto al archivo original. Tampoco pasa por los métodos de guardado de sidecars, para no alterar sus huellas ni las rutas del documento abierto.
- La interfaz no muestra avisos periódicos de autoguardado. Si una escritura falla, se informa en la barra de estado con nivel de error y se reintenta en el siguiente intervalo.
- Al arrancar, `run` busca un paquete pendiente y lo entrega al `EditorApp`; un diálogo centrado «Recuperar escena» muestra la ruta original y permite «Recuperar» o «Descartar». El diálogo no aplica nada por sí solo y no bloquea la ventana.
- «Recuperar» carga la escena y los sidecars desde la generación actual, instala la ruta original, conserva el paquete y marca el documento como sucio para que el usuario guarde de forma explícita. La copia solo se elimina tras un guardado correcto, al descartar o al cerrar el editor de forma ordenada sin recuperación pendiente.
- «Descartar» elimina el paquete completo, no toca la escena abierta y deja el editor en su estado normal. Cerrar con una recuperación pendiente no elimina el paquete: se vuelve a ofrecer en el siguiente arranque.
- El cierre ordenado elimina el paquete para que no aparezca un diálogo tras una sesión normal. Una caída o un cierre forzado no ejecutan esa limpieza y dejan la copia disponible. El guardado manual correcto también elimina el paquete, reinicia la revisión de autoguardado y actualiza las banderas copiadas.
- No cambian la ABI C++ `0.2.0`, el esquema v2, los POD, los sidecars existentes, las dependencias ni las features de los gates. `editor_ui` sigue sin GPU, hilos, `lunar_bridge` ni `lunar_render`.

## Consecuencias

- Un cierre inesperado deja recuperables la escena y el estado editor-owned más reciente, sin sobrescribir el archivo original ni los sidecars del proyecto.
- El uso de dos generaciones y un puntero atómico evita ofrecer una copia a medio escribir. El coste es un directorio de configuración pequeño y una copia completa cada 30 segundos como máximo, solo cuando hay cambios.
- La recuperación es explícita: el usuario decide si aplica la copia y el documento queda sucio hasta que guarde, por lo que el aviso de cambios sin guardar y la detección de cambios externos siguen siendo coherentes.
- Los tests cubren la escritura no destructiva de escena y sidecars, el cambio de generación, la lectura de metadatos, la recuperación con documento sucio, el descarte, la limpieza tras guardar y la conservación del paquete si hay una recuperación pendiente al salir.
