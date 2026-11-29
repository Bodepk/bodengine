# ADR-061: Persistencia del layout y del estado de vista del editor

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: ADR-031 (preferencias en texto plano), ADR-032 (vista 3D CPU), ADR-042 (timeline), ADR-044 (sombreado y vista de assets), ADR-045/046 (historial y validación), ADR-059 (alcance de Fase 4)
- Supersede parcialmente: «el modo no se añade a ADR-031» de ADR-032, «no se persiste el panel activo 2D/3D ni el estado de la timeline» de ADR-044 y «no se persiste» de ADR-042 en lo relativo solo a si la ventana está abierta

## Contexto

ADR-031 consolidó `LunarEditor/settings.txt` como texto plano `clave=valor` con decodificación tolerante, y ADR-044 amplió las preferencias con sombreado 3D y vista del content browser. Siguen volviendo al arranque los anchos de jerarquía, assets e inspector, el alto de la consola acoplada, el panel central activo 2D/3D, la cámara orbital 3D y qué ventanas auxiliares estaban abiertas. ADR-059 incorpora E54 a la Fase 4 del editor.

El layout ya tiene límites numéricos en `layout.rs` y la cámara ya tiene `clamp_camera` en `view3d.rs`, así que no hace falta un formato nuevo ni una dependencia: basta extender el fichero de preferencias existente con claves estables y validar cada campo por separado.

## Decisión

- `EditorSettings` incorpora dieciséis claves nuevas en el mismo `settings.txt`: `hierarchy_width`, `assets_width`, `inspector_width`, `console_height`, `view_mode` (`2d`/`3d`), `camera_yaw`, `camera_pitch`, `camera_distance`, `camera_target_x`, `camera_target_y`, `camera_target_z` y los indicadores `show_log`, `show_history`, `show_validation`, `show_timeline` y `show_environment`. Los valores por defecto son los actuales del editor: paneles `230`/`240`/`330`/`160`, vista `3d`, cámara `(-0.6, 0.4, 12, [0,0,0])` y ventanas cerradas.
- Los anchos y el alto se recalculan desde el rect de cada `egui::Panel` y se acotan con `layout::hierarchy_width`, `assets_width`, `inspector_width` y `console_height` antes de entrar en las preferencias. El estado en memoria de `egui` sigue gobernando el arrastre en la sesión actual; los campos del editor solo replican el tamaño para la sesión siguiente. El tamaño y la posición de la ventana principal no se persisten en este hito.
- `ViewMode` se guarda al pulsar `2D`/`3D` y se restaura al construir `EditorApp`. `Camera3D` se guarda al terminar un orbitado/desplazamiento, al usar la rueda y al pulsar «Restablecer cámara», siempre después de `clamp_camera`. El reloj de la timeline, el modo Play, la selección y los filtros de búsqueda siguen siendo estado transitorio.
- Solo se persiste si cada ventana auxiliar estaba abierta: consola flotante, Historial, Validación, Timeline y Entorno 3D. No se persisten sus contenidos, filtros, pestañas, diálogos modales ni el explorador de escenas. Los informes de historial y validación siguen siendo estado de la sesión (ADR-045/046). ADR-064 añade `show_ui_editor` para la ventana «Editor de UI» con el mismo criterio.
- Cada clave se decodiza de forma independiente: valores no finitos, vacíos o desconocidos caen al valor por defecto sin afectar a los demás campos, igual que en ADR-031/044. Los ficheros `settings.txt` escritos por versiones anteriores siguen siendo válidos porque las claves ausentes conservan su default.
- Toda mutación sigue pasando por `EditorDocument::apply` o `EditorApp::apply` cuando afecta a la escena; estas preferencias son de la GUI, no marcan el documento como modificado ni entran en el esquema v2. No se añaden dependencias, tipos FFI, ventanas nativas ni render GPU.

## Consecuencias

- Al reabrir el editor se recupera la distribución de paneles, el panel central elegido, la cámara 3D y qué ventanas auxiliares se usaban, sin reconfigurar cada sesión.
- Un `settings.txt` manipulado a mano degrada solo el campo inválido; los límites de `layout.rs` y `clamp_camera` evitan paneles invisibles o cámaras degeneradas.
- La persistencia cubre preferencias de presentación, no documentos: ni la escena, ni su historial, ni los sidecars cambian por guardar el layout.
