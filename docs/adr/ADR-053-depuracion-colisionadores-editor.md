# ADR-053: Depuración de colisionadores en los viewports del editor

- Estado: Aceptada
- Fecha: 2026-11-28

## Contexto

El esquema v2 de `lunar_scenes` ya tiene `Collider2D` y `Collider3D` (ADR-010/011) y el inspector permite editarlos, pero el editor no los muestra: en el lienzo 2D solo se ve la imagen o celda de la entidad y en la vista 3D solo una caja por entidad, sin relación con la forma física. Tampoco hay plantilla para crear un colisionador 3D, y un radio o unas mitades no positivas se guardan sin aviso. Añadir campos al componente o una API de física al editor rompería la compatibilidad de la bridge C++ (`ExactVersion`, ABI `0.2.0`) y ADR-048 deja fuera de Fase 3 el render GPU y los shaders. El runtime sigue usando `lunar_physics2d`/`lunar_physics3d`; la depuración del editor no debe sustituirlo.

## Decisión

- Un módulo puro `colliders.rs` deriva la forma y el color de cada colisionador a partir del componente y de la transformación que ya dibuja el viewport (incluida la vista previa de Play). No usa Rapier, GPU ni tipos nuevos en la escena.
- En 2D, `Ball` se dibuja como círculo y `Cuboid` como rectángulo rotado; en 3D, las tres formas se dibujan como su envolvente alámbrica (para `Ball` y `Capsule`, caja que las contiene). El color distingue el cuerpo: dinámico cian, fijo verde y sensor violeta. Las dimensiones se escalan con la entidad y se omiten si no son finitas y positivas.
- Un único indicador `show_colliders`, persistido como `show_colliders` en `settings.txt` junto a la rejilla (ADR-031/044/052), activa la capa en ambos viewports. Es una preferencia de visualización del editor, no un layout ni una preferencia del juego.
- La plantilla «Colisionador 3D» y el botón «+ Col3D» del inspector usan el componente existente con una caja fija de 1×1×1; todas las mutaciones pasan por `EditorDocument::apply`, con undo/redo.
- La validación de escena avisa si un colisionador tiene dimensiones no finitas o no positivas. No modifica la escena ni escribe sidecars.

## Consecuencias

- No hay dependencias nuevas, cambios en el esquema v2, cambios en la ABI `0.2.0` ni llamadas a las físicas del runtime desde la GUI.
- La superposición es una guía de edición sin z-buffer: en 3D no representa colisiones reales ni sustituye a la simulación de Play (ADR-032).
- Se prueban sin ventana la conversión de formas, los colores por cuerpo, la validación y la presencia del indicador en ambos viewports.
