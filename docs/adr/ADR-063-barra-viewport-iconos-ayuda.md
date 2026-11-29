# ADR-063: Barra del viewport compacta y ayuda por hover

- Estado: Aceptada
- Fecha: 2026-11-29
- Relacionada: ADR-020 (editor visual), ADR-032 (vista 3D CPU), ADR-044/061 (persistencia de vistas), ADR-053 (colisionadores), ADR-054 (entrada, foco y presentación)
- Supersede parcialmente: solo las frases de guía estática de las barras de los viewports introducidas desde ADR-032 y ADR-044; las etiquetas de los botones, la persistencia y la semántica de los controles no cambian

## Contexto

Las barras superiores de los viewports 2D y 3D acumulan frases de guía (`W mover · E rotar · R escalar…`, `Derecho orbitar · central desplazar…`) que ocupan casi toda la anchura y empujan el botón de Play fuera del área visible en ventanas estrechas. Además, el viewport 3D no ofrece los controles de Play que sí tiene el 2D, aunque `PlayState` es estado compartido del editor. Las etiquetas de los botones (`Rejilla`, `Colisionadores`, `Sombreado`, `Global (Q)`, `▶ Play`, etc.) son información de control y deben permanecer visibles.

La ayuda sigue siendo necesaria, pero no debe competir con el lienzo: el usuario pide que la guía aparezca solo al pasar el cursor por el control al que pertenece. `egui` ya notifica `Response::hovered` y permite dibujar texto dentro del rect del viewport sin diálogos ni dependencias nuevas.

## Decisión

- Las barras conservan las etiquetas originales de todos los controles (`Rejilla`, `Col`/`Colisionadores`, `Snap 0.25 / 15°`, `Zoom`, `Herramienta`, `Sombreado`, `Material`, `Luces`, `Entorno`, `Distancia`, `Global (Q)`, `Local (Q)`, `Restablecer cámara`). Solo se retiran las frases de guía que no identifican un control.
- Se añade un estado transitorio `ViewportHint` en `EditorApp`: cuando un control está bajo el cursor, registra el texto explicativo asociado. Ese texto se dibuja en un pequeño panel en la esquina superior derecha **del viewport** y desaparece al retirar el cursor. No se persiste en `settings.txt`, no se escribe en disco y no viaja a la bridge C++.
- La ayuda agrupada (atajos `W/E/R/Q/F`, zoom y paneo en 2D; orbitar, desplazar, rueda e instrucciones del gizmo en 3D) se asocia a un único control `?` de cada barra. El estado puntual (zoom, distancia, material, luces, entorno, tiempo de Play) se añade además al panel del control correspondiente, sin quitar la etiqueta visible.
- Los controles de Play/Pause/Resume/Stop pasan a un helper compartido y están presentes en **ambos** viewports con las etiquetas originales: `▶ Play`, `⏸ Pausa`, `▶ Reanudar` y `■ Stop`. El estado y el tiempo de simulación se añaden al panel de ayuda. Los atajos (Espacio/Esc) y las transiciones de `PlayState` no cambian.
- No se añaden dependencias, campos al esquema v2, tipos FFI ni render GPU. Todas las mutaciones siguen pasando por `EditorApp::apply` o por los métodos ya autorizados de preferencias y Play.

## Consecuencias

- La barra cabe en el tamaño mínimo de ventana sin desplazar el botón de Play.
- El panel de ayuda es contextual y efímero: no sustituye a la consola ni al panel de validación.
- Las pruebas de auditoría deben comprobar que las etiquetas de los botones siguen presentes, que el panel de ayuda aparece solo al hover y que las frases de guía retiradas ya no están en la barra.
