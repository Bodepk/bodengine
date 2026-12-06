# ADR-125: Autoguardado configurable y gestión de recuperación (E111)

- Estado: Aceptada
- Fecha: 2026-12-06
- Relacionada: [ADR-121](ADR-121-fase-13-editor-ui-prefabs.md) (Fase 13), [ADR-118](ADR-118-autoguardado-recuperacion.md) (autoguardado y recuperación), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt`), [ADR-045](ADR-045-historial-editor.md) (historial)

## Contexto

ADR-118 dejó un intervalo fijo de 30 segundos y una copia de recuperación que solo se ve al arrancar si el cierre anterior fue inesperado. El usuario no puede ajustar el ritmo del autoguardado ni consultar desde el editor si hay una copia pendiente, de qué sesión procede o descartarla sin reiniciar.

El paquete de recuperación, su formato, sus generaciones y su ubicación en el directorio de configuración ya están definidos y probados. H53 solo necesita hacer configurable la cadencia y dar una superficie visible de gestión, sin cambiar el contenido del paquete ni el diálogo de recuperación del arranque.

## Decisión

- `EditorSettings` incorpore `autosave_seconds: u32`. El valor por defecto es 30 y el rango útil es 5–300 segundos. La lectura de `settings.txt` es tolerante: una clave ausente o no numérica conserva el valor por defecto y un número fuera del rango se acota a 5 o 300. `EditorApp` mantiene el valor cargado para no consultar el fichero por frame.
- `settings.txt` gana la clave `autosave_seconds`. Se escribe con el resto de preferencias y se proyecta desde el estado del editor como cualquier otro campo. No cambian las claves existentes ni sus formatos.
- El reloj de autoguardado usa el intervalo actual de la aplicación. `request_repaint_after` y la comparación de `tick_autosave_at` leen `autosave_seconds`; cambiar el intervalo no escribe ni borra la copia, no altera el historial y solo afecta al siguiente vencimiento.
- Se añade la ventana persistente «Autoguardado y recuperación» (`show_recovery`), accesible desde «Ver» y cerrable como las demás ventanas auxiliares. Su visibilidad se guarda en `settings.txt` y participa en la combinación de ventanas persistida.
- La ventana muestra un `DragValue` de segundos con el rango 5–300 y guarda el cambio inmediatamente. También explica que la copia se escribe fuera de la escena y que no sustituye al guardado manual.
- Si hay una recuperación pendiente, la ventana muestra la ruta original y ofrece «Recuperar» y «Descartar», reutilizando exactamente `recover_pending` y `discard_pending_recovery` del diálogo de arranque. El diálogo de arranque sigue existiendo y no se elimina.
- Si no hay recuperación pendiente, la ventana muestra si esta sesión ya escribió una copia (`autosave_written`). Ofrece «Autoguardar ahora», que ejecuta la misma escritura generacional que el reloj, y «Descartar copia» solo para la copia de la sesión actual. Ninguna de las dos acciones modifica el documento ni su estado sucio.
- La ventana muestra el directorio de recuperación y, cuando esta sesión aún no escribió una copia, un botón «Buscar copia pendiente» que vuelve a leer el paquete de la ubicación de configuración. Si encuentra una, se comporta como el arranque: queda pendiente y se ofrece recuperar o descartar. El botón se oculta cuando la copia presente es la de esta misma sesión para no confundirla con un cierre inesperado.
- Las acciones manuales usan las funciones de escritura y borrado ya existentes. `meta.txt`, `current.txt`, las generaciones `0`/`1`, la escena y los sidecars conservan su formato. No se añaden ficheros, dependencias, hilos, GPU, ABI ni cambios de esquema.
- El autoguardado sigue sin marcar el documento como limpio ni sin tocar los archivos originales. El cierre ordenado y el guardado real mantienen la limpieza definida en ADR-118.

## Consecuencias

- El usuario puede elegir un intervalo más frecuente o más espaciado y ver el estado de la copia sin esperar a un cierre inesperado.
- La gestión visible reutiliza las rutas ya probadas, por lo que no duplica la lógica de recuperación ni cambia el paquete.
- El diálogo de arranque y la ventana pueden mostrar la misma recuperación pendiente; ambas acciones son idempotentes y la segunda encuentra el estado ya resuelto.
- Los tests cubren el valor por defecto, el redondeo tolerante, el límite 5–300, el uso del intervalo configurado, el autoguardado manual, el descarte de la copia de sesión y la ventana en la auditoría de UI.
