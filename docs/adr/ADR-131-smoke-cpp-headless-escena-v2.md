# ADR-131: Smoke C++ headless de escena v2 (prefab + animación) (H58)

- Estado: Aceptada
- Fecha: 2026-12-10
- Relacionada: [ADR-127](ADR-127-fase-14-runtime-datos-sin-gpu.md) (Fase 14), [ADR-128](ADR-128-animacion-sprites-cpu.md) (animación CPU), [ADR-129](ADR-129-instanciacion-prefabs-bridge.md) (instanciación prefabs), [ADR-130](ADR-130-read-model-escena-v2-cpp.md) (read-model v2), [ADR-004](ADR-004-ffi.md) (frontera C++)

## Contexto

H55–H57 añadieron evaluación determinista de animación de sprites, instanciación de prefabs y un read-model de escena v2 en la bridge C++, todo sin GPU. Falta una verificación de integración headless desde C++ que cubra el flujo real del consumidor: cargar una escena v2, instanciar un prefab, consultar el read-model y avanzar la animación por ticks deterministas.

El entorno de desarrollo actual no dispone de GPU, por lo que la verificación no debe abrir ventanas, surfaces ni devices, ni ejecutar renders reales.

## Decisión

- Se añade un smoke C++ headless (`examples/cpp_smoke`) que:
  - carga una escena v2 de fixture (`examples/cpp_smoke/assets/smoke_v2.scene.json`) mediante `new_game_engine` + `load_scene`;
  - verifica el read-model v2 (nombre de escena, conteo/nombre de prefabs, `EntityInfoV2`, sprite/clip);
  - instancia el prefab por nombre con `scene_instantiate_prefab` y comprueba el conteo/ids/resultados;
  - avanza tiempo en pasos fijos (ns explícitos, 60 Hz) y muestrea `scene_sprite_animation_sample`, verificando determinismo y valores esperados (incluido fin de clip no loop).
- El smoke no abre ventana ni usa GPU; se ejecuta como binario normal (`--headless` no es necesario porque ya no crea ventana). La escena de fixture es datos puros (JSON) y no requiere assets de imagen/audio reales para la evaluación de animación.
- No se cambia la ABI C++ `0.2.0`, el esquema v2 ni símbolos existentes; solo se usa la API aditiva de H55–H57.
- La verificación queda cubierta por `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`, `cargo check -p lunar --all-features` y la compilación/ejecución del smoke C++ cuando la toolchain CMake está disponible.

## Consecuencias

- El flujo headless C++ de escena v2 queda protegido por una prueba de integración reproducible sin GPU.
- La fixture del smoke sirve como ejemplo mínimo de escena v2 consumible desde C++.
- No se valida presentación GPU; eso sigue diferido a la Fase 17.
