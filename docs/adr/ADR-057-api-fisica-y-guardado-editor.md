# ADR-057: API de física completa y guardado atómico del editor

- Estado: Aceptada
- Fecha: 2026-11-28
- Relacionada: ADR-010/011 (física 2D/3D), ADR-022/029 (SDK C++ `ExactVersion`), ADR-008 (escenas), ADR-045 (historial etiquetado)

## Contexto

El informe técnico externo (H-05, M-07) detecta que la física no permite mover cuerpos kinemáticos por posición, fijar velocidad, bloquear rotación, marcar colisionadores como sensores, consultar eventos de colición ni borrar colisionadores; desde C++ tampoco se pueden borrar cuerpos, y `BodyState` 2D no expone la rotación. El jugador del plataformas es dinámico sin bloqueo de rotación, así que una esquina puede girarlo aunque el sprite no dibuje esa rotación. Por otro lado, `Scene::save_to_path` trunca el fichero antes de escribir y el historial undo/redo de `EditorDocument` crece sin límite.

## Decisión

### Física (H-05)

- `PhysicsWorld2D`/`PhysicsWorld3D` añaden, con validación de finitos y handles opacos: `set_linear_velocity`, `set_position`, `set_next_kinematic_position`, `lock_rotation`, `remove_collider`, `colliders_of`, `set_collider_sensor`, `set_collider_events` y `drain_collision_events`.
- `set_position` usa `set_next_kinematic_translation` para cuerpos `KinematicPositionBased` y `set_translation` para los demás; `set_next_kinematic_position` solo actúa sobre kinemáticos. `lock_rotation` usa `lock_rotations` de Rapier.
- Los colisionadores pueden crearse con `with_sensor`/`with_collision_events` o cambiar esas banderas en caliente. `step` usa `step_with_events` con un `ChannelEventCollector`; los eventos se convierten a `CollisionEvent2D`/`CollisionEvent3D` con ids públicos del crate y se entregan con `drain_collision_events`.
- La bridge C++ **no modifica ningún POD existente ni ninguna firma existente**: `BodyState` sigue igual. Añade símbolos nuevos (`remove_body`, `remove_collider`, `set_linear_velocity`, `set_position`, `set_next_kinematic_position`, `lock_rotation`, `set_collider_sensor`, `set_collider_events`, consulta de eventos y `body_state2d`) y PODs nuevos `BodyState2DCpp` y `CollisionEventCpp`. `BodyState3DCpp` ya incluía rotación.
- El SDK se regenera con la misma versión `0.2.0`; `ExactVersion` sigue exigiendo emparejar headers y biblioteca de la misma release. El consumo de símbolos nuevos con una biblioteca antigua falla en enlazado, no silenciosamente.
- El plataformas bloquea la rotación del jugador y trata `BodyType::Sensor` como cuerpo fijo con colisionador sensor; no se dibuja rotación de sprites en este lote.

### Editor y escenas (M-07)

- `Scene::save_to_path` escribe a un fichero temporal **en el mismo directorio**, hace `sync_all` y después `fs::rename` sobre la ruta final. Si falla cualquier paso, borra el temporal y deja el fichero anterior intacto.
- `EditorDocument` limita `undo`, `redo` y sus etiquetas a `MAX_HISTORY = 200` pasos, descartando la entrada más antigua. `undo_to`/`redo_to` siguen funcionando sobre el historial acotado.
- No se cambia el esquema v2, la firma de `save_to_path`, el formato JSON ni la ABI existente; solo se refuerza el comportamiento.

## Consecuencias

- Los juegos C++ pueden destruir cuerpos y colisionadores, mover kinemáticos, fijar velocidades, inmovilizar la rotación y reaccionar a sensores/eventos sin exponer Rapier.
- Los eventos se entregan por ids de `lunar_physics*`, no por handles Rapier; la bridge los traduce a ids públicos.
- Un guardado interrumpido ya no corrompe la escena: o queda la versión anterior o la nueva completa.
- El historial del editor deja de crecer sin límite; las etiquetas siguen alineadas con las pilas.
- No se añaden dependencias, no se activa `enhanced-determinism`, no se dibuja rotación de sprites y no se introduce PBR, sombras, IBL ni lightmapping.
