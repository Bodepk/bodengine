# ADR-104: Gestión de escenas recientes (E93)

- Estado: Aceptada
- Fecha: 2026-12-02
- Relacionada: [ADR-103](ADR-103-fase-10-flujo-escenas-animacion.md) (Fase 10), [ADR-020](ADR-020-editor-ui.md) (editor GUI), [ADR-031](ADR-031-preferencias-editor.md) (directorio de configuración), [ADR-098](ADR-098-particion-app-rs-draw-scene-io.md) (ciclo de escena)

## Contexto

`recent.txt` guarda hasta ocho rutas y el menú **Abrir reciente** las reabre, pero no ofrece forma de quitar una entrada concreta ni de limpiar la lista. Una ruta movida o borrada permanece para siempre y ocupa uno de los ocho huecos. El formato ya es texto plano, tolerante y sin dependencias; ampliar su gestión no requiere cambiar el esquema de escenas ni el motor.

## Decisión

- `recent::remove(entries, path)` es una función pura que devuelve la lista sin la ruta indicada, conservando el orden y el límite `MAX_RECENT`. No interpreta ni valida el sistema de archivos.
- `EditorApp::forget_recent(path)` y `EditorApp::clear_recent()` actualizan la lista en memoria y la persisten con `recent::save`, reutilizando el mismo fichero y la misma política de errores silenciosos que `remember`.
- El menú **Abrir reciente** muestra cada ruta con un botón **Quitar** y añade **Limpiar recientes** al final. Las rutas que ya no existen se marcan como **(no encontrada)** y siguen siendo seleccionables: abrirlas produce el error existente en la barra de estado. No se poda la lista automáticamente al arrancar ni al abrir otra escena.
- No se añaden claves nuevas a `settings.txt`, no se toca `scene.json` y no se persiste ningún otro estado de la sesión.
- La lógica de lista se cubre con tests puros de eliminación, duplicados, límite y codificación.

## Consecuencias

- El usuario puede mantener los recientes útiles y descartar rutas muertas sin editar el fichero a mano.
- El formato de `recent.txt` y su decodificación tolerante permanecen intactos.
- Quitar una entrada no borra ni mueve ninguna escena del disco.
