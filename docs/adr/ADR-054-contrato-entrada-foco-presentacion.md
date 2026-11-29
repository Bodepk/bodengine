# ADR-054: Contrato de entrada, foco y presentación del frame

- Estado: Aceptada
- Fecha: 2026-11-28
- Relacionada: ADR-005 (paso fijo), ADR-006 (input y plataforma), ADR-009 (estado GPU), ADR-023 (ratón compartido con C++)

## Contexto

La revisión técnica externa sobre `eefd398` detectó tres problemas de contrato que siguen presentes en `25569bd`:

1. `Engine::update` limpia los flancos de tecla con `input.end_frame()` incluso cuando el reloj de paso fijo no ejecuta ningún substep. A 144 Hz eso descarta pulsaciones que ningún sistema vio, y si un frame ejecuta varios substeps un mismo flanco podría verse más de una vez.
2. La plataforma pide un redraw incondicionalmente tras cada `RedrawRequested`, aunque `Renderer::render()` devuelva `Skipped` por minimizado u ocluido, y no hace nada ante `SurfaceLost`.
3. Al perder el foco se pierden los eventos de liberación, el cursor nunca vuelve a ser inválido y no hay forma de notificar `CursorLeft` a la aplicación.

La fachada C++ ya esquiva (1) clonando el `InputState` antes de `update`; ese parche no puede seguir siendo el contrato público.

## Decisión

- **Flancos de entrada (H-02).** Un flanco se entrega al **primer substep** del primer frame que ejecute al menos un tick. `Engine::update` limpia `just_pressed`/`just_released` después de ese primer substep; si `substeps == 0`, los flancos **se conservan** para el siguiente frame. `InputState::end_frame()` mantiene su significado y pasa a delegar en `clear_edges()`.
- `InputState` expone `edge_epoch()` y `clear_edges()`. `edge_epoch` cambia solo cuando aparece un flanco real, no al limpiar. Los consumidores que guardan una copia del estado (la bridge C++) usan el epoch para no entregar el mismo flanco dos veces en frames sin ticks. No se añaden recursos al ECS ni se cambia la ABI `0.2.0`.
- **Ciclo de presentación (M-05).** La plataforma usa `ControlFlow::Wait` mientras el frame se omite y `Poll` cuando se presenta; no pide redraw tras un `Skipped`. Ante `RenderError::SurfaceLost` se recrea la surface con la misma ventana y se reconfigura el `Renderer` conservando dispositivo, canalizaciones y texturas ya subidas mediante `Renderer::replace_surface`.
- **Foco y cursor (M-06).** `WindowEvent::Focused(false)` libera las teclas y botones que la plataforma tenía registrados como pulsados y notifica `PlatformApp::on_focus_lost()`. `WindowEvent::CursorLeft` notifica `PlatformApp::on_cursor_left()`. Ambos métodos son aditivos y tienen implementación por defecto, así que no rompen aplicaciones existentes. La bridge invalida el cursor y limpia los flancos al recibirlos.
- Escape sigue cerrando el bucle desde `lunar_platform`, y `Key` sigue teniendo las mismas nueve variantes: cambiar esa semántica o ampliar el enum requiere su propia ADR porque afecta a la API pública y al POD C++.

## Consecuencias

- Los juegos que lean `was_pressed` desde un sistema ECS reciben cada pulsación exactamente una vez, incluso si llega en un frame sin ticks.
- Los consumidores por instantánea siguen funcionando, pero deben usar `edge_epoch()` si necesitan distinguir un flanco nuevo de uno pendiente.
- Minimizar la ventana deja de consumir un núcleo de CPU; recuperar la superficie ya no exige reconstruir el motor ni volver a subir sprites.
- No se añaden dependencias (`winit 0.30` y `wgpu 30` ya estaban), no se tocan los POD de `lunar_bridge` ni el esquema v2, y la ABI sigue siendo `ExactVersion 0.2.0`.
- B-01 (textos de licencia) y H-01 (render de sprites v2 en el ejemplo) son correcciones localizadas y no necesitan decisión de arquitectura.
