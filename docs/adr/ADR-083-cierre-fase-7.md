# ADR-083: Cierre de la Fase 7 del editor (E72)

- Estado: Aceptada
- Fecha: 2026-11-30
- Relacionada: [ADR-078](ADR-078-fase-7-fiabilidad-replay.md) (Fase 7), [ADR-082](ADR-082-estado-verificacion-replay.md) (último hito funcional)

## Contexto

Tras E68–E71 la exportación acepta rutas explícitas, el codec exige cabecera y hash, la carga está acotada a 10 000 frames y el resultado de la verificación se muestra en el estado y en el HUD. Falta el cierre documental para que el roadmap y el registro de decisiones reflejen la fase terminada.

## Decisión

- E72 actualiza `README.md` y `CHANGELOG.md` con el resumen de E68–E71, marca `H25` como completada y no introduce código nuevo.
- Se ejecuta la verificación completa antes del commit final: formato, clippy con `-D warnings`, tests de `lunar_editor`/`lunar_editor_ui`, 13 gates de árbol, `cargo test --workspace` con fixture/restauración, enlaces ADR, auditoría ABI, build de la GUI y auditoría headless de 5 segundos.
- La ABI C++ `0.2.0`, el esquema v2 y las dependencias aprobadas permanecen intactos.

## Consecuencias

- El roadmap distingue claramente las fases cerradas y los hitos que las componen.
- La Fase 7 queda lista para ser sucedida por una nueva decisión de producto, sin deuda documental pendiente.
