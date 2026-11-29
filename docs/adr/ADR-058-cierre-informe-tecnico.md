# ADR-058: Cierre del informe técnico — recursos, límites GPU, recarga y determinismo

- Estado: Aceptada
- Fecha: 2026-11-28
- Relacionada: ADR-010/011 (física), ADR-018/021 (plataformas), ADR-022/029 (SDK C++ `ExactVersion`), ADR-027 (escenas v2), ADR-045/046 (historial y validación), ADR-048 (fuera de Fase 3)

## Contexto

Tras ADR-054…057 quedan pendientes del informe técnico externo los hallazgos M-03, M-04, el resto de M-07, M-08 y B-02…B-06. Afectan al ciclo de vida de sprites, a los límites del dispositivo GPU, a la validación y recarga de escenas, a la política de determinismo del replay y a detalles de formato y del ejemplo jugable.

## Decisión

### Recursos de render (M-03, M-04)

- Se añade `remove_sprite` al renderer 2D y un símbolo nuevo en la bridge, sin cambiar PODs ni firmas existentes. Se liberan las texturas y se retiran las entradas de los mapas públicos.
- La bridge descarta el RGBA en CPU después de subir la hoja y no vuelve a definir hojas ya cargadas cuando un intento de subida falla.
- Un draw inválido se descarta de forma individual; ya no borra el resto de dibujos del frame. Se mantiene un contador de dibujos inválidos para diagnóstico.
- Las dimensiones se validan leyendo la cabecera antes de decodificar y se contrastan con `device.limits().max_texture_dimension_2d`. La creación del dispositivo usa los límites del adaptador como respaldo. No se añaden dependencias.

### Escenas y replay (M-07, M-08)

- `Scene::validate` detecta ciclos con un mapa id→padre en una pasada (O(n)), conservando los mismos errores públicos.
- `poll_scene_reload` filtra por fecha de modificación y acota los reintentos cuando el fichero está a medio escribir.
- Se documenta que `state_hash` es determinista solo dentro de la misma máquina y compilación: Rapier no activa `enhanced-determinism`. No se cambia la feature para no alterar hashes existentes ni el workspace bloqueado.
- `last_elapsed_ns` tiene un único significado por ruta de tick y el replay se detiene solo al agotar los frames.

### API y formato (B-02…B-06)

- Se documentan la semántica de envío de dibujos 2D/3D, el error descartado por `run()` y el comportamiento de cxx ante excepciones C++; no se cambia la firma ABI `0.2.0`.
- `Collider2D` pasa a serializarse como `collider2d`, con alias `collider2_d` para escenas antiguas: el cambio es retrocompatible con el esquema v2.
- El plataformas interpola la cámara con `dt`, comprueba el suelo con varios rayos y evita acumular impulsos de salto.
- El README aclara el estado 3D. La partición de `lunar_editor_ui/src/app.rs` se difiere: es un cambio de mantenimiento sin impacto funcional y con alto riesgo de regresión en la interfaz.

## Consecuencias

- Los recursos de GPU tienen ciclo de vida explícito y un draw corrupto no deja la pantalla vacía.
- La validación y la recarga de escenas dejan de crecer con el tamaño de la escena o con la frecuencia de sondeo.
- Los replay siguen siendo comparables en la misma máquina; no se promete compatibilidad entre plataformas.
- Las escenas v2 con `collider2_d` siguen cargando; las nuevas usan `collider2d`.
- No se activa PBR GPU, sombras, IBL, lightmapping ni shader graph; no se amplía `Key`; la ABI de `lunar_bridge` sigue siendo `ExactVersion 0.2.0` con símbolos nuevos.
