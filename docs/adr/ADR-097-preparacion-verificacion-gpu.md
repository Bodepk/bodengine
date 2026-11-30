# ADR-097: Preparación headless de la verificación GPU (E85)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-096](ADR-096-presentacion-gpu-mallas.md) (pase GPU de mallas), [ADR-009](ADR-009-render.md) (`wgpu` confinado en render), [ADR-058](ADR-058-cierre-informe-tecnico.md) (verificación determinista)

## Contexto

H28 entregó el pase de mallas con profundidad, pero el entorno actual no permite comprobar el resultado en pantalla. Tres riesgos quedan sin cubrir y **no necesitan GPU** para Detectarse:

1. El shader `mesh.wgsl` solo se compila cuando se crea un dispositivo; un error WGSL aparecería tarde.
2. `Renderer::new_blocking` usa `RequestAdapterOptions::default()`, así que un adaptador software de fallback no se elige de forma explícita.
3. El empaquetado de uniforms ya tiene tests, pero no existe una instantánea legible del frame que se enviaría al pase GPU.

ADR-009 mantiene `wgpu` fuera de la lógica de juego y de `editor_ui`; ADR-096 dejó la prueba visual para el final. Esta decisión reduce lo que quedará pendiente cuando haya hardware disponible.

## Decisión

- E85 añade un test puro que parsea y valida `mesh.wgsl` con el re-export `wgpu::naga`. No hay dependencia externa nueva: `naga` ya llega con `wgpu`.
- `lunar_render` gana un tipo aditivo `AdapterOptions { force_fallback_adapter: bool }` con `Default` en `false` y un constructor `Renderer::new_blocking_with_options(...)`. `new_blocking` conserva su firma y delega en el nuevo constructor con las opciones por defecto.
- `lunar_platform` interpreta la variable de entorno `RMOTOR_FORCE_FALLBACK_ADAPTER` (`1`, `true` o `yes`, sin distinción de mayúsculas) y usa el constructor con opciones tanto al crear el renderer como al recrearlo tras perder la surface. El valor por defecto sigue siendo el comportamiento actual. El parser de la variable es una función pura con tests y la variable no se persiste en `settings.txt`.
- Bajo la feature `mesh3d`, `lunar_render` expone `MeshFrameSnapshot` y `mesh_frame_snapshot(&Renderer3D) -> Option<MeshFrameSnapshot>`: vista×proyección, id de malla, modelo, color final y slot de cada orden. `set_meshes` construye primero esa instantánea y la usa para empaquetar los uniforms, de modo que los tests cubren exactamente los datos que recibirá la GPU.
- Ningún test crea un dispositivo ni una surface. No se ejecuta `render()` con mallas en CI; la comprobación visual sigue diferida hasta que haya hardware.
- No cambian la ABI C++ `0.2.0`, los POD compartidos, el esquema v2, `editor_ui`, las preferencias ni las features de los gates de árbol.

## Consecuencias

- Un error de WGSL o de empaquetado se detecta antes de instalar una GPU.
- Cuando haya hardware, la verificación final consistirá en ejecutar el ejemplo con ventana; si no se encuentra adaptador físico, `RMOTOR_FORCE_FALLBACK_ADAPTER=1` permite probar con WARP/lavapipe sin tocar código.
- La preview GPU del editor sigue pendiente de una decisión posterior sobre el dispositivo compartido con `eframe`.
