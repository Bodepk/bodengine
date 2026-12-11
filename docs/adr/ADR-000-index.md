# ADR-000: Índice y proceso de decisiones

- Estado: Aceptada
- Fecha: 2026-11-24

## Contexto

El motor se construye por hitos incrementales y necesita un registro auditable de por qué se eligió cada tecnología y cada frontera entre módulos. Sin ese registro, las decisiones se rehacen y las excepciones se vuelven deuda invisible.

## Decisión

Toda decisión arquitectónica se documenta como un ADR numerado en este directorio, con estado `Propuesta`, `Aceptada`, `Pendiente de validar` o `Supersedida`. Un ADR se escribe **antes** de implementar la decisión que describe. Si la implementación difiere, se actualiza el ADR en el mismo commit o se crea uno nuevo que lo supere.

Los ADR no se editan para borrar el historial de una decisión: si cambia el criterio, se marca como `Supersedida` y se apunta al ADR nuevo.

## Índice

| ADR | Título | Estado |
| --- | --- | --- |
| [001](ADR-001-stack.md) | Stack tecnológico y restricción de dependencias | Aceptada |
| [002](ADR-002-workspace.md) | Workspace, features y límites entre crates | Aceptada |
| [003](ADR-003-math.md) | Tipos matemáticos propios y conversores | Aceptada |
| [004](ADR-004-ffi.md) | Frontera cxx y firma de `EngineConfig` | Aceptada |
| [005](ADR-005-loop.md) | Bucle de paso fijo a 60 Hz | Aceptada |
| [006](ADR-006-winit.md) | winit 0.30 confinado en `lunar_platform` | Aceptada |
| [007](ADR-007-editor.md) | Editor como crate opcional | Aceptada |
| [008](ADR-008-scenes.md) | Formato de escenas | Aceptada |
| [009](ADR-009-render.md) | Render `wgpu` y tamaños de surface degenerados | Aceptada |
| [010](ADR-010-physics2d.md) | Física 2D con `rapier2d` | Aceptada |
| [011](ADR-011-physics3d.md) | Física 3D con `rapier3d` | Aceptada |
| [012](ADR-012-assets-image.md) | Assets de imagen y crate `lunar_assets` | Aceptada |
| [013](ADR-013-assets-gltf.md) | Assets glTF en `lunar_assets` | Aceptada |
| [014](ADR-014-audio.md) | Audio con `rodio` y crate `lunar_audio` | Aceptada |
| [015](ADR-015-editor.md) | Núcleo de editor H10 | Aceptada |
| [016](ADR-016-cross-platform.md) | Pulido multiplataforma H11 | Aceptada |
| [017](ADR-017-demo-render.md) | Gancho de frame y triángulo de demo | Aceptada |
| [018](ADR-018-sprite-platformer.md) | Juego de plataformas con sprites | Aceptada |
| [019](ADR-019-editor-ui.md) | Interfaz gráfica del editor | Aceptada |
| [020](ADR-020-visual-editor.md) | Editor visual con assets arrastrables | Aceptada |
| [021](ADR-021-cpp-scripting.md) | Scripting C++ de primera clase | Aceptada |
| [022](ADR-022-cpp-sdk.md) | SDK C++ distribuible | Aceptada |
| [023](ADR-023-cpp-mouse-input.md) | Input de ratón y viewport en C++ | Aceptada |
| [024](ADR-024-cpp-audio.md) | Audio desde C++ | Aceptada |
| [025](ADR-025-cpp-3d.md) | Servicios 3D en la bridge C++ | Aceptada |
| [026](ADR-026-cpp-scene-documents.md) | Documentos de escena y recarga desde C++ | Aceptada |
| [027](ADR-027-scene-v2-sprites.md) | Escenas v2 con sprites, animación y prefabs | Aceptada |
| [028](ADR-028-diagnostics-replay.md) | Diagnósticos, replay de input y hashes de estado | Aceptada |
| [029](ADR-029-release-0-2-0.md) | Publicación de `v0.2.0` | Aceptada |
| [030](ADR-030-inspector-componentes.md) | Inspector completo y edición de componentes | Aceptada |
| [031](ADR-031-preferencias-editor.md) | Preferencias persistentes del editor | Aceptada |
| [032](ADR-032-vista-3d-cpu-editor.md) | Vista 3D CPU en el editor | Aceptada |
| [033](ADR-033-scripting-fase2.md) | Scripting de Fase 2 en el editor | Aceptada |
| [034](ADR-034-guids-assets-editor.md) | GUIDs de assets en el editor | Aceptada |
| [035](ADR-035-prefabs-editor.md) | Prefabs en el editor | Aceptada |
| [036](ADR-036-import-options-reimport.md) | Opciones de importación y reimportado | Aceptada |
| [037](ADR-037-modos-viewport.md) | Modos de sombreado del viewport 3D | Aceptada |
| [038](ADR-038-content-browser-vistas-dnd.md) | Vistas del content browser y DnD tipado | Aceptada |
| [039](ADR-039-consola-comandos-editor.md) | Consola de comandos del editor | Aceptada |
| [040](ADR-040-scripts-map-diagnosticos.md) | Formato de scripts.map.txt y diagnósticos | Aceptada |
| [041](ADR-041-snap-rotacion-escala.md) | Snap de rotación y escala en el editor | Aceptada |
| [042](ADR-042-timeline-animaciones.md) | Timeline de animaciones en el editor | Supersedida por ADR-060 en edición/scrub |
| [043](ADR-043-propagar-prefabs.md) | Propagar cambios de prefab a instancias | Aceptada |
| [044](ADR-044-persistencia-vistas-editor.md) | Persistencia del sombreado 3D y de la vista de assets | Aceptada |
| [045](ADR-045-historial-editor.md) | Historial de undo/redo con etiquetas | Aceptada |
| [046](ADR-046-validacion-escena-editor.md) | Validación de escena en el editor | Aceptada |
| [047](ADR-047-materiales-pbr-editor.md) | Materiales PBR editor-owned y previsualización CPU | Aceptada |
| [048](ADR-048-fuera-fase-shaders-gpu.md) | Fuera de Fase 3: shader graph, shaders de usuario y PBR GPU | Aceptada |
| [049](ADR-049-materiales-en-viewport-3d.md) | Materiales del editor en el viewport 3D y asignación por entidad | Aceptada |
| [050](ADR-050-luces-editor-viewport.md) | Luces del editor en el viewport 3D | Aceptada |
| [051](ADR-051-entorno-cielo-cpu-viewport.md) | Entorno y cielo CPU del viewport 3D | Aceptada |
| [052](ADR-052-primitivas-3d-rejilla.md) | Primitivas 3D de prueba y rejilla finita del suelo | Aceptada |
| [053](ADR-053-depuracion-colisionadores-editor.md) | Depuración de colisionadores en los viewports del editor | Aceptada |
| [054](ADR-054-contrato-entrada-foco-presentacion.md) | Contrato de flancos de entrada, foco y presentación del frame | Aceptada |
| [055](ADR-055-volumen-y-ciclo-audio.md) | Volumen efectivo y ciclo de vida de las reproducciones | Aceptada |
| [056](ADR-056-recursos-ecs-y-tiempo.md) | Recursos ECS y tiempo para sistemas del motor | Aceptada |
| [057](ADR-057-api-fisica-y-guardado-editor.md) | API de física completa y guardado atómico del editor | Aceptada |
| [058](ADR-058-cierre-informe-tecnico.md) | Ciclo de vida de sprites, límites GPU y cierre del informe técnico | Aceptada |
| [059](ADR-059-fase-4-alcance.md) | Fase 4 del editor: alcance y límites | Aceptada |
| [060](ADR-060-timeline-editable.md) | Timeline de animación editable | Aceptada |
| [061](ADR-061-persistencia-layout-vistas.md) | Persistencia del layout y del estado de vista | Aceptada |
| [062](ADR-062-validacion-accionable.md) | Validación accionable: filtros y exportación | Aceptada |
| [063](ADR-063-barra-viewport-iconos-ayuda.md) | Barra del viewport compacta y ayuda por hover | Aceptada |
| [064](ADR-064-editor-ui-editor-owned.md) | Editor de UI del juego como datos editor-owned (E56) | Aceptada |
| [065](ADR-065-preview-contrato-bridge.md) | Contrato de vista previa compatible con la bridge (E57) | Aceptada |
| [066](ADR-066-fase-5-conexion-observacional.md) | Fase 5 del editor: conexión observacional del Play | Aceptada |
| [067](ADR-067-adaptador-frames-bridge.md) | Adaptador Rust de frames entre el preview y la bridge (E58) | Aceptada |
| [068](ADR-068-hud-diagnostico-preview.md) | HUD de diagnóstico del Play (E59) | Aceptada |
| [069](ADR-069-exportacion-replay-preview.md) | Exportación del replay del Play (E60) | Aceptada |
| [070](ADR-070-importacion-reproduccion-preview.md) | Importación y reproducción del replay del Play (E61) | Aceptada |
| [071](ADR-071-comandos-preview-y-validacion.md) | Comandos de consola `preview` y validación de replays (E62) | Aceptada |
| [072](ADR-072-fase-6-cierre-ciclo-play.md) | Fase 6 del editor: cierre del ciclo del Play | Aceptada |
| [073](ADR-073-exportacion-replay-consola.md) | Exportación del replay desde la consola (E63) | Aceptada |
| [074](ADR-074-descarte-preview-cambio-escena.md) | Descarte del Play al cambiar de escena (E64) | Aceptada |
| [075](ADR-075-atajos-ciclo-replay.md) | Atajos del ciclo de replay (E65) | Aceptada |
| [076](ADR-076-soltar-replay-editor.md) | Soltar un replay en el editor (E66) | Aceptada |
| [077](ADR-077-persistencia-ruta-replay.md) | Persistencia de la ruta de replay y cierre de la Fase 6 (E67) | Aceptada |
| [078](ADR-078-fase-7-fiabilidad-replay.md) | Fase 7 del editor: fiabilidad y trazabilidad del replay | Aceptada |
| [079](ADR-079-exportacion-replay-ruta-explicita.md) | Exportación del replay a una ruta explícita (E68) | Aceptada |
| [080](ADR-080-cabecera-y-hash-obligatorios.md) | Cabecera y hash obligatorios en el replay (E69) | Aceptada |
| [081](ADR-081-limite-frames-replay.md) | Límite de frames al cargar un replay (E70) | Aceptada |
| [082](ADR-082-estado-verificacion-replay.md) | Estado de verificación del replay en sesión y HUD (E71) | Aceptada |
| [083](ADR-083-cierre-fase-7.md) | Cierre de la Fase 7 del editor (E72) | Aceptada |
| [084](ADR-084-fase-8-productividad-editor.md) | Fase 8 del editor: productividad y trazabilidad | Aceptada |
| [085](ADR-085-filtro-busqueda-jerarquia.md) | Filtro de búsqueda en la jerarquía (E73) | Aceptada |
| [086](ADR-086-seleccion-entidades-consola.md) | Selección de entidades desde la consola (E74) | Aceptada |
| [087](ADR-087-contadores-categoria-validacion.md) | Contadores por categoría en la validación (E75) | Aceptada |
| [088](ADR-088-consolidacion-exportacion-validacion.md) | Consolidación de la exportación del informe de validación (E76) | Aceptada |
| [089](ADR-089-cierre-fase-8.md) | Cierre de la Fase 8 del editor (E77) | Aceptada |
| [090](ADR-090-particion-app-rs-helpers.md) | Primera partición de `app.rs`: helpers puros (E78) | Aceptada |
| [091](ADR-091-particion-app-rs-preferencias.md) | Partición de `app.rs`: preferencias (E79) | Aceptada |
| [092](ADR-092-particion-app-rs-seleccion-comandos.md) | Partición de `app.rs`: selección y comandos de entidad (E80) | Aceptada |
| [093](ADR-093-particion-app-rs-sidecars.md) | Partición de `app.rs`: carga de sidecars (E81) | Aceptada |
| [094](ADR-094-particion-app-rs-assets-guid.md) | Partición de `app.rs`: assets y GUID (E82) | Aceptada |
| [095](ADR-095-particion-app-rs-play-replay.md) | Partición de `app.rs`: play y replay (E83) | Aceptada |
| [096](ADR-096-presentacion-gpu-mallas.md) | Presentación GPU de mallas 3D en el bucle C++ (E84) | Aceptada |
| [097](ADR-097-preparacion-verificacion-gpu.md) | Preparación headless de la verificación GPU (E85) | Aceptada |
| [098](ADR-098-particion-app-rs-draw-scene-io.md) | Partición de `app.rs`: dibujo y ciclo de escena (E86–E88) | Aceptada |
| [099](ADR-099-persistencia-sesion-editor.md) | Persistencia de la sesión del editor (E89) | Aceptada |
| [100](ADR-100-paridad-consola.md) | Paridad de comandos de la consola (E90) | Aceptada |
| [101](ADR-101-sprite-meta-timeline.md) | Edición de `SpriteMeta` desde la timeline (E91) | Aceptada |
| [102](ADR-102-reconciliacion-prefabs.md) | Reconciliación estructural de prefabs (E92) | Aceptada |
| [103](ADR-103-fase-10-flujo-escenas-animacion.md) | Fase 10 del editor: flujo de escenas y animación | Aceptada |
| [104](ADR-104-gestion-escenas-recientes.md) | Gestión de escenas recientes (E93) | Aceptada |
| [105](ADR-105-persistencia-timeline.md) | Persistencia del estado de la timeline (E94) | Aceptada |
| [106](ADR-106-edicion-clips-timeline.md) | Duplicado y reordenación de clips (E95) | Aceptada |
| [107](ADR-107-recarga-escena-disco.md) | Recarga de la escena desde disco (E96) | Aceptada |
| [108](ADR-108-cierre-fase-10.md) | Cierre de la Fase 10 del editor (E97) | Aceptada |
| [109](ADR-109-fase-11-pulido-editor.md) | Fase 11 del editor: pulido de consola, timeline, vista 3D y disco | Aceptada |
| [110](ADR-110-historial-comandos-consola.md) | Historial de comandos acotado y persistente (E98) | Aceptada |
| [111](ADR-111-copiar-pegar-clips.md) | Copiar y pegar clips entre sprites (E99) | Aceptada |
| [112](ADR-112-encuadrar-vista-3d.md) | Encuadrar la vista 3D (E100) | Aceptada |
| [113](ADR-113-aviso-cambios-externos.md) | Aviso de cambios externos en la escena abierta (E101) | Aceptada |
| [114](ADR-114-cierre-fase-11.md) | Cierre de la Fase 11 del editor (E102) | Aceptada |
| [115](ADR-115-fase-12-productividad-editor.md) | Fase 12 del editor: productividad y recuperación | Aceptada |
| [116](ADR-116-ocultar-bloquear-entidades.md) | Ocultar y bloquear entidades desde la jerarquía (E103) | Aceptada |
| [117](ADR-117-alinear-distribuir-seleccion.md) | Alinear y distribuir la selección (E104) | Aceptada |
| [118](ADR-118-autoguardado-recuperacion.md) | Autoguardado y recuperación tras un cierre inesperado (E105) | Aceptada |
| [119](ADR-119-reparacion-dependencias-assets.md) | Reparación de dependencias de assets y GUIDs (E106) | Aceptada |
| [120](ADR-120-cierre-fase-12.md) | Cierre de la Fase 12 del editor (E107) | Aceptada |
| [121](ADR-121-fase-13-editor-ui-prefabs.md) | Fase 13 del editor: cierre de assets y edición visual de UI | Aceptada |
| [122](ADR-122-reparacion-prefabs.md) | Reparación de dependencias en plantillas de prefab (E108) | Aceptada |
| [123](ADR-123-seleccion-multiple-ui.md) | Selección múltiple y alineación de widgets de UI (E109) | Aceptada |
| [124](ADR-124-manipulacion-directa-ui.md) | Manipulación directa de widgets en el lienzo de UI (E110) | Aceptada |
| [125](ADR-125-autoguardado-configurable.md) | Autoguardado configurable y gestión de recuperación (E111) | Aceptada |
| [126](ADR-126-cierre-fase-13.md) | Cierre de la Fase 13 del editor (E112) | Aceptada |
| [127](ADR-127-fase-14-runtime-datos-sin-gpu.md) | Fase 14: paridad de datos 2D sin GPU | Aceptada |
| [128](ADR-128-animacion-sprites-cpu.md) | Evaluación de animación de sprites en CPU (H55) | Aceptada |
| [129](ADR-129-instanciacion-prefabs-bridge.md) | Instanciación de prefabs en runtime/bridge (H56) | Aceptada |
| [130](ADR-130-read-model-escena-v2-cpp.md) | Read-model de escena v2 desde C++ (H57) | Aceptada |
| [131](ADR-131-smoke-cpp-headless-escena-v2.md) | Smoke C++ headless de escena v2 (prefab + animación) (H58) | Aceptada |
| [132](ADR-132-cierre-fase-14.md) | Cierre de la Fase 14 runtime de datos 2D sin GPU (H59) | Aceptada |
| [133](ADR-133-fase-15-paridad-consulta-escena-v2-sin-gpu.md) | Fase 15: paridad de consulta de escena v2 sin GPU | Aceptada |
| [134](ADR-134-read-model-v2-colliders-mesh-lookup.md) | Read-model v2 aditivo para colisionadores, malla y lookup por id (H60) | Aceptada |
| [135](ADR-135-world-transform-escena-v2-cpu.md) | Transform mundial determinista de escena v2 en CPU (H61) | Aceptada |
| [136](ADR-136-smoke-cpp-headless-consulta-v2-world-transform.md) | Smoke C++ headless de consulta v2/world transform y cierre Fase 15 (H62) | Aceptada |

## Consecuencias

- Cada commit que introduce una decisión nueva debe tocar su ADR o crear uno.
- Las desviaciones del stack aprobado se registran como `Supersedida` + ADR nuevo, nunca como cambio silencioso.
- `README.md` mantiene el resumen; los ADR mantienen el detalle.
