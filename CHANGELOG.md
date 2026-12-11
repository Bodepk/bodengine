# Changelog

Todas las decisiones de compatibilidad están en [`docs/adr`](docs/adr/ADR-000-index.md).

## [Unreleased]

### Añadido

- ADR-127/ADR-128 (H55, sin GPU): evaluación determinista de animación de sprites en CPU (`AnimationClip::sample`, `AnimationSample`) en `lunar_scenes`, y consulta aditiva C++ `scene_sprite_animation_sample` en `lunar_bridge` para muestrear clips por entidad/tiempo sin render.
- ADR-129 (H56, sin GPU): instanciación de prefabs desde la bridge C++ (`scene_instantiate_prefab`) reutilizando `Scene::instantiate_prefab` y `EditorCommand::PasteEntities`, con ids remapeados, undo/redo y sin escritura en disco.
- ADR-130 (H57, sin GPU): read-model aditivo de escena v2 en la bridge C++ (`scene_name`, prefabs, `EntityInfoV2`, sprite/clip/audio/prefab ref) para consultar datos en runtime/headless sin exponer tipos internos.

- ADR-131 (H58, sin GPU): smoke C++ headless (`examples/cpp_smoke`) que carga una escena v2, instancia un prefab y verifica muestreo determinista de animación por ticks/ns usando la bridge C++; incluye fixture `examples/cpp_smoke/assets/smoke_v2.scene.json`.
- ADR-132 (H59, cierre Fase 14): cierre documental de la Fase 14 (runtime de datos 2D sin GPU). Verificación reproducible sin GPU: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo check -p lunar --all-features` y smoke C++ headless H58 compilado/ejecutado. Sin cambios de ABI C++ 0.2.0, esquema v2 ni dependencias.

- ADR-133/ADR-134/135/136 (H60-H62, Fase 15 cerrada, sin GPU): read-model v2 aditivo en bridge C++ para consulta headless de colisionadores 2D/3D y mallas (`scene_entity_collider2d/3d`, `scene_entity_mesh`) y lookup por id (`scene_entity_exists`, `scene_entity_index_by_id` con sentinela `u32::MAX`); `Scene::world_transform(id)` determinista en CPU (composición TRS padre→hijo, defensivo) + `scene_entity_world_transform(index)` aditivo en bridge (`WorldTransformCpp`); smoke C++ headless (`examples/cpp_smoke`) extendido con fixture v2 para verificar lookup/colliders/mesh/world-transform. Sin cambios de ABI 0.2.0, sin cambios de esquema v2/PODs/firmas existentes, sin dependencias nuevas y sin rutas GPU.

- ADR-054: `InputState::edge_epoch()` y `clear_edges()` para distinguir flancos nuevos de pendientes, y callbacks aditivos `PlatformApp::on_cursor_left()` y `on_focus_lost()` sin cambios en la ABI `0.2.0`.
- ADR-055: `AudioPlayer::prune_finished()` para retirar reproducciones terminadas; los ids públicos de la bridge se podan en cada frame.
- ADR-056/H-04: `lunar_ecs::World` expone `insert_resource`, `get_resource` y `get_resource_mut`; `InputState` y el nuevo `lunar_core::Time` son recursos del `World`, y `minimal_game` incluye un sistema ECS que los consume.
- ADR-057/H-05: `PhysicsWorld2D`/`PhysicsWorld3D` exponen `set_linear_velocity`, `set_position`, `set_next_kinematic_position`, `lock_rotation`, `remove_collider`, `colliders_of`, sensores, eventos de colición y `drain_collision_events`; la bridge C++ añade símbolos nuevos (borrado de cuerpos y colisionadores, movimiento, sensores y consulta de eventos) sin tocar los POD ni las firmas existentes.
- ADR-057/M-07: `Scene::save_to_path` escribe a un temporal del mismo directorio, sincroniza y renombra de forma atómica; `EditorDocument::MAX_HISTORY` acota undo/redo y sus etiquetas a 200 pasos.
- ADR-058/M-03: `Renderer::remove_sprite` destruye la textura y retira los dibujos; la bridge añade `release_sprite`, suelta el RGBA en CPU tras la subida y descarta cada draw inválido sin vaciar el frame.
- ADR-058/M-04: `define_sprite` valida contra `device.limits().max_texture_dimension_2d` y la creación del dispositivo usa los límites del adaptador; `ImageStore` comprueba dimensiones leyendo solo la cabecera.
- ADR-058/M-07/M-08: detección de ciclos de jerarquía en O(n), `poll_scene_reload` filtra por fecha y longitud, `last_elapsed_ns` es siempre un delta y el replay se detiene al agotar sus frames.
- ADR-058/B-05: `Component::Collider2D` serializa como `collider2d` en v2, con `collider2_d` como alias de lectura para escenas anteriores y v1.
- Textos completos `LICENSE-MIT` y `LICENSE-APACHE` en la raíz, acordes con la licencia declarada en `Cargo.toml` (B-01).
- El editor gráfico pide confirmación antes de descartar cambios sin guardar al crear una escena nueva o abrir otra, con opciones de guardar, no guardar o cancelar.
- «Guardar como» en la barra de herramientas y desplegable de escenas recientes (hasta ocho rutas), persistido como texto plano en el directorio de configuración del usuario sin dependencias nuevas.
- Icono de la ventana y de la barra de tareas fijado en el repositorio para `lunar_editor_ui`, en lugar de depender del valor por defecto de eframe.
- Inspector completo de componentes v2 (ADR-030): edición de `SpriteMeta`, clips de animación y sus fotogramas, `PrefabRef`, colisionadores 2D/3D y rutas de asset; botones para añadir `Sprite` y `Prefab`.
- Comando `SetComponent { id, index, component }` en `lunar_editor`, validado y deshecho como los demás comandos.
- Selección rectangular en el lienzo (Shift/Ctrl para extenderla), atajo `F` para encuadrar la selección o toda la escena y coordenadas del cursor en unidades de mundo.
- Preferencias persistentes del editor (ADR-031): raíz de assets, centro y zoom de la cámara, rejilla y snap en `LunarEditor/settings.txt`, con valores por defecto por campo si el fichero falta o es inválido.
- Historial del estado del editor: un único método registra hasta 50 mensajes en memoria y el botón «Historial» de la barra de estado abre una ventana para consultarlos o limpiarlos.
- Atajos `Ctrl+O` para abrir la ruta del campo de texto y `Ctrl+Shift+S` para «Guardar como»; este último ya no dispara además un guardado normal.
- Explorador de escenas integrado en el botón «Buscar…» de la barra y de «Guardar como»: navegación por carpetas, lista de `.json`, selección y doble clic para aceptar, sin diálogo nativo ni dependencias nuevas.
- E1 del editor: layout con límites numéricos en `layout.rs`, ventana mínima 1280×720 que garantiza un viewport de 400×300 y consola acoplada con filtros Info/Avisos/Errores y contadores.
- E2 del editor: menú «+ Crear» con plantillas que reutilizan componentes v2 (vacía, sprite, audio, colisionador 2D, malla, cámara 2D y luz 2D) y herramientas de mover/rotar/escalar con `W`/`E`/`R`.
- E3 del editor: el panel de assets pasa a content browser con selector de carpeta, búsqueda, filtros por tipo, contador de visibles, selección con detalles y creación en el centro por doble clic o botón.
- E4 del editor: Play/Pause/Stop con simulación local de gravedad para colisionadores dinámicos, vista previa sin mutar la escena, restauración por instantánea al detener y atajos `Espacio`/`Esc`.
- E5 del editor: consola con búsqueda por texto, contador de visibles, tiempo relativo por entrada, agrupación de repetidos con `×N` y botón `Copiar` al portapapeles.
- E6 del editor: flujo completo crear→seleccionar→editar→guardar→Play cubierto por un test de integración headless; todas las acciones de escena (incluidos los botones de la barra) comparten el bloqueo durante Play y detener la simulación conserva el historial de undo/redo.
- ADR-032 V1: botón `2D`/`3D` en el lienzo, cámara orbital CPU con zoom y paneo, rejilla XZ, ejes y cajas alámbricas de las entidades, sin dependencias nuevas ni GPU en el editor.
- ADR-032 V2: selección por cajas proyectadas en 3D y gizmo de traslación X/Y/Z que envía un único `SetTransform` al soltar, respetando el bloqueo de Play, el snap de 0.25 y el undo/redo.
- Cierre de ADR-032: las plantillas de cámara y luz se dibujan como cruz de ejes en 3D, las etiquetas incluyen el id y `E`/`R` en modo 3D avisan en la consola de que rotar y escalar se hacen desde el inspector.
- E12 del editor: multi-selección compartida entre jerarquía y viewport (clic reemplaza, Ctrl alterna, Shift amplía el rango en orden jerárquico), caja de selección 2D con un único tirador de movimiento de grupo y comandos atómicos `SetTransforms` y `DeleteEntities`, de modo que arrastrar o borrar N entidades deja una sola entrada de undo.
- E13 del editor: menú «Editar» con duplicar/copiar/cortar/pegar y atajos `Ctrl+D`/`Ctrl+C`/`Ctrl+X`/`Ctrl+V`; duplicar y pegar N entidades son comandos atómicos (`DuplicateEntities`/`PasteEntities`) con ids nuevos y jerarquía interna remapeada, y el portapapeles sobrevive a abrir otra escena.
- E14 del editor: gizmo único para toda la selección en 2D y 3D, con selector Global/Local (`Q`, persistido en preferencias). En Global el origen es el centro del grupo y los ejes son del mundo; en Local es el origen de la entidad ancla y los ejes giran con ella. Rotar y escalar grupos en 2D y trasladar grupos en 3D dejan una sola entrada de undo.
- E15 del editor y ADR-035: guardar la selección como prefab con su jerarquía, instanciar de una a diez copias con ids nuevos, procedencia `PrefabRef` y borrado de plantillas que limpia referencias sin romper las instancias; guardar, instanciar y borrar son comandos atómicos con undo.
- E16 del editor y ADR-034: GUIDs estables en ficheros `.meta` junto a cada asset e índice `guid_index.txt`; al recargar, abrir o guardar se resuelven las rutas movidas en un solo paso de undo, se muestran las referencias rotas y el content browser muestra el GUID del asset seleccionado. El esquema de escenas y la API pública del motor no cambian.
- E42 del editor y ADR-042: ventana «Timeline de animación» con reproducción de clips de sprite (bucle, velocidad y fotograma actual) en memoria, sin mutar la escena ni persistirse; se abre desde el inspector.
- ADR-059: define el alcance de la Fase 4 del editor (E53–E57), mantiene el stack `egui`/`eframe` sin dependencias nuevas y deja `H22` incompleto hasta cerrar la fase.
- E53 del editor y ADR-060: la timeline añade y borra clips, renombra, ajusta `fps` y bucle, alterna celdas con clic y hace *scrub* arrastrando; cada cambio pasa por `EditorCommand::SetAnimationClips` validado y con undo/redo, también desde sprites sin clips.
- ADR-061: extiende `settings.txt` con el layout de paneles, el panel central 2D/3D, la cámara orbital y las ventanas auxiliares abiertas, manteniendo la decodificación tolerante y los límites existentes.
- E54 del editor: los anchos de jerarquía/assets/inspector y el alto de la consola se guardan al arrastrar, el modo 2D/3D al conmutarlo, la cámara al orbitar/desplazar/aceder con la rueda y las ventanas al abrir/cerrar; los informes, filtros y estado de Play siguen siendo transitorios.
- ADR-062: los problemas de validación pasan a tener categoría y entidad, con filtros por severidad, texto y categoría; la exportación es texto plano con nombre único, sin autoreparación.
- E55 del editor: la ventana de validación muestra totales y filtrados, y «Exportar informe» escribe el informe completo junto a la escena con sufijo si el destino ya existe, sin tocar la escena ni sus sidecars.
- ADR-063: los botones de los viewports conservan sus etiquetas; solo la guía de atajos se traslada a un panel contextual por hover, y los controles de Play se comparten entre 2D y 3D sin persistir el estado ni cambiar el esquema v2.
- E56 del editor y ADR-064: ventana «Editor de UI» con widgets editor-owned en `ui.map.txt`, GUID opacos para widgets y GUID de assets para imágenes, vista previa 2D, categoría `UI` en la validación, `EditorCommand::UiEdit` con undo/redo y persistencia de la ventana en `settings.txt`; sin componentes v2, bridge ni consumo en runtime.
- E57 del editor y ADR-065: `lunar_editor::preview` ofrece `PreviewInput`, `PreviewFrame`, `PreviewSession` y `state_hash()` con reloj manual y códigos de la bridge; el Play de `editor_ui` consume ese contrato sin enlazar `lunar_bridge`, sin GPU, hilos ni dependencias nuevas. Cierra la Fase 4 y marca `H22` como completada.
- ADR-066 y E58/ADR-067: Fase 5 de conexión observacional y adaptador Rust `replay_frame_from_preview`/`preview_frame_from_replay` en `lunar_bridge`, con reexportación de `ReplayFrameCpp` sin tocar la ABI `0.2.0` ni los POD existentes.
- E59 del editor y ADR-068: HUD de diagnóstico del Play en los viewports 2D y 3D con contadores, tiempo, descartes, input y `state_hash()`, sin ventanas ni preferencias nuevas.
- E60 del editor y ADR-069: exportación determinista de la grabación a `<escena>.preview.txt`, con nombre único, cabecera y hash, botón en la barra de Play y sin mutar escena ni historial.
- E61 del editor y ADR-070: importación de replays `.preview.txt` con el explorador integrado y reproducción determinista desde la instantánea de la escena, con verificación del hash de cabecera.
- E62 del editor y ADR-071: comandos de consola `preview status|record|replay|validate|stop` y categoría `Preview` en la validación; cierre de la Fase 5 del editor.
- E63 del editor y ADR-073: `preview export` y `EditorApp::export_preview_replay()` reutilizan la exportación del botón con nombre único y sin mutar el documento.
- E64 del editor y ADR-074: crear, abrir o cargar otra escena descarta la sesión de Play, la huella, las incidencias `Preview` y la ruta de replay.
- E65 del editor y ADR-075: atajos `Ctrl+Mayús+E/R/V` para exportar, reproducir y validar el replay desde el teclado.
- E66 del editor y ADR-076: soltar un `.preview.txt` sobre la ventana carga y reproduce el replay sin diálogos nuevos.
- E67 del editor y ADR-077: la última ruta de replay se persiste en `settings.txt` y se recalcula al cambiar de escena; cierre de la Fase 6 del editor.
- E68 del editor y ADR-079: `preview export [ruta]` admite un destino explícito con nombre único y lo recuerda como ruta sugerida.
- E69 del editor y ADR-080: el codec exige cabecera y hash válido, e informa de cabecera ausente, hash duplicado o hash inválido.
- E70 del editor y ADR-081: la carga de replays se limita a 10 000 frames con error localizado al superar el límite.
- E71 del editor y ADR-082: el resultado de la verificación persiste en la sesión y se muestra en `preview status` y en el HUD de los dos viewports.
- E72 y ADR-083: cierre documental de la Fase 7 del editor (E68–E71), sin cambios de código.
- E73 del editor y ADR-085: búsqueda por nombre o id en la jerarquía, conservando los ancestros de las coincidencias.
- E74 del editor y ADR-086: comando `select <id>` para enfocar entidades desde la consola con el ancla de selección intacta.
- E75 del editor y ADR-087: contadores por categoría en el panel de validación, calculados sobre las incidencias visibles.
- E76 del editor y ADR-088: exportación del informe con nombre único y escritura atómica, disponible también como `validation export [ruta]`.
- E77 y ADR-089: cierre documental de la Fase 8 del editor (E73–E76), sin cambios de código.
- E78 del editor y ADR-090: primera partición de `app.rs`, con `sidecar_path` y `describe_guid_changes` movidos a `scripts.rs` y `guids.rs`.
- E79 del editor y ADR-091: proyección de preferencias y acotamiento de paneles movidos a `settings.rs`, sin cambios en `settings.txt`.
- E80 del editor y ADR-092: selección y comandos de entidad extraídos a `commands.rs`, con delegados en `EditorApp`.
- E81 del editor y ADR-093: carga y huella de los cinco sidecars movidas a `scripts.rs`, `materials.rs`, `lights.rs`, `environment.rs` y `ui.rs`.
- E82 del editor y ADR-094: operaciones de GUID y de assets movidas a `guids.rs` y `assets.rs`, con delegados en `EditorApp`.
- E83 del editor y ADR-095: ciclo de Play y manejo de replay movidos a `play.rs`; se cierra H27 con la partición de `app.rs`.
- ADR-096: decide el pase GPU de mallas con profundidad en `lunar_render` y su conexión desde `lunar_bridge`, sin cambiar la ABI `0.2.0` ni introducir `wgpu` en `editor_ui`.
- E84 y ADR-096: `lunar_render` añade la feature opcional `mesh3d` con pase de mallas, profundidad `Depth32Float` e iluminación Lambert fija; `lunar_bridge` entrega las órdenes validadas en `flush_render` y se cierra H28 sin tocar la ABI ni el editor.
- ADR-097: decide la preparación headless de la verificación GPU (validación WGSL con `naga`, opción de adaptador fallback e instantánea CPU del frame de mallas) sin ejecutar GPU en CI.
- E85 y ADR-097: `mesh.wgsl` se valida en tests puros, `lunar_platform` lee `RMOTOR_FORCE_FALLBACK_ADAPTER` para seleccionar un adapter software y `lunar_render` expone `MeshFrameSnapshot`; H29 queda cerrado sin tocar la ABI ni `editor_ui`.
- ADR-098: la Fase 9 particiona `app.rs` en `draw.rs` (dibujo, inspector y ventanas) y `scene_io.rs` (crear, abrir, guardar y recientes), manteniendo el núcleo transaccional y los sidecars en `app.rs`.
- ADR-099: `settings.txt` persistirá el tamaño, la posición y el maximizado de la ventana, los filtros de validación y la búsqueda de la jerarquía, con decodificación tolerante y sin dependencias nuevas.
- ADR-100: la consola incorporará `undo`, `redo`, `duplicate`, `copy`, `cut`, `paste`, `parent`, `move` y `open`, reutilizando los comandos y el bloqueo de Play existentes.
- ADR-101: `EditorCommand::SetSpriteMeta` permitirá editar recorte y `fps` por defecto desde la timeline con validación y undo, conservando asset y clips.
- ADR-102: la reconciliación estructural de prefabs sustituirá instancias divergentes por la plantilla, conservando la traslación de la raíz y reportando ambigüedades en un solo paso de undo.
- E86–E88 y ADR-098: `app.rs` se divide en `draw.rs` (dibujo, inspector y ventanas) y `scene_io.rs` (crear, abrir, guardar, recientes y consola), sin cambiar el comportamiento ni el núcleo transaccional; se corrige el README sobre la presentación GPU de mallas. H30 queda cerrado.
- E89 y ADR-099: `settings.txt` guarda y restaura el tamaño, la posición y el maximizado de la ventana, los filtros de validación y la búsqueda de la jerarquía; los valores inválidos o antiguos caen a los defaults sin tocar la escena. H31 queda cerrado.
- E90 y ADR-100: la consola incorpora `undo`, `redo`, `duplicate`, `copy`, `cut`, `paste`, `parent`, `move` y `open`, con ayuda y autocompletado actualizados; `load` se conserva como alias y todas las mutaciones reutilizan el historial, la validación y el bloqueo de Play. H32 queda cerrado.
- E91 y ADR-101: `EditorCommand::SetSpriteMeta` edita el recorte y el `fps` por defecto conservando asset, clips y bucle; la timeline envía los cambios con undo y rechaza metas que dejarían fotogramas fuera de la hoja. H33 queda cerrado.
- E92 y ADR-102: `EditorCommand::ReconcilePrefab` sustituye solo las instancias divergentes con ids nuevos, conserva la traslación de cada raíz y rechaza reemplazos ambiguos o inválidos en un solo paso de undo; la jerarquía añade «Reconciliar» y H34 cierra la Fase 9.
- ADR-103: la Fase 10 del editor define E93–E97 para gestionar recientes, persistir la timeline, duplicar y reordenar clips y recargar la escena desde disco, sin GPU, hilos, ABI ni dependencias nuevas.
- ADR-104: las escenas recientes podrán quitarse una a una y limpiarse desde el menú, marcando las rutas ausentes sin podar la lista automáticamente ni cambiar `recent.txt`.
- ADR-105: `settings.txt` persistirá el clip y el tiempo de la timeline solo cuando la reproducción esté detenida; el resto del estado de la ventana sigue siendo transitorio.
- ADR-106: la timeline podrá duplicar clips con nombres únicos y subirlos o bajarlos, reutilizando `SetAnimationClips` con validación y undo.
- ADR-107: el editor podrá recargar la escena actual desde disco con el aviso de cambios sin guardar, sin escribir en la escena ni en sus sidecars.
- ADR-108: el cierre de la Fase 10 actualizará README y CHANGELOG, ejecutará la verificación completa y no introducirá código nuevo.
- ADR-109: la Fase 11 del editor define E98–E102 para acotar y persistir el historial de comandos, pegar clips entre sprites, encuadrar la vista 3D y avisar de cambios externos, sin GPU, hilos, ABI ni dependencias nuevas.
- ADR-110: el historial de comandos se limitará a 100 entradas, deduplicará consecutivas y se guardará como líneas `console_history=` en `settings.txt` con lectura tolerante.
- ADR-111: un portapapeles de clips transitorio permitirá copiar un clip y pegarlo en otro sprite con nombre único, validación contra la hoja de destino y un único `SetAnimationClips` con undo.
- ADR-112: la vista 3D añadirá `F` y un botón «Encuadrar» que centra la cámara en la selección o en toda la escena con distancia calculada y persistida.
- ADR-113: el editor comparará la huella del archivo de escena y mostrará un aviso de recarga cuando cambie por fuera, sin recargar ni guardar automáticamente.
- ADR-114: el cierre de la Fase 11 actualizará README y CHANGELOG, ejecutará la verificación completa y no introducirá código nuevo.
- ADR-115: la Fase 12 del editor planifica ocultar y bloquear entidades, alinear y distribuir, autoguardado y recuperación, reparación de dependencias de assets y cierre documental, sin GPU, hilos, ABI ni dependencias nuevas.
- ADR-116: las entidades podrán ocultarse y bloquearse desde la jerarquía mediante el sidecar editor-owned `editor.map.txt`, sin tocar el esquema v2, con exclusión en viewports y rechazo central de comandos sobre entidades bloqueadas.
- ADR-117: la selección se podrá alinear en los ejes X/Y/Z al mínimo, centro o máximo y distribuir sus posiciones intermedias, usando los orígenes locales y el snap de 0,25 existente, con un único `SetTransforms` y sin tocar el esquema v2 ni la ABI.
- ADR-121: la Fase 13 del editor planifica reparar dependencias en plantillas de prefab, añadir selección múltiple, alineación, distribución y manipulación directa en el editor de UI, y hacer configurable el autoguardado, sin GPU, hilos, ABI ni dependencias nuevas.
- ADR-122: la validación y la reparación de assets cubrirán las entidades de las plantillas de prefab, agrupadas por plantilla, tipo y referencia, con un único `UpdatePrefab` por grupo y sin propagación automática a las instancias ni cambios en el esquema v2.
- ADR-123: el editor de UI tendrá selección múltiple, duplicado y borrado de todos los seleccionados, y alineación/distribución de `x`/`y` con los modos mínimo, centro y máximo, el snap existente y un único `UiEdit` por acción.
- ADR-124: el lienzo de UI permitirá seleccionar, arrastrar y redimensionar widgets con tiradores de esquina, respetando anclas y snap; cada gesto terminará en un único `UiEdit` y la vista seguirá siendo editor-owned.
- ADR-125: el intervalo de autoguardado se guardará en `settings.txt` con lectura tolerante y rango 5–300 segundos, y una ventana «Autoguardado y recuperación» permitirá consultar, recuperar, descartar o escribir la copia sin cambiar su formato.
- ADR-126: el cierre de la Fase 13 actualizará el roadmap y este registro, ejecutará la verificación reproducible disponible y dejará `H0`–`H54` cerrados sin cambios en el motor, los formatos persistidos ni las dependencias.
- E93 y ADR-104: `recent::remove` y los métodos `forget_recent`/`clear_recent` permiten quitar una escena o vaciar la lista desde «Abrir reciente», que marca las rutas ausentes como «(no encontrada)» sin podarlas ni tocar `recent.txt` más que al confirmar; H35 queda cerrado.
- E94 y ADR-105: `settings.txt` guarda `timeline_clip` y `timeline_elapsed` con validación tolerante y los restaura al arrancar; la sincronización espera a que la reproducción esté detenida y conserva la última combinación guardada mientras corre, y H36 queda cerrado.
- E95 y ADR-106: `timeline::duplicate_clip` genera copias con nombre único («copia», «copia 2», …) y `timeline::move_clip` reordena sin mutar la escena; los botones «Duplicar», «Subir» y «Bajar» envían `SetAnimationClips` con undo y H37 queda cerrado.
- E96 y ADR-107: «Recargar desde disco» relee la ruta actual con el aviso de cambios sin guardar, instala el documento con selección e historial limpios y no escribe en recientes ni cambia la ruta de replay; una lectura fallida deja intacto el documento y H38 queda cerrado.
- E97 y ADR-108: el cierre de la Fase 10 actualiza el roadmap y este registro, ejecuta la verificación completa y deja `H0`–`H39` cerrados sin cambios en la ABI, el esquema v2 ni las dependencias del editor.
- E98 y ADR-110: la consola limita el historial de comandos a 100 entradas, descarta la más antigua y las guarda como líneas `console_history=` en `settings.txt`; al enviar una línea se persisten con el resto de preferencias y las flechas no escriben, y H40 queda cerrado.
- E99 y ADR-111: la timeline gana «Copiar» y «Pegar» para llevar un clip entre sprites; `timeline::pasted_clip` reutiliza el nombre único de duplicado y `timeline::can_paste` valida los fotogramas contra el `SpriteMeta` de destino antes de enviar un único `SetAnimationClips` con undo, y H41 queda cerrado.
- E100 y ADR-112: `view3d::fit_camera` centra el objetivo en la caja envolvente y ajusta la distancia al menor campo de visión con un 20 % de margen, conservando `yaw` y `pitch`; el botón «Encuadrar (F)» y la tecla `F` encuadran la selección o toda la escena y persisten la cámara, y H42 queda cerrado.
- E101 y ADR-113: `EditorApp::scene_stamp` guarda la huella del archivo tras cargar o guardar, y `scene_changed_on_disk` la compara por frame; la barra superior muestra «⟳ Recargar desde disco», distingue los cambios sin guardar y usa `request_reload` sin recargar automáticamente, y H43 queda cerrado.
- E102 y ADR-114: el cierre de la Fase 11 actualiza el roadmap y este registro, ejecuta la verificación completa y deja `H0`–`H44` cerrados con la ABI, el esquema v2 y las dependencias del editor intactas.
- E103 y ADR-116: la jerarquía permite ocultar y bloquear entidades con el sidecar editor-owned `editor.map.txt`; las ocultas se excluyen de dibujo, picking, encuadre y colisionadores en 2D/3D, los comandos sobre entidades bloqueadas se rechazan antes del historial y los toggles no marcan la escena sucia, y H45 queda cerrado.
- E104 y ADR-117: el inspector ofrece alinear (mínimo, centro o máximo) y distribuir la selección en X/Y/Z con el snap existente; `align.rs` calcula destinos puros, la operación se envía como un único `SetTransforms` con undo, los no-ops no ensucian la escena y una entidad bloqueada cancela el lote, y H46 queda cerrado.
- E105 y ADR-118: el editor autoguarda cada 30 segundos la escena y los sidecars en un paquete generacional dentro de la configuración del usuario, sin tocar el archivo original; al arrancar tras un cierre inesperado ofrece recuperar o descartar la copia, la recuperación deja el documento sucio y el guardado manual o el cierre ordenado eliminan el paquete, y H47 queda cerrado.
- E106 y ADR-119: la validación lista las dependencias rotas de escena y UI y permite sustituirlas por assets compatibles en un solo paso de undo; «Revisar GUIDs» crea los `.meta` ausentes, reescribe `guid_index.txt` y aplica los alias de rutas movidas sin reparar nada en silencio, y H48 queda cerrado.
- E107 y ADR-120: el cierre de la Fase 12 actualiza el roadmap y este registro, corrige el enlace de ADR-117, ejecuta la verificación reproducible y deja `H0`–`H49` cerrados con la ABI, el esquema v2 y las dependencias del editor intactas.
- E108 y ADR-122: la validación informa de assets ausentes en las plantillas de prefab y «Dependencias rotas» repara cada plantilla con un único `UpdatePrefab` por grupo, sin propagar a las instancias ni tocar el esquema v2, y H50 queda cerrado.
- E109 y ADR-123: el editor de UI selecciona varios widgets con Ctrl/Cmd y Shift, duplica o borra el conjunto y alinea o distribuye sus coordenadas X/Y con el snap existente; cada operación es un único `UiEdit` con undo y `ui.map.txt` conserva su formato, y H51 queda cerrado.
- E110 y ADR-124: el lienzo de UI selecciona con clic, Ctrl/Cmd y Shift, mueve todos los seleccionados y redimensiona el widget primario desde las cuatro esquinas con anclas y snap; cada gesto es un único `UiEdit` con undo y `ui.map.txt` conserva su formato, y H52 queda cerrado.
- E111 y ADR-125: `settings.txt` guarda `autosave_seconds` con rango 5–300 y lectura tolerante; el reloj usa el intervalo configurado y la ventana «Autoguardado y recuperación» muestra el estado, permite autoguardar ahora, descartar la copia de la sesión y recuperar o descartar una copia pendiente, con el paquete generacional intacto y H53 cerrado.
- E112 y ADR-126: el cierre de la Fase 13 actualiza el roadmap y este registro, verifica formato, clippy, workspace, auditoría headless, all-features, build, enlaces y hash de la escena de ejemplo, y deja `H0`–`H54` cerrados con la ABI, el esquema v2, `ui.map.txt`, el paquete de recuperación y las dependencias del editor intactas.
- E43 del editor y ADR-043: comandos atómicos `ApplyPrefab`/`UpdatePrefab` y botones «Aplicar»/«Actualizar» en el inspector; propagan cambios entre la plantilla y sus instancias conservando la traslación de la raíz, con un solo paso de undo.
- E44 del editor y ADR-044: `shading_mode` y `asset_view` se guardan en `settings.txt` y se restauran al iniciar; los valores inválidos caen al default sin afectar a la escena.
- E45 del editor y ADR-045: ventana «Historial» con etiquetas de los comandos pendientes de deshacer/rehacer, salto a cualquier punto y sincronización con el historial de `scripts.map.txt`.
- E46 del editor y ADR-046: ventana «Validación de escena» con ids duplicados, plantillas y assets inexistentes, clips fuera de la hoja, scripts sin entidad y diagnósticos del juego; el informe es en memoria y no repara ni muta la escena. README y tabla de hitos puestos al día con E42–E46.
- E47 del editor y ADR-047: materiales editor-owned `.material.json` con GUID mediante `.meta` y `materials.map.txt`, con previsualización CPU determinista de 64×64 y sin tocar el esquema v2 ni la ABI.
- E48 del editor y ADR-049: asignación de materiales por entidad desde el inspector y la vista 3D, usada como factor de las caras en el modo `Iluminado`, con Undo/Redo.
- E49 del editor y ADR-050: luces editor-owned en `lights.map.txt` con edición de tipo, color, intensidad, dirección y alcance; el sombreado CPU suma ambiental y difusa con atenuación.
- E50 del editor y ADR-051: entorno editor-owned en `environment.txt` con cielo CPU de 48 bandas (`Sólido`/`Degradado`), presets y niebla opcional solo en `Lit`; sin HDRI, IBL ni GPU.
- E52 del editor y ADR-052: plantillas de primitivas 3D (cubo, plano, muro, columna y rampa) agrupadas en «Primitivas 3D» y rejilla finita de 20×20 unidades con casilla «Rejilla» persistida.
- E51 del editor y ADR-053: superposición de colisionadores 2D/3D con colores por cuerpo, plantilla «Colisionador 3D», botón «+ Col3D» y avisos de validación para dimensiones no finitas o no positivas.
- Auditoría headless de la interfaz completa: dibuja todos los hitos juntos a 1280×720, 1280×800 y 1600×900, comprueba textos y bordes de la barra y abre simultáneamente todas las ventanas sin panics.

### Cambiado

- La rotación del inspector se edita en grados (XYZ) y se convierte al cuaternión canónico en disco.
- El volumen y el autoplay se editan por componente `Audio`; desaparecen los controles globales del inspector.
- La confirmación de cambios sin guardar se muestra en la consola en vez de añadir una segunda fila a la barra de herramientas, y «Historial» se abre desde la consola.
- El lienzo muestra solo el tirador de la herramienta activa en lugar de los de escala y rotación a la vez; la barra del lienzo indica «Mover (W)», «Rotar (E)» o «Escalar (R)».
- `Shift+clic` ya no alterna como Ctrl: amplía el rango desde la última entidad anclada. Con varias entidades seleccionadas, el inspector indica qué id está editando.
- Duplicar añade el sufijo « copia» al nombre. Al copiar o cortar, los padres fuera de la selección pasan a ser raíces para que pegar en otra escena no produzca referencias inválidas.
- Antes, escalar y rotar solo tenían tirador para una entidad; ahora comparten el mismo gizmo de grupo que mover. El espacio elegido se guarda en `settings.txt` como `transform_space=global|local`.
- La barra superior se organiza en menús `Archivo`, `Editar` y `Ver`, con los controles secundarios en secciones plegables; el conmutador `2D`/`3D` está siempre en la barra superior, visible en ambos viewports.
- El contador de entidades pasa de la barra superior a la barra de estado (`Listo · N entidad(es)`) y el título «Lunar Editor» deja de repetirse junto a «Archivo».
- `AudioPlayer::set_volume` toma `&mut self` y guarda el volumen por reproducción (ADR-055); la ABI de `lunar_bridge` no cambia.
- `Engine::input_mut()` devuelve `Mut<'_, InputState>` del recurso ECS y `Engine::input()` deja de ser `const` (ADR-056); los llamadores que guardan el resultado mutable deben declararlo `mut`.
- `EditorDocument` descarta la entrada más antigua al superar 200 comandos (ADR-057); `undo_len`, `redo_len` y las etiquetas siguen alineadas.
- `show_grid3d` y `show_colliders` se guardan en `settings.txt` junto al resto de preferencias de visualización del editor.

### Corregido

- H-01: el plataformas en Rust dibuja tanto `Component::Image` de escenas v1 migradas como `Component::Sprite` nativas de v2, con tests de humo para ambas (antes la ventana quedaba vacía).
- H-02: los flancos de input sobreviven a frames sin substeps y se consumen solo en el primer substep; la bridge los entrega una sola vez por generación (test de 7 ms incluido).
- M-05: la plataforma pausa el bucle con `ControlFlow::Wait` cuando el frame se omite, reactiva el redraw al recuperar tamaño o foco y recrea la surface perdida conservando dispositivo y sprites.
- M-06: al perder el foco se liberan teclas y botones registrados y se invalidan flancos y cursor; `CursorLeft` también invalida el cursor. Escape sigue cerrando el bucle y `Key` no se amplía en este lote.
- H-03: los sprites se agrupan por tramos consecutivos, así que `[A, B, A]` conserva su orden de dibujo; los vectores de vértices y lotes se reutilizan entre frames.
- M-01/M-02: el volumen efectivo es `maestro × volumen de la reproducción` en lugar de pisarse, los bytes WAV se comparten con `Arc` y las reproducciones terminadas se podan también en la bridge.
- H-05: el plataformas bloquea la rotación del jugador y crea los `BodyType::Sensor` como cuerpo fijo con colisionador sensor, en lugar de ignorarlos (ADR-057).
- M-07: guardar una escena ya no trunca el fichero antes de escribir; un fallo deja intacta la versión anterior y no deja temporales.
- B-03: `run()` informa del error real de la ventana y la documentación aclara que los dibujos 2D sustituyen la lista del frame y que un `throw` en los callbacks C++ termina el proceso (ADR-058).
- B-06: la cámara del plataformas suaviza con `dt`, el suelo se comprueba con tres rayos y un salto no acumula impulsos mientras la tecla sigue pulsada; lo mismo en la versión C++.
- La cabecera de cada clip de animación mantiene su estado abierto al renombrar el clip, usando un id estable en lugar del título dinámico.
- Las entidades sin asset cargado vuelven a ser seleccionables y arrastrables en el lienzo, con un cuerpo de 1×1 unidades antes de escala.
- El explorador de escenas ya no se queda atrapado en `examples`: parte de una ruta absoluta, «Subir» llega hasta la raíz y la vista «Equipo» lista las unidades disponibles.
- El conmutador `2D`/`3D` ya no desaparece al pasar a la vista 3D ni se desborda del panel central a 1280 px; el contador de entidades deja de dibujarse fuera de la ventana.

## [0.2.0] — 2026-11-25

Primera actualización de API desde `v0.1.0`: scripting C++ de primera clase, SDK instalable, servicios 3D y edición de escenas desde C++, escenas v2 y diagnósticos deterministas. La versión del workspace y la del SDK pasan a `0.2.0` (ADR-029).

### Añadido

- Editor gráfico opcional `lunar_editor_ui` con `egui`/`eframe` 0.37: jerarquía, inspector de nombre/transformación/padre/componentes, selección, undo/redo, abrir/guardar JSON y atajos de teclado (ADR-019).
- Feature raíz `editor_ui`, que implica `editor` y queda fuera de `default`.
- Pipeline de sprites en `lunar_render`: `SpriteId`, `SpriteDraw` y `SpriteError`, con hojas de fotogramas, blending alfa y sampler `Nearest` (ADR-018).
- Ejemplo `sprite_platformer`: plataformas 2D con física Rapier, animación del jugador, cámara, manzanas y meta, usando `platformer.scene.json`.
- Sprites CC0 de Pixel Adventure 1 copiados al ejemplo con nombres descriptivos y procedencia en `assets/ASSETS.md`.
- Editor visual en `lunar_editor_ui` (ADR-020): panel de assets con ruta configurable y recarga recursiva, texturas `egui` de PNG/JPEG, lienzo 2D con rejilla, zoom/paneo, selección múltiple, arrastre de assets, gizmos de escala/rotación y jerarquía reordenable o reparentable por arrastre.
- Comandos `MoveEntity` y `DuplicateEntity` en `lunar_editor`, validados y deshechos como los demás; `Ctrl+D` duplica la selección en la GUI.
- API C++ de primera clase en `lunar_bridge` (ADR-021): clase abstracta `Game`, bucle de ventana gestionado por Rust, servicios de input, escenas, imágenes, física 2D y viewport, y órdenes de dibujo `SpriteDrawCpp` que Rust convierte en `SpriteDraw`.
- Ejemplo `examples/cpp_platformer`: el plataformas canónico con toda la lógica de juego en C++ y los mismos assets y escena v1; modo `--headless` para verificación determinista.
- SDK C++ instalable en `sdk/cpp` (ADR-022): paquete CMake con headers públicos, header generado, staticlib, target importado `lunar::bridge` y versión exacta del workspace.
- Ejemplo `examples/cpp_sdk_template`: proyecto C++ externo que consume el SDK con `find_package` y verifica el reloj manual sin abrir ventana; CI lo compila y ejecuta en los tres sistemas operativos.
- Input de ratón en C++ (ADR-023): botones, posición del cursor, scroll por frame y conversión pantalla→NDC mediante structs POD nuevos; `Game` gana callbacks virtuales opcionales.
- Audio desde C++ (ADR-024): `load_sound`, `play_sound`, `stop_sound`, `stop_all_sounds`, `set_volume`, `set_master_volume`, `master_volume` e `is_sound_playing`, con handles opacos y rutas validadas dentro de `assets_dir`.
- Servicios 3D desde C++ (ADR-025): física `rapier3d`, carga de glTF, extracción de mallas, cámara y órdenes `MeshDrawCpp` validadas por `lunar_render3d`, sin presentación GPU.
- Documentos de escena desde C++ (ADR-026): guardado, estado de dirty, undo/redo, comandos de entidad y recarga cooperativa por huella del archivo, con `EditorDocument` confinado en Rust.
- Escenas v2 (ADR-027): `Component::Sprite` con `SpriteMeta`/`AnimationClip`, `prefabs` y `Component::PrefabRef`, conversor explícito `v1::upgrade` y `Scene::instantiate_prefab`; ejemplo `sprites.scene.json`.
- Diagnósticos (ADR-028): `FrameMetricsCpp`, log estructurado acotado, grabación/carga/reproducción de input y `state_hash()` FNV-1a para comparar estados deterministas.

### Seguridad y compatibilidad

- Ni `default`, `dim2`, `dim3`, `assets`, `scenes` ni el build sin features incluyen `lunar_editor_ui`, `egui` ni `eframe`; CI verifica los árboles de dependencias.
- La GUI delega cada mutación a `EditorDocument::apply`; el núcleo `lunar_editor` no gana dependencias nuevas.
- La API de sprites no añade tipos `wgpu` públicos ni nuevas dependencias; `lunar_scenes` mantiene el esquema de versión 1.
- El pipeline de sprites vive en `lunar_render`, detrás de la feature `render`; los builds sin render siguen sin incluirlo.
- CI verifica que `sprite_platformer` arrastra solo `dim2`, `assets` y `scenes`, sin 3D, audio, bridge ni GUI.
- La GUI no usa `lunar_render` ni expone `wgpu`; `editor_ui` sigue fuera de `default` y `eframe` sin backend `glow`.
- No se añaden dependencias externas: `lunar_editor_ui` solo incorpora el crate interno `lunar_assets`, sin `rfd` ni diálogo nativo.
- El esquema JSON permanece en versión 1 y `Component::Image` no gana campos de animación; el editor previewa la imagen completa.
- La bridge C++ no expone `Renderer`, `Surface`, `ImageData`, escenas enteras ni Rapier por valor: solo handles, structs POD y órdenes de dibujo; `wgpu` sigue fuera de la API pública.
- `lunar_bridge` no añade features ni dependencias externas; `bridge` y `default` pasan a incluir servicios 2D, mientras `dim2`, `dim3` y el build sin features siguen sin arrastrar la bridge.
- El plataformas Rust se conserva como banco de pruebas sin `lunar_bridge`; CI verifica por separado el árbol de la bridge y ejecuta el juego C++ en modo headless en Linux, Windows y macOS.
- Los ejemplos C++ enlazan explícitamente en macOS los frameworks que la staticlib Rust no propaga (`AppKit`, `Metal`, `MetalKit`, `QuartzCore`, `Security`, etc.).
- El SDK usa `ExactVersion` porque antes de 1.0 cualquier cambio de versión puede romper la ABI C++; la plantilla externa no referencia rutas del workspace y CI lo verifica.
- El empaquetado no añade gestores de paquetes ni dependencias nuevas: solo CMake 3.20 y Cargo.
- H14 no cambia el layout de `ViewportInfo`, `FrameStats` ni `EntityInfo`; `winit` y los tipos de eventos siguen confinados en `lunar_platform` y los nuevos callbacks de `Game` tienen implementación por defecto.
- H15 solo añade un crate interno (`lunar_audio`) a la bridge: `rodio`, `cpal`, `SoundData` y los handles de `rodio` no cruzan la FFI; sin dispositivo `play_sound` devuelve `0` y los tests no dependen de hardware de audio. Los gates `dim2`, `dim3` y bare siguen sin arrastrar audio o bridge.
- H16 no expone Rapier, glTF ni `wgpu` por la FFI: los ids son `u64` opacos, `BodyState3DCpp`/`RayHit3DCpp`/`MeshDrawCpp` son POD y `Renderer3D` valida antes de encolar. La conversión glTF→malla vive tras la feature `gltf` de `lunar_render3d`, activada solo por la bridge; `dim3` sigue sin assets. El esquema JSON v1 no cambia.
- H17 no expone `Editor`, `EditorCommand`, `Scene`, `Renderer` ni `wgpu`: la bridge posee un `EditorDocument` privado y solo cruzan escalares, cadenas y rutas validadas dentro de `assets_dir`. `poll_scene_reload()` nunca sobrescribe un documento sucio. El esquema sigue en v1.
- H18 eleva el esquema a v2: `Component::Image` no gana campos, las escenas v1 solo se aceptan mediante `v1::upgrade`, y `deny_unknown_fields` impide mezclar campos de v2 en documentos que declaran `"version": 1`. Ningún tipo de animación o prefab cruza la FFI.
- H19 mantiene `FrameStats` y todas las firmas anteriores: los tiempos de CPU/render solo se informan, nunca gobiernan el paso fijo. El replay no guarda física, escenas ni assets y la bridge no expone `World`, Rapier ni `serde_json`. `reset_timing()` no modifica el mundo ECS ni el input.
- H20 publica `v0.2.0` con el workspace y el SDK en la misma versión. `ExactVersion` se mantiene: los consumidores con `find_package(lunar_bridge 0.1.0 EXACT ...)` deben actualizar a `0.2.0 EXACT`. No se añaden dependencias ni se relaja la compatibilidad de la ABI C++; la release cubre H11–H19 (ADR-029).
- El gate del build por defecto se ajusta: `default` incluye el editor headless a través de `bridge` desde H17, pero sigue excluyendo `lunar_editor_ui`, `egui` y `eframe`.
- Los consumidores C++ enlazan las librerías de audio que la staticlib no propaga: `asound` en Linux y `AudioUnit`, `CoreAudio` y `CoreMIDI` en macOS. Afecta al smoke, al plataformas y al target importado del SDK; no se añaden dependencias nuevas.

## [0.1.0] — 2026-11-24

Primera versión funcional del motor Lunar: núcleo Rust, API pública C++ mediante `cxx` y hitos H0–H11 completados.

### Añadido

- Workspace con fachada `lunar` y builds parciales `dim2`, `dim3`, bare, `assets`, `gltf`, `audio`, `scenes` y `editor`.
- Bucle de paso fijo, input, ventana `winit` y render `wgpu` con manejo de resize `0×0`.
- Bridge C++ `cxx` y smoke multiplataforma con CMake.
- Física 2D y 3D con `rapier2d`/`rapier3d` 0.36.1.
- Carga de imágenes PNG/JPEG con `image` 0.25.10 y de documentos glTF 2.0 con `gltf` 1.4.1, mediante handles opacos.
- Reproducción WAV con `rodio` 0.23.0 y `AudioPlayer` sin dispositivo en tests.
- Escenas JSON versionadas con `serde` 1.0.229 y `serde_json` 1.0.154: jerarquía, componentes y validación de rutas y volúmenes.
- Editor headless `lunar_editor`: selección efímera, comandos y undo/redo; queda fuera de `default`.
- Normalización de rutas de assets y creación de directorios al guardar escenas.
- Gancho opcional `on_render` y triángulo de demo sin exponer `wgpu` en la API pública (ADR-017).
- Demo jugable `scene_demo` con assets sintéticos: escena JSON, glTF, PNG, WAV y editor headless.
- CI en Linux, Windows y macOS con fmt, clippy, tests, gates de features, `--all-features` y smoke C++.

### Seguridad y compatibilidad

- `gltf` no entra en builds sin la feature `gltf`; `image` solo con `assets`; `rodio`/`cpal` solo con `audio`; `serde_json` solo con `scenes`; el editor solo con `editor`.
- `on_render` solo existe con la feature `render` y tiene implementación por defecto, así que las apps existentes no cambian.
- El esquema de escenas es versión `1` y no admite migraciones silenciosas (ADR-008).

[0.2.0]: https://github.com/Bodepk/bodengine/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Bodepk/bodengine/releases/tag/v0.1.0
