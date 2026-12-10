# Lunar

Motor híbrido 2D/3D en construcción: núcleo Rust, API pública C++ mediante `cxx` y editor como crate opcional.

> Estado actual: **H0 a H59 completados**, Fases 9, 10, 11, 12 y 13 del editor y Fase 14 (runtime de datos 2D sin GPU) cerradas; release `v0.2.0` disponible. En curso: Fase 15 (paridad de consulta de escena v2 sin GPU) con H60 implementado (ADR-133/134); H61-H62 pendientes. El motor y sus hitos aprobados están implementados; además hay un editor GUI opcional con vista 2D, assets arrastrables y jerarquía reordenable (ADR-019/020), un plataformas 2D jugable con sprites (ADR-018), scripting C++ de primera clase con el plataformas portado a C++ (ADR-021), un SDK C++ instalable con `find_package` (ADR-022), input de ratón, scroll y conversión de viewport en C++ (ADR-023), audio desde C++ (ADR-024), servicios 3D en C++ (ADR-025), documentos de escena y recarga desde C++ (ADR-026), escenas v2 con sprites, animación y prefabs (ADR-027), diagnósticos con replay de input y hashes de estado (ADR-028) y la publicación `v0.2.0` (ADR-029). La Fase 14 (ADR-127 a ADR-132) añade evaluación determinista de animación en CPU, instanciación de prefabs y read-model de escena v2 en la bridge C++, verificados con smoke C++ headless (sin GPU). La Fase 2 del editor añadió timeline de sprites, propagación de prefabs, persistencia de vistas, historial de comandos etiquetado y validación de escena (E42–E46, ADR-042…046). Las decisiones quedan registradas en ADR. El primer lote del informe técnico externo (ADR-054) corrige el contrato de flancos de entrada, el foco/cursor y el ciclo de presentación del frame; el segundo (ADR-055) preserva el orden de dibujo y compone el volumen de audio con el maestro, podando reproducciones terminadas; el tercero (ADR-056) expone recursos ECS y un `Time` determinista para los sistemas; el cuarto (ADR-057) completa la API de física 2D/3D con cinemáticos, sensores, eventos y borrado desde C++, y hace atómico el guardado del editor con historial acotado a 200 pasos; el quinto (ADR-058) cierra el informe con ciclo de vida de sprites, límites GPU, recarga y validación de escenas, determinismo acotado del replay y correcciones de formato y plataformas. La Fase 10 (ADR-103) cierra con la gestión de escenas recientes, la persistencia del clip y el tiempo de la timeline, el duplicado y la reordenación de clips y la recarga de la escena desde disco. La Fase 11 (ADR-109) cierra con el historial de comandos acotado y persistente, el pegado de clips entre sprites, el encuadre de la vista 3D y el aviso de cambios externos en la escena abierta (E98–E102, ADR-110…114). La Fase 12 (ADR-115) planifica ocultar y bloquear entidades, alinear y distribuir la selección, recuperar la escena tras un cierre inesperado y reparar dependencias de assets; H45 (ADR-116) añade ocultar y bloquear entidades, H46 (ADR-117) alinea y distribuye la selección con el snap existente y H47 (ADR-118) autoguarda la escena y los sidecars en una copia de recuperación que se ofrece al arrancar tras un cierre inesperado, y H48 (ADR-119) repara de forma explícita las dependencias rotas de assets y GUIDs de escena y UI. El cierre documental de la Fase 12 (ADR-120) consolida la verificación y deja H45–H49 cerrados. La Fase 13 (ADR-121) planifica cerrar las dependencias de las plantillas de prefab y mejorar la edición visual de UI; H50 (ADR-122) valida y repara las dependencias de assets de las plantillas de prefab, H51 (ADR-123) añade selección múltiple, alineación y distribución de widgets de UI, H52 (ADR-124) permite seleccionar, arrastrar y redimensionar widgets directamente en el lienzo y H53 (ADR-125) hace configurable el intervalo de autoguardado y añade la ventana «Autoguardado y recuperación» para consultar, recuperar o descartar la copia. El cierre documental de la Fase 13 (ADR-126) consolida la verificación y deja H50–H54 cerrados.

## Principios

1. Claridad y corrección antes que optimización.
2. Toda la lógica testeable vive sin GPU; el render es una capa de presentación.
3. Cada hito termina con `cargo fmt --check`, `cargo clippy -- -D warnings` y `cargo test --workspace` en verde.
4. Un commit atómico por cambio, siguiendo Conventional Commits.
5. Sin dependencias fuera del stack aprobado sin justificación y aprobación (ver ADR-001).

## Stack fijado

| Uso | Crate | Versión |
| --- | --- | --- |
| Ventana y eventos | `winit` | 0.30.13 |
| ECS | `bevy_ecs` | 0.20.1 |
| Render | `wgpu` | 30.0.2 |
| Física 2D/3D | `rapier2d` / `rapier3d` | 0.36.1 |
| Assets de imagen | `image` | 0.25.10 (PNG y JPEG) |
| Assets glTF | `gltf` | 1.4.1 |
| Audio | `rodio` | 0.23.0 (playback + WAV) |
| Escenas | `serde` / `serde_json` | 1.0.229 / 1.0.154 |
| GUI del editor | `egui`, `eframe` | 0.37.0 |
| FFI C++ | `cxx`, `cxx-build` | 1.0.205 |

Toolchain fijada en `rust-toolchain.toml`: Rust 1.100.0.

## Estructura

```text
crates/
  lunar_math        Matemáticas POD, sin dependencias de GPU
  lunar_ecs         Fachada sobre bevy_ecs
  lunar_core        Reloj de paso fijo, input, estado del engine
  lunar_platform    winit confinado; crea la surface nativa de wgpu
  lunar_render      Render wgpu, viewport y presentación
  lunar_render2d    Render 2D (marcador de feature)
  lunar_render3d    Superficie CPU de mallas y órdenes 3D
  lunar_physics2d   Rapier 2D
  lunar_physics3d   Rapier 3D
  lunar_assets      Decodificación PNG/JPEG, glTF 2.0 y handles opacos
  lunar_audio       Reproducción WAV con rodio y handles opacos
  lunar_scenes      Escenas JSON versionadas y validación sin GPU
  lunar_editor      Núcleo de edición headless: comandos, selección y undo/redo
  lunar_editor_ui   GUI opcional con egui: vista 2D, assets, jerarquía e inspector
  lunar_bridge      Frontera cxx / API C++ con servicios 2D, 3D, audio, escenas y bucle para juegos C++
  lunar_runtime     Marcador de feature; la composición real vive en lunar_core/lunar_bridge
examples/minimal_game  Smoke 800x600 con render del H2
examples/cpp_smoke     Smoke C++ de la bridge cxx (CMake)
examples/cpp_platformer  Plataformas 2D canónico: lógica en C++, motor en Rust
examples/cpp_sdk_template  Proyecto C++ externo que consume el SDK instalado
examples/scene_demo    Demo jugable: JSON, glTF, PNG, WAV y editor headless
examples/sprite_platformer  Plataformas 2D: sprites, física Rapier y cámara
docs/adr           Decisiones arquitectónicas
tests/fixtures     Datos de prueba sin GPU
```

## Features

`default` activa `dim2`, `dim3`, `assets`, `gltf`, `audio`, `scenes`, `bridge` y `runtime`; el editor queda fuera por decisión de ADR-007/015 y se activa con `--features editor`. La interfaz gráfica es aún más opcional: `--features editor_ui` implica `editor` y añade `lunar_editor_ui` con `egui`/`eframe`. `gltf` implica `assets`, pero `assets` no implica `gltf`. La bridge C++ incorpora los servicios 2D (física, assets, escenas y render) sin feature nueva, así que `bridge` y `default` los arrastran; `dim2`, `dim3` y el build sin features siguen sin incluir la bridge. Los builds parciales:

```bash
cargo build -p lunar --no-default-features --features dim2
cargo build -p lunar --no-default-features --features dim3
cargo build -p lunar --no-default-features
```

La última variante excluye también `wgpu`, `image`, `gltf`, `rodio`, `cpal` y `serde_json`: `lunar_platform/render` se activa desde la feature `render` del crate raíz, y `assets` no la activan `dim2` ni `dim3`.

El workflow de CI verifica con `cargo tree -e features` que los árboles 2D-only y 3D-only no arrastran crates de la otra dimensión ni assets, audio o escenas; que `assets` incluye `image` pero no `gltf`; que `gltf` incluye el loader fijado en 1.4.1; que `scenes` incluye `serde`/`serde_json` sin requerir GPU; que el editor no aparece salvo con `--features editor`; y que la GUI no aparece salvo con `--features editor_ui`. Además compila cada variante parcial y `--all-features` en Linux, Windows y macOS.

## Comandos

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p minimal_game
cargo run -p scene_demo
cargo run -p sprite_platformer
cargo run -p lunar_editor_ui                         # escena nueva; assets en examples/sprite_platformer/assets
cargo run -p lunar_editor_ui -- ruta/a/scene.json    # abre un JSON existente
```

El editor gráfico (ADR-019 y ADR-020) muestra una vista 2D con rejilla opcional, zoom anclado al puntero con la rueda, paneo con el botón central o derecho y selección múltiple con Shift/Ctrl+clic. Arrastrar sobre el lienzo vacío dibuja una selección rectangular (Shift/Ctrl la extiende), `F` encuadra la selección o toda la escena si no hay selección, y la esquina inferior izquierda muestra las coordenadas del cursor en unidades de mundo. Las entidades sin asset cargado usan un cuerpo seleccionable de 1×1 unidades antes de escala. El panel de assets escanea de forma recursiva la carpeta escrita en el campo de texto y se actualiza con «Recargar». Como content browser permite elegir carpeta (o «Todas»), buscar por substring sin distinción de mayúsculas y filtrar por tipo con «Todo»/«Img»/«Audio»/«Malla»; el contador indica «visibles de total». Un clic selecciona el asset y abre sus detalles (ruta, tipo y dimensiones si es imagen), con un botón «Crear en el centro»; el doble clic sobre la fila hace lo mismo. Arrastra `.png`/`.jpg`/`.jpeg` al lienzo para crear entidades con su sprite; también se listan `.wav` y `.glb`/`.gltf`.

Las barras del lienzo y de la vista 3D tienen `▶ Play`, `⏸ Pausa`/`▶ Reanudar` y `■ Stop` (atajos: `Espacio` alterna juego/pausa, `Esc` detiene). El modo Play usa el contrato determinista de [ADR-065](docs/adr/ADR-065-preview-contrato-bridge.md): aplica gravedad a las entidades con `Collider2D` dinámico mediante un reloj manual de 60 Hz y muestra el movimiento en el lienzo sin tocar la escena. El input de `egui` se traduce a los mismos códigos de teclado, ratón, cursor y scroll que la bridge, y cada frame se registra con una huella FNV-1a; al detener se descarta la sesión y la instantánea solo se usa como red de seguridad, sin entrar en el historial de undo/redo. No se enlaza `lunar_bridge`, no abre dispositivos ni sustituye al runtime. Durante la reproducción se bloquean edición, guardado, crear/abrir, deshacer/rehacer, duplicar, borrar y atajos de herramientas desde un único punto de comprobación.

El flujo completo «crear → seleccionar → editar → guardar → Play» está cubierto por un test headless que usa los mismos métodos que la GUI: crear desde plantilla deja la entidad seleccionada, renombrar/mover/añadir componente pasan por `EditorDocument::apply`, guardar escribe la ruta del documento y recarga desde disco, Play simula sin mutar la escena ni permitir guardar, y al detener el historial de undo/redo sigue intacto.

La vista `3D` de la barra del lienzo (ADR-032) muestra la escena con cámara orbital CPU, rejilla XZ, ejes y cajas alámbricas: clic selecciona (Shift/Ctrl extiende) y, con `W` activo, arrastrar el tirador X/Y/Z traslada la entidad con un único `SetTransform` al soltar. No añade dependencias ni GPU al editor: es una ayuda de edición sin z-buffer, texturas ni materiales; la presentación GPU real queda para una ADR posterior.

El indicador «Colisionadores» (ADR-053) superpone en ambos viewports la forma de `Collider2D` y `Collider3D`, con color cian para dinámico, verde para fijo y violeta para sensor; en 3D se dibuja la envolvente alámbrica de la forma. «+ Crear» incluye «Colisionador 3D», el inspector ofrece «+ Col3D» y la validación avisa de radios o mitades no finitos o no positivos. Es una guía de edición: no crea física de Rapier ni sustituye al runtime.

La consola acoplada conserva los filtros `Info`/`Avisos`/`Errores` y añade búsqueda por substring insensible a mayúsculas con contador `visibles de total`, marca de tiempo relativa `[+s]` por entrada, agrupación de mensajes consecutivos iguales con `×N`, y botón `Copiar` para llevar al portapapeles exactamente lo que está filtrado. `Historial` abre la vista completa sin filtrar y `Limpiar` vacía también la búsqueda. El menú «+ Crear» de la jerarquía ofrece plantillas (vacía, sprite, audio, colisionadores 2D/3D, malla, cámaras y luces 2D/3D, y primitivas 3D); las que necesitan un asset toman el primero del panel y, si no hay ninguno, informan en la consola sin mutar la escena. Cámara y luz son marcadores de transformación con los componentes v2 existentes, sin campos nuevos en el esquema. Arrastra las entidades para moverlas; `W`, `E` y `R` activan mover, rotar y escalar y la barra del lienzo indica la herramienta activa. Con una sola selección aparece solo el tirador de la herramienta: cruz azul en el centro (mover), círculo amarillo 22 px sobre el borde superior (rotar) o cuadrado verde 6 px a la derecha y abajo del borde inferior derecho (escalar); el arrastre sigue enviando un único `SetTransform` al soltar. En la jerarquía, soltar sobre otra entidad cambia el padre, soltar entre filas reordena y soltar en el área raíz desaparenta; `Ctrl+D` duplica la selección.

No hay diálogo nativo de carpetas (`rfd` no está en el stack) ni render propio: el preview usa `egui::TextureHandle` y la GUI no usa `lunar_render` ni expone `wgpu`. Toda mutación pasa por `EditorDocument::apply`, con deshacer/rehacer. **Nuevo** y **Abrir** piden confirmación si hay cambios sin guardar, con las opciones «Guardar y continuar», «No guardar» y «Cancelar»; **Guardar como** permite elegir otra ruta y el desplegable **Recientes** reabre las últimas ocho escenas. El botón **Buscar…**, junto al campo de ruta y dentro de «Guardar como», abre un explorador integrado con `egui`: parte de una ruta absoluta, recorre carpetas y unidades (botón **Equipo**), lista los `.json`, permite escribir el nombre y al elegir un archivo rellena la ruta o lo abre directamente, sin diálogo nativo ni dependencias nuevas. La lista se guarda como texto plano en el directorio de configuración del usuario (`%APPDATA%\LunarEditor\recent.txt` en Windows, `$HOME/LunarEditor/recent.txt` en el resto), sin dependencias nuevas. El icono de la ventana y de la barra de tareas está fijado en `crates/lunar_editor_ui/assets/icon.png` (el icono de eframe 0.37, bajo sus licencias MIT/Apache-2.0). La raíz de assets, la cámara, el zoom, la rejilla y el snap se conservan entre sesiones en `LunarEditor/settings.txt`, junto a `recent.txt` (ADR-031); un fichero ausente o inválido usa los valores por defecto sin afectar a la escena. El layout fija la ventana inicial en 1280×800 con un mínimo de 1280×720: barra de herramientas de 36 px, jerarquía de 230 px (200–260), assets de 240 px (200–260), inspector de 330 px (280–360), consola de 160 px (120–260), barra de estado de 28 px y viewport central de al menos 400×300 px incluso con los paneles laterales al máximo; los límites viven en `layout.rs` y se comprueban sin GPU. La consola acoplada bajo el viewport muestra los últimos 50 mensajes (más recientes primero), los clasifica en Info/Avisos/Errores con filtros y contadores, y aloja la fila de confirmación de cambios sin guardar para que la barra mantenga su altura fija. El botón «Historial» abre una ventana con el historial completo sin filtrar y permite limpiarlo; el historial vive solo en memoria y no escribe en disco. El inspector (ADR-030) permite editar **todos** los componentes v2: ruta de asset, metadatos de hoja de sprites, clips de animación con sus fotogramas, forma y tipo de cuerpo de los colisionadores y referencias a prefabs. Selecciona un componente en la lista para abrir su editor; cada cambio pasa por `SetComponent`, con validación y deshacer. La rotación se introduce en **grados** y se guarda como cuaternión; el volumen y el autoplay son propiedades de cada componente `Audio`, no globales. Atajos: `Ctrl+S`, `Ctrl+O`, `Ctrl+Shift+S`, `Ctrl+Z`, `Ctrl+Shift+Z`/`Ctrl+Y`, `Ctrl+D`, `Supr` y `F`. `Ctrl+O` abre la ruta del campo y `Ctrl+Shift+S` abre «Guardar como» sin sobrescribir la escena actual.

El plataformas (ADR-018) abre una ventana 960×540 y consume `examples/sprite_platformer/assets/platformer.scene.json`. `A`/`D` o las flechas mueven, `W`/`ArrowUp` salta y `Escape` sale; recoger manzanas y llegar a la meta se informa por stdout. Usa sprites CC0 de Pixel Adventure 1, con procedencia en `assets/ASSETS.md`. `lunar_render` dibuja hojas de sprites mediante `SpriteId`/`SpriteDraw` sin exponer tipos `wgpu` nuevos.

La Fase 2 del editor (E42–E46) añade una ventana de **Timeline de animación** que reproduce los clips de `Component::Sprite` sin mutar la escena (ADR-042); botones **Aplicar**/**Actualizar** para propagar plantillas a sus instancias con comandos atómicos, conservando la traslación de la raíz (ADR-043); persistencia de `shading_mode` y `asset_view` en `settings.txt` con valores inválidos que caen al default (ADR-044); una ventana de **Historial** con etiquetas de comando y salto a cualquier punto (ADR-045); y una ventana de **Validación de escena** que detecta ids duplicados, plantillas y assets inexistentes, clips fuera de la hoja, scripts sin entidad y diagnósticos del juego, sin autoreparar ni escribir en la escena (ADR-046). ADR-061 supera solo la frase anterior sobre la persistencia: se conserva si Timeline/Historial/Validación estaban abiertas, nunca sus contenidos; los filtros de ADR-062 también son de sesión. Nada cambia el esquema v2.

La Fase 4 del editor (ADR-059) empieza con E53 (ADR-060): la ventana de **Timeline de animación** ya permite añadir y borrar clips, renombrarlos, ajustar `fps` y bucle, alternar celdas con clic y arrastrar sobre la rejilla para mover el tiempo. Cada edición envía un único `EditorCommand::SetAnimationClips` validado, con undo/redo y pausa de la reproducción; un sprite sin clips puede crear el primero desde la timeline. La vista sigue usando el reloj de la GUI, sin tocar el esquema v2, la ABI C++ ni el render del motor.

E54 (ADR-061) conserva entre sesiones los anchos de jerarquía, assets e inspector, el alto de la consola, el panel central 2D/3D, la cámara orbital y qué ventanas auxiliares estaban abiertas. Todo se guarda en el mismo `settings.txt` de texto plano, con los límites de `layout.rs` y `clamp_camera`; los valores ausentes o inválidos caen al default por campo. El reloj de la timeline, el modo Play, la selección, los filtros y los informes siguen siendo estado de la sesión; no se persisten ni la escena ni sus sidecars.

E55 (ADR-062) hace accionable la ventana de **Validación de escena**: cada problema lleva categoría y entidad, y se puede acotar por severidad, texto y categoría sin recalcular la escena. «Exportar informe» escribe el informe completo en `<escena>.validation.txt` (con sufijo `-1`, `-2`… si ya existe), sin sobrescribir ficheros ni autoreparar; los filtros y el informe siguen siendo transitorios.

ADR-063 mantiene las etiquetas originales de los botones en ambos viewports y mueve solo las frases de guía a un panel de la esquina superior derecha: aparece mientras el cursor está sobre el control (o sobre `?`) y desaparece al retirarlo, sin persistirse. Los controles de Play son compartidos por 2D y 3D, con el mismo estado y los mismos atajos; ni el esquema v2, ni `settings.txt`, ni la bridge C++ cambian.

E56 (ADR-064) añade la ventana **Editor de UI**, que abre desde `Ver` y guarda los widgets del juego en `ui.map.txt` junto a la escena: paneles, texto, botones e imágenes con posición, tamaño, ancla, color, orden y GUID de asset. Los GUID de los widgets son opacos y no se mezclan con `guid_index.txt`; las imágenes sí resuelven GUID de assets movidos. Cada cambio usa `EditorCommand::UiEdit`, se guarda de forma atómica con la escena y se restaura con undo/redo; los problemas del sidecar aparecen con categoría `UI` en la validación y la visibilidad de la ventana se conserva en `settings.txt`. La vista previa es solo edición en `egui`: no hay componentes de UI en el esquema v2, símbolos nuevos en la bridge ni consumo en runtime, que queda para otra ADR.

E57 (ADR-065) cierra la Fase 4: el Play pasa a una sesión de `lunar_editor` con reloj manual, frames POD, input codificado como en la bridge, grabación acotada y `state_hash()`. `editor_ui` sigue sin depender de `lunar_bridge`, sin GPU, sin hilos y sin ABI nueva; la compatibilidad es de contrato, no de enlace. Con E53–E57 completos, `H22` queda marcada como terminada.

La Fase 5 (ADR-066) empieza con E58 (ADR-067): `lunar_bridge` expone conversiones Rust entre `PreviewFrame` y `ReplayFrameCpp`. Los siete campos se copian sin normalizar, no se registra ningún símbolo en `#[cxx::bridge]` y los tests headless demuestran que los frames del editor entran por `load_replay_frames()` y reproducen el mismo `state_hash`. `editor_ui` no gana dependencias ni cambia su Play. E59 (ADR-068) añade un HUD de solo lectura en los dos viewports con tiempo, frames, ticks, substeps, descartes, máscaras de input y `state_hash()`; no abre ventanas ni cambia preferencias. E60 (ADR-069) exporta la grabación a `<escena>.preview.txt` con cabecera y hash, nombre único y nunca sobrescribe; el botón «Guardar replay» comparte la barra de Play y congela la sesión sin tocar la escena ni el historial. E61 (ADR-070) reutiliza el explorador integrado para cargar `.preview.txt`/`.preview-N.txt` y reproduce los frames desde la instantánea de la escena actual; al terminar compara el hash de la cabecera con el de la sesión sin modificar el documento. E62 (ADR-071) cierra la Fase 5 con los comandos `preview status|record|replay|validate|stop` y la categoría `Preview` en el informe de validación, sin ventanas, hilos ni dependencias nuevas. La Fase 6 (ADR-072) empieza con E63 (ADR-073): `preview export` y `EditorApp::export_preview_replay()` comparten con el botón la escritura de `<escena>.preview.txt` con nombre único, sin tocar la escena ni el historial. E64 (ADR-074) centraliza el descarte de la sesión, la huella, las incidencias `Preview` y la ruta de replay al crear, abrir o cargar otra escena. E65 (ADR-075) añade `Ctrl+Mayús+E/R/V` para exportar, reproducir y validar el replay sin ventanas ni preferencias nuevas. E66 (ADR-076) acepta `.preview.txt` soltados desde el sistema de archivos y los reproduce por la misma ruta del explorador y la consola. E67 (ADR-077) persiste la última ruta de replay en `settings.txt`, con valor ausente o inválido que cae al derivado de la escena, y cierra la Fase 6. La Fase 7 (ADR-078) empieza con E68 (ADR-079): `preview export [ruta]` acepta un destino explícito que se normaliza a `.preview.txt`, recibe un sufijo `-N` si ya existe y se recuerda como ruta sugerida. E69 (ADR-080) exige la cabecera `# lunar preview 1` y un hash hexadecimal de 16 dígitos, con errores localizados para cabecera ausente, hash duplicado o inválido. E70 (ADR-081) acota la carga a 10 000 frames y convierte el exceso en una incidencia `Preview` en lugar de un consumo desbordado. E71 (ADR-082) conserva el resultado de la verificación en la sesión y lo muestra `preview status` y el HUD de ambos viewports. E72 (ADR-083) cierra la Fase 7 con el registro documental de E68–E71, sin código nuevo y con la verificación completa. La Fase 8 (ADR-084) empieza con E73 (ADR-085): la jerarquía filtra entidades por nombre o id y conserva los ancestros de cada coincidencia, sin persistir la búsqueda ni tocar el documento. E74 (ADR-086) añade `select <id>` a la consola: enfoca la entidad mediante `select_clicked`, conservando el ancla de selección y sin mutar la escena. E75 (ADR-087) muestra en el informe de validación los contadores por categoría sobre las incidencias visibles, sin cambiar el formato exportado ni persistir preferencias. E76 (ADR-088) consolida la exportación del informe: usa el mismo nombre único y escritura atómica que el replay y añade `validation export [ruta]` a la consola. E77 (ADR-089) cierra la Fase 8 con el registro documental y la verificación completa, sin código nuevo. La partición diferida de `app.rs` se retoma con E78 (ADR-090): `sidecar_path` y `describe_guid_changes` pasan a `scripts.rs` y `guids.rs` como helpers puros, con tests duplicados en los módulos destino y sin cambiar la GUI. E79 (ADR-091) mueve la proyección de preferencias y el acotamiento de tamaños de paneles a `settings.rs`, conservando los delegados públicos y las claves de `settings.txt`. E80 (ADR-092) crea `commands.rs` con la selección y los comandos de entidad, delegando toda mutación en `EditorApp::apply`. E81 (ADR-093) traslada la lectura y la huella de los cinco sidecars a sus módulos de dominio, dejando en `app.rs` únicamente la asignación de campos y las transacciones con undo/redo. E82 (ADR-094) mueve a `guids.rs` el refresco, la regeneración y la reescritura de rutas por GUID, y a `assets.rs` la creación de entidades, las opciones del `.meta` y el sondeo de reimportación. E83 (ADR-095) cierra la partición trasladando a `play.rs` el ciclo de Play y el manejo de replay; `app.rs` conserva el núcleo (`try_apply`, undo/redo, ciclo de escena, transacciones de sidecars y dibujo).

La versión canónica de ese plataformas es la de **C++** (ADR-021): `examples/cpp_platformer` enlaza la staticlib de `lunar_bridge`, hereda de la clase `Game` y concentra en C++ todo el estado, el input, la animación, el AABB de manzanas/meta y la cámara. Rust conserva la ventana, el reloj de 60 Hz, Rapier, la decodificación PNG, el parseo JSON y `Renderer`: C++ solo emite órdenes `SpriteDrawCpp`, sin ver `wgpu`. El ejecutable Rust `sprite_platformer` se mantiene como banco de pruebas de la API Rust.

```bash
cmake -S examples/cpp_platformer -B build/cpp_platformer
cmake --build build/cpp_platformer --config Release
build/cpp_platformer/Release/cpp_platformer.exe            # Windows; abre ventana
build/cpp_platformer/Release/cpp_platformer.exe --headless # verificación determinista
# build/cpp_platformer/cpp_platformer                      # Linux/macOS
```

La demo abre una ventana 800×600 y consume `examples/scene_demo/assets/demo.scene.json`: lee el glTF, toma el color del PNG, reproduce el WAV con el volumen de la escena y muestra el editor headless. WASD mueve el triángulo, `W` reproduce el sonido, `S` lo detiene, `↑` renombra la entidad, `↓` deshace, `←` rehace y `Esc` cierra. Para regenerar los assets sintéticos:

```bash
python examples/scene_demo/tools/generate_assets.py
```

El smoke de la API pública C++ se construye con CMake; genera la staticlib Rust y
localiza el header de `cxx` desde el `OUT_DIR` de Cargo:

```bash
cmake -S examples/cpp_smoke -B build/cpp_smoke
cmake --build build/cpp_smoke --config Release
build/cpp_smoke/Release/cpp_smoke.exe   # Windows
# build/cpp_smoke/cpp_smoke             # Linux/macOS
```

El SDK C++ (ADR-022) se instala como un paquete CMake con `lunar::bridge`, headers y la staticlib. Un proyecto externo solo necesita `find_package`; la plantilla `examples/cpp_sdk_template` comprueba el reloj manual sin abrir ventana:

```bash
cmake -S sdk/cpp -B build/cpp_sdk -DCMAKE_INSTALL_PREFIX="$PWD/build/sdk-prefix"
cmake --build build/cpp_sdk --config Release
cmake --install build/cpp_sdk --config Release
cmake -S examples/cpp_sdk_template -B build/cpp_sdk_template -DCMAKE_PREFIX_PATH="$PWD/build/sdk-prefix"
cmake --build build/cpp_sdk_template --config Release
build/cpp_sdk_template/Release/cpp_sdk_template.exe  # Windows
# build/cpp_sdk_template/cpp_sdk_template            # Linux/macOS
```

La versión del paquete es `0.2.0` y se solicita con `EXACT`: antes de 1.0, un cambio de versión puede romper la ABI C++. La configuración propaga las librerías del sistema que la staticlib Rust no declara por sí sola.

La API C++ también expone ratón, scroll y coordenadas de viewport (ADR-023): `mouse_state`, `cursor_position`, `cursor_ndc`, `screen_to_ndc` y `scroll_delta` son aditivos; `Game` ofrece `on_mouse`, `on_cursor` y `on_scroll` como virtuales opcionales. `winit` sigue confinado en `lunar_platform` y los píxeles físicos se convierten a NDC en Rust. Los callbacks de `Game` son `noexcept`: una excepción C++ que los cruce termina el proceso, así que cada juego debe capturarla y devolver `false` desde `on_frame` (ADR-058).

El audio desde C++ (ADR-024) usa handles opacos `u64`: `load_sound`, `play_sound`, `stop_sound`, `stop_all_sounds`, `set_volume`, `set_master_volume`, `master_volume` e `is_sound_playing`. Las rutas se resuelven dentro de `assets_dir` y `rodio` no aparece en los headers instalados; sin dispositivo `play_sound` devuelve `0` y el juego continúa.

Los servicios 3D desde C++ (ADR-025) añaden física `rapier3d` (`set_gravity3d`, `add_body3d`, `add_collider3d`, `body_state3d`, `apply_impulse3d`, `cast_ray3d`, `step_physics3d`), mallas glTF (`load_gltf`, `define_mesh`, `mesh_vertex_count`) y órdenes validadas (`set_camera3d`, `view_projection3d`, `submit_mesh_draws`, `mesh_draw`). `lunar_render3d` es una superficie CPU sin `wgpu`: los handles son opacos y `MeshDrawCpp` es POD. La presentación GPU de mallas la añade ADR-096 en `lunar_render` con la feature opcional `mesh3d` y un pase con profundidad `Depth32Float`; `flush_render` de la bridge lo alimenta con las órdenes validadas. `submit_mesh_draws` sigue validando y encolando en CPU (acumulándolas hasta `begin_render`), y ADR-097 valida el shader y la instantánea del frame sin crear dispositivos en CI. Del mismo modo, `submit_sprites` sustituye la lista 2D del frame en vez de acumularla (ADR-058). `dim3` sigue sin arrastrar assets ni la bridge; la conversión glTF→malla solo se activa en `lunar_bridge`.

Los documentos de escena desde C++ (ADR-026) sustituyen al `Scene` suelto por un `EditorDocument` dentro de Rust: `save_scene`, `save_scene_as`, `save_scene_current`, `scene_path`, `scene_is_dirty`, `scene_can_undo`, `scene_can_redo`, `scene_undo`, `scene_redo` y los comandos `editor_create_entity`, `editor_delete_entity`, `editor_rename_entity` y `editor_set_transform`. `reload_scene()` fuerza la lectura del archivo; `poll_scene_reload()` es la recarga en caliente cooperativa y solo actúa si el archivo cambió (fecha, longitud y hash) y no hay cambios locales. Ningún `EditorCommand`, `Scene`, `Renderer` ni `wgpu` cruza la FFI.

Las escenas v2 (ADR-027) conservan `Component::Image` intacto y añaden `Component::Sprite` con `SpriteMeta` y `AnimationClip`, además de `prefabs` y `Component::PrefabRef`. `Scene::from_json` lee documentos v2 de forma nativa y migra v1 solo con el conversor explícito `v1::upgrade`: cada imagen pasa a sprite de una celda sin clips. `Scene::instantiate_prefab` devuelve entidades con ids remapeados; la validación comprueba celdas, clips y ciclos de prefabs. No se añaden campos a `Image`, ni tipos de animación a la FFI, ni dependencias nuevas.

Los diagnósticos (ADR-028) añaden `FrameMetricsCpp` con coste de CPU/render y número de órdenes, un log estructurado acotado (`log_event`, `log_count`, `log_entry`) y replay determinista de input (`begin_replay_recording`, `load_replay_frames`, `start_replay_playback`). `state_hash()` combina contadores, input, física 2D/3D y el JSON canónico de la escena con FNV-1a; los tiempos de CPU no entran en la huella. Rapier no activa `enhanced-determinism` y la huella usa bits `f32`: la igualdad está garantizada solo dentro de la misma compilación y plataforma, no entre arquitecturas (ADR-058). El replay se detiene solo al agotar sus frames. `FrameStats` sigue intacto y no hay dependencias nuevas.

## Hitos

| Hito | Contenido | Estado |
| --- | --- | --- |
| H0 | Workspace, ADR, CI, toolchain | ✅ |
| H1 | Math, ECS, bucle 60 Hz, winit, smoke | ✅ |
| H2 | wgpu y resize a 0×0 | ✅ |
| H3 | FFI cxx y ejemplo C++ | ✅ |
| H4 | Física 2D (`rapier2d`) | ✅ |
| H5 | Física 3D (`rapier3d`) | ✅ |
| H6 | Assets de imagen (`image`, PNG) | ✅ |
| H7 | Assets glTF (`gltf`, mallas, materiales, texturas) | ✅ |
| H8 | Audio (`rodio`, WAV, reproductor sin dispositivo en tests) | ✅ |
| H9 | Escenas JSON versionadas (`serde`/`serde_json`, jerarquía validada) | ✅ |
| H10 | Editor headless (`lunar_editor`, comandos y undo/redo) | ✅ |
| H11 | Pulido multiplataforma (rutas, guardado y gates por SO) | ✅ |
| H12 | Scripting C++ y plataformas portado a C++ (ADR-021) | ✅ |
| H13 | SDK C++ instalable con `find_package` (ADR-022) | ✅ |
| H14 | Input de ratón, scroll y viewport en C++ (ADR-023) | ✅ |
| H15 | Audio desde C++ con handles opacos (ADR-024) | ✅ |
| H16 | Servicios 3D desde C++ y órdenes de mallas (ADR-025) | ✅ |
| H17 | Documentos de escena y recarga desde C++ (ADR-026) | ✅ |
| H18 | Escenas v2 con sprites, animación y prefabs (ADR-027) | ✅ |
| H19 | Diagnósticos, replay de input y hashes de estado (ADR-028) | ✅ |
| H20 | Publicación `v0.2.0` y Fase 2 del editor (E42–E46, ADR-042…046) | ✅ |
| H21 | Fase 3 del editor: materiales, luces, entorno, primitivas y colisionadores (E47–E52, ADR-047…053) | ✅ |
| H22 | Fase 4 del editor: E53/E54/E55/E56/E57 completados (ADR-059/060/061/062/063/064/065) | ✅ |
| H23 | Fase 5 del editor: E58/E59/E60/E61/E62 completados (ADR-066/067/068/069/070/071) | ✅ |
| H24 | Fase 6 del editor: E63/E64/E65/E66/E67 completados (ADR-072/073/074/075/076/077) | ✅ |
| H25 | Fase 7 del editor: E68/E69/E70/E71/E72 completados (ADR-078/079/080/081/082/083) | ✅ |
| H26 | Fase 8 del editor: E73/E74/E75/E76/E77 completados (ADR-084/085/086/087/088/089) | ✅ |
| H27 | Partición de `app.rs`: E78/E79/E80/E81/E82/E83 completados (ADR-090/091/092/093/094/095) | ✅ |
| H28 | Presentación GPU de mallas 3D en el bucle C++: E84 completado (ADR-096) | ✅ |
| H29 | Preparación headless de la verificación GPU: E85 completado (ADR-097) | ✅ |
| H30 | Fase 9: partición de `app.rs` en `draw.rs` y `scene_io.rs` (E86–E88, ADR-098) | ✅ |
| H31 | Fase 9: persistencia de la sesión del editor (E89, ADR-099) | ✅ |
| H32 | Fase 9: paridad de comandos de la consola (E90, ADR-100) | ✅ |
| H33 | Fase 9: edición de `SpriteMeta` desde la timeline (E91, ADR-101) | ✅ |
| H34 | Fase 9: reconciliación estructural de prefabs (E92, ADR-102) | ✅ |
| H35 | Fase 10: gestión de escenas recientes (E93, ADR-104) | ✅ |
| H36 | Fase 10: persistencia del estado de la timeline (E94, ADR-105) | ✅ |
| H37 | Fase 10: duplicado y reordenación de clips (E95, ADR-106) | ✅ |
| H38 | Fase 10: recarga de la escena desde disco (E96, ADR-107) | ✅ |
| H39 | Fase 10: cierre documental de la fase (E97, ADR-108) | ✅ |
| H40 | Fase 11: historial de comandos acotado y persistente (E98, ADR-110) | ✅ |
| H41 | Fase 11: copiar y pegar clips entre sprites (E99, ADR-111) | ✅ |
| H42 | Fase 11: encuadrar la vista 3D (E100, ADR-112) | ✅ |
| H43 | Fase 11: aviso de cambios externos de la escena (E101, ADR-113) | ✅ |
| H44 | Fase 11: cierre documental de la fase (E102, ADR-114) | ✅ |
| H45 | Fase 12: ocultar y bloquear entidades (E103, ADR-116) | ✅ |
| H46 | Fase 12: alinear y distribuir la selección (E104, ADR-117) | ✅ |
| H47 | Fase 12: autoguardado y recuperación (E105, ADR-118) | ✅ |
| H48 | Fase 12: reparación de dependencias de assets (E106, ADR-119) | ✅ |
| H49 | Fase 12: cierre documental de la fase (E107, ADR-120) | ✅ |
| H50 | Fase 13: reparación de dependencias en plantillas de prefab (E108, ADR-122) | ✅ |
| H51 | Fase 13: selección múltiple, alineación y distribución de widgets de UI (E109, ADR-123) | ✅ |
| H52 | Fase 13: manipulación directa en el lienzo de UI (E110, ADR-124) | ✅ |
| H53 | Fase 13: autoguardado configurable y gestión de recuperación (E111, ADR-125) | ✅ |
| H54 | Fase 13: cierre documental de la fase (E112, ADR-126) | ✅ |

Las decisiones y sus consecuencias están en [`docs/adr`](docs/adr/ADR-000-index.md). El historial de versiones está en [`CHANGELOG.md`](CHANGELOG.md). Los textos de licencia del workspace están en `LICENSE-MIT` y `LICENSE-APACHE`.
