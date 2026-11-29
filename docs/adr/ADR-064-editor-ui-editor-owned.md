# ADR-064: Editor de UI del juego como datos editor-owned (E56)

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: [ADR-059](ADR-059-fase-4-alcance.md) (alcance de Fase 4), [ADR-031](ADR-031-preferencias-editor.md) (`settings.txt`), [ADR-034](ADR-034-guids-assets-editor.md) (GUID y `.meta`), [ADR-040](ADR-040-scripts-map-diagnosticos.md) y [ADR-047](ADR-047-materiales-pbr-editor.md) (sidecars y marcadores de historial), [ADR-045](ADR-045-historial-editor.md), [ADR-046](ADR-046-validacion-escena-editor.md), [ADR-061](ADR-061-persistencia-layout-vistas.md), [ADR-062](ADR-062-validacion-accionable.md), [ADR-063](ADR-063-barra-viewport-iconos-ayuda.md)
- Supersede: nada. Amplía Fase 4 sin tocar el esquema v2 ni la ABI C++ `0.2.0`.

## Contexto

[ADR-059](ADR-059-fase-4-alcance.md) reserva E56 para «editor de UI del juego como datos editor-owned, con sidecar y GUID» y deja explícitamente el consumo en runtime para otra ADR. El esquema v2 de `lunar_scenes` no tiene componentes de UI, texto ni canvas: `Component` solo cubre malla, imagen, sprite, audio, colisionadores y referencias de prefab. Añadir uno exigiría una ADR específica y cambiaría la serialización de escenas, algo prohibido por el alcance actual.

El editor ya tiene un patrón probado para datos que pertenecen al editor y no al motor: `scripts.map.txt`, `materials.map.txt`, `lights.map.txt` y `environment.txt` viven junto a la escena, se cargan y guardan con ella, y se restauran en `undo`/`redo` mediante marcadores no-op (`ScriptEdit`, `MaterialEdit`, `LightEdit`, `EnvironmentEdit`). Los assets editor-owned usan GUID de 32 hex en `.meta` e `guid_index.txt`, con resolución de rutas movidas. Ninguno de esos mecanismos necesita GPU, hilos nuevos ni dependencias.

Falta una superficie para diseñar una UI de juego (posición, tamaño, texto, imagen, color y orden) sin convertirla todavía en datos de runtime. También falta que la validación pueda detectar referencias rotas o widgets inválidos antes de que otra ADR decida cómo se consumen.

## Decisión

- Se añade el módulo `ui` en `lunar_editor_ui` con `UiDocument`, `UiWidget`, `UiKind` y `UiAnchor`. El documento se persiste en un sidecar junto a la escena llamado `ui.map.txt`, con formato UTF-8 determinista de texto plano y sin JSON:
  - primera línea `canvas=ANCHOxALTO` con un lienzo lógico de 1280×720 por defecto;
  - una línea por widget con `<GUID>=Kind;clave=valor;...`, ordenada por `z` y después por GUID; el GUID del widget es hexadecimal de 32 caracteres y el tipo es `Panel`, `Text`, `Button` o `Image`;
  - campos conocidos: `x`, `y`, `w`, `h`, `anchor`, `text`, `color`, `asset_guid`, `z`; `text` y los valores de claves desconocidas escapan `;`, `=`, salto de línea y `%` como secuencias `%XX`;
  - las claves desconocidas se conservan y se reemiten ordenadas para no destruir datos escritos por versiones futuras.
- `UiKind` se limita a `Panel`, `Text`, `Button` e `Image`. Los cuatro son descriptores de editor; no se compilan, no generan eventos y no se envían a la bridge. `Image` referencia un asset existente mediante su GUID, comprobado con `GuidIndex::has_guid` y resuelto por el índice de rutas movidas; los GUID de los propios widgets son identificadores opacos generados con `guids::generate_guid()` y **no** se indexan como assets ni crean `.meta`.
- El formato se decodiza de forma tolerante: una línea inválida se omite y se reporta como aviso, nunca corrige ni reescribe la escena. Se validan GUID duplicados, tamaños no finitos o no positivos, `anchor` desconocido, color fuera de rango y GUID de asset roto. Los problemas se integran en la validación existente con categoría `UI` y entidad vacía, y aparecen en el informe de [ADR-062](ADR-062-validacion-accionable.md).
- Toda mutación de la UI pasa por `EditorApp::apply` y registra el marcador `EditorCommand::UiEdit`, igual que `MaterialEdit`/`LightEdit`/`EnvironmentEdit`. Así `undo`, `redo`, `undo_to` y `redo_to` restauran `ui.map.txt` junto con la escena en un solo paso. El sidecar se guarda de forma atómica encadenado al guardado de la escena y se recarga por ruta y por fecha de modificación como los demás sidecars.
- Se añade la ventana «Editor de UI», abierta desde el menú `Ver`, con lista de widgets, alta/baja/duplicado, edición de campos y una vista previa 2D en `egui` que dibuja los rectángulos y el texto sobre un lienzo lógico. La visibilidad se persiste con la clave `show_ui_editor` en `settings.txt`; `persisted_windows` pasa de cinco a seis indicadores. Las claves ausentes siguen cayendo al default por campo, según [ADR-061](ADR-061-persistencia-layout-vistas.md).
- No se añaden dependencias, componentes al esquema v2, símbolos a la ABI C++ `0.2.0`, hilos, dispositivos GPU ni render en el juego. La vista previa es solo edición dentro del editor y comparte el stack `egui`/`eframe` 0.37 sobre `winit`.

## Consecuencias

- E56 deja una fuente de verdad editable y versionable para la UI del juego, sin mudar esa información al `Scene` ni al motor.
- Los GUID permiten renombrar o mover assets referenciados sin romper el diseño; los widgets no se confunden con assets en `guid_index.txt`.
- El historial y la validación cubren el sidecar con las mismas garantías que materiales, luces y entorno; no hay auto-reparación silenciosa.
- La fila `H22` sigue incompleta: E57 y el consumo en runtime de esta UI quedan para sus propias ADR.
- Los tests son headless: codificación/decodificación tolerante, GUID duplicados, undo/redo del sidecar, ventana abierta junto al resto y auditoría de textos; ninguno crea ventana nativa ni GPU.
