# ADR-093: Partición de `app.rs`: carga de sidecars (E81)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-092](ADR-092-particion-app-rs-seleccion-comandos.md) (corte anterior), [ADR-058](ADR-058-cierre-informe-tecnico.md) (deuda original)

## Contexto

Los cinco sidecars de escena (`scripts.map.txt`, `materiales`, `lights.map.txt`, `environment.txt`, `ui.map.txt`) se leen en `app.rs`, pero su decodificación ya vive en los módulos de dominio (`scripts.rs`, `materials.rs`, `lights.rs`, `environment.rs`, `ui.rs`). En `app.rs` queda la lectura de fichero, el cálculo de la huella y la asignación a campos con historial privado. Conviene mover la primera parte sin tocar los historiales ni `try_apply`.

## Decisión

- E81 añade a cada módulo de dominio una función `pub(crate)` de carga que devuelve el estado decodificado, su huella y, cuando aplica, los avisos:
  - `scripts::load_map` y `scripts::load_diagnostics`;
  - `materials::load_sidecars`;
  - `lights::load_sidecar`;
  - `environment::load_sidecar`;
  - `ui::load_sidecar`.
- `EditorApp::load_scripts`, `load_materials`, `load_lights`, `load_environment` y `load_ui` conservan su firma y pasan a asignar el resultado, limpiar los historiales y publicar avisos. No se promueven campos privados.
- `environment::load` desaparece: sus dos usos en tests pasan a `load_sidecar(&root.join(FILE)).0`, de modo que solo quede una ruta de lectura.
- La escritura (`write_*_for`), `commit_*`, `restore_*`, `try_apply` y `undo`/`redo` permanecen en `app.rs`: forman la transacción multi-sidecar.
- Se duplican tests de decodificación y huella en los módulos destino; los tests de `app.rs` siguen intactos.
- No cambian formatos de sidecar, claves de preferencias, ABI ni esquema v2. Sin GPU, hilos, dependencias nuevas ni `lunar_bridge`.

## Consecuencias

- La decodificación y el cálculo de huellas dejan de estar duplicados en el orquestador.
- Los historiales paralelos siguen siendo una única transacción en `app.rs`, preservando undo/redo.
- Los cortes restantes serán E82 (assets/GUID) y E83 (play/replay), con la misma verificación completa.
