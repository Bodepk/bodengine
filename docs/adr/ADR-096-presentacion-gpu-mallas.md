# ADR-096: Presentación GPU de mallas 3D en el bucle C++ (E84)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-025](ADR-025-cpp-3d.md) (superficie CPU), [ADR-048](ADR-048-fuera-fase-shaders-gpu.md) (PBR/shaders fuera de fase), [ADR-017](ADR-017-demo-render.md) (`on_render`), [ADR-032](ADR-032-vista-3d-cpu-editor.md) (vista 3D CPU del editor), [ADR-058](ADR-058-cierre-informe-tecnico.md) (determinismo), [ADR-022](ADR-022-cpp-sdk.md) (ABI exacta)

## Contexto

ADR-025 dejó `lunar_render3d` como una cola CPU de mallas validadas y aplazó su presentación en pantalla. ADR-048 excluyó de la Fase 3 el shader graph, los shaders de usuario, las texturas de material, los normal maps, el z-buffer y el PBR metálico-rugoso en GPU. Hoy la escena de luces carga los seis GLB y `submit_mesh_draws` valida órdenes, pero ningún píxel de malla llega a la surface.

`lunar_bridge` ya depende a la vez de `lunar_render` (que posee `Device`, `Queue` y `Surface`) y de `lunar_render3d` (que posee las mallas y la cámara), y `Host::on_render` ya llama a `Engine::flush_render(renderer)` para las órdenes 2D. Ese es el punto natural para entregar también las órdenes 3D sin abrir un segundo dispositivo ni cambiar la ABI.

`editor_ui` no puede ser el destino de este corte: el gate de CI exige que su árbol **no** incluya `lunar_render` ni `wgpu`, y ADR-048 pide una decisión explícita sobre el dispositivo compartido con `eframe`. La vista 3D del editor seguirá siendo CPU.

## Decisión

- E84 añade un pase de mallas con profundidad a `lunar_render::Renderer` y lo conecta desde `lunar_bridge::Engine::flush_render`, dentro del `on_render` ya existente. `Renderer` sigue siendo el único dueño de `Device`, `Queue`, `Surface` y del texture de profundidad; no se crea otro dispositivo, no se lanzan hilos y no cambia `lunar_platform::run`.
- `lunar_render3d` gana un acceso **solo de lectura** a la geometría ya validada (`MeshData` interno expuesto como referencia y un iterador/id de mallas). No se exponen tipos de `gltf`, Rapier ni `wgpu`; el cargador y la validación de ADR-025 quedan intactos.
- `lunar_render` gana una feature opcional `mesh3d` que activa una dependencia de `lunar_render3d` como crate Rust puro; la bridge la habilita explícitamente. Así el gate 2D sigue sin `lunar_render3d`, el gate 3D sigue sin `lunar_assets`/`gltf` ni `lunar_bridge`, y `editor_ui` continúa sin `lunar_render`. `wgpu` sigue confinado en `lunar_render`; no hay dependencias externas nuevas. Sin la feature, `render()` conserva exactamente su pase 2D anterior.
- `Renderer` obtiene una operación aditiva `set_meshes(&Renderer3D)` que:
  - sube cada malla una sola vez a buffers de vértices e índices, indexados por el handle opaco de `render3d`, y libera los buffers de las mallas eliminadas;
  - empaqueta por orden un slot de uniform alineado (256 bytes) con `view_projection`, `model` y `color`;
  - usa como color final el producto componente a componente del color base de la malla por el color de la orden, ambos validados en `[0, 1]`;
  - conserva la semántica de ADR-025: las órdenes se acumulan hasta `begin_render` y una orden inválida no llega al pase GPU.
- `render()` pasa a encodear dos pases sobre la misma surface: primero el pase de mallas con `LoadOp::Clear` de color y un attachment `Depth32Float` con `LoadOp::Clear(1.0)`; después el pase actual del triángulo y sprites con `LoadOp::Load`. Así el z-buffer evita el orden de pintor entre mallas y el overlay 2D sigue dibujándose encima. La textura de profundidad se recrea con el viewport, igual que la configuración de surface, y un viewport `None` sigue omitiendo el frame sin panic.
- El shader nuevo (`mesh.wgsl`) es fijo y compilado con `include_str!`: vértices intercalados `(posición, normal, UV)`, transformación `view_projection * model`, normal rotada por la parte lineal de `model` y normalizada, e iluminación Lambert con luz direccional constante, ambient `0.25` y difusa `0.75`. No hay texturas, materiales PBR, sombras ni shaders de usuario: ADR-048 sigue vigente para ese bloque.
- El límite de órdenes por frame se gestiona redimensionando el buffer de uniforms; no se introduce un tope arbitrario nuevo. Los slots se alinean con `min_uniform_buffer_offset_alignment` del dispositivo.
- `flush_render` entrega `self.render3d` al renderer y pliega cualquier fallo en el contador `invalid_draws` ya existente, con el mismo aviso por `stderr` que las órdenes 2D. No se añaden métodos ni structs a la ABI C++: `MeshDrawCpp`, `submit_mesh_draws`, `mesh_draw_count`, `set_camera3d` y `view_projection3d` conservan firma y semántica. La versión exacta del SDK sigue siendo `0.2.0`.
- No cambian el esquema v2, `Component::Mesh`, `EditorDocument`, las preferencias del editor ni los seis GLB de `assets/lighting_test/`.
- Las pruebas nuevas son headless y puras: empaquetado de uniforms, plata de dibujo y acceso de solo lectura a geometría. Ningún test crea un dispositivo GPU; la verificación visual queda para el ejemplo con ventana.

## Consecuencias

- Los juegos C++ que ya envían `MeshDrawCpp` ven mallas glTF reales con profundidad en el frame presentado, sin tocar una sola línea de C++ ni regenerar headers.
- `editor_ui` mantiene su vista 3D CPU y su gate sin `wgpu`; mostrar las mismas mallas en el editor exigirá una ADR posterior que defina el dispositivo compartido con `eframe`.
- La compatibilidad ABI, el esquema de escenas y los gates de features quedan intactos; la única dependencia nueva es interna y opcional (`lunar_render → lunar_render3d`, solo con `mesh3d`).
- Quedan fuera de este hito: transparencia ordenada, skinning, múltiples luces, sombras, texturas de material y PBR.
