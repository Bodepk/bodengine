# ADR-055: Volumen efectivo y ciclo de vida de las reproducciones

- Estado: Aceptada
- Fecha: 2026-11-28
- Relacionada: ADR-014 (`rodio` confinado), ADR-024 (audio desde C++)

## Contexto

La revisión técnica externa detectó dos fallos en `lunar_audio` (M-01, M-02):

1. `set_volume(handle, v)` escribía directamente el volumen del reproductor, ignorando el maestro, mientras `set_master_volume(v)` sobrescribía todas las reproducciones activas con el valor maestro. Las dos operaciones se pisaban entre sí.
2. `AudioPlayer::playing` solo se limpiaba con `stop`/`stop_all`, de modo que un efecto «lanza y olvida» dejaba entradas terminadas para siempre. Además cada `play` copiaba todos los bytes del WAV (`sound.bytes.clone()`), y el mapa `plays` de la bridge C++ tampoco podaba sus ids públicos.

## Decisión

- El volumen enviado a `rodio` es siempre `clamp(maestro) × clamp(volumen de reproducción)`. Cada reproducción guarda su volumen propio; `play` empieza en `1.0`, `set_volume` actualiza solo ese valor y `set_master_volume` vuelve a aplicar el producto sin sobrescribirlo.
- `AudioPlayer::set_volume` pasa a tomar `&mut self` para poder conservar el volumen por reproducción. Es un cambio de semántica y de mutabilidad de la API pública de `lunar_audio`; no afecta a los POD ni a las firmas de la ABI `0.2.0` de `lunar_bridge`.
- `SoundData` guarda los bytes en un `Arc<[u8]>` compartido por los decoders. `as_bytes()`, `len()` y `is_empty()` mantienen su firma.
- `AudioPlayer::prune_finished()` elimina las reproducciones cuyo `Player::empty()` es verdadero. Se llama al iniciar cada `play`, en cada `tick`/`tick_system` de la bridge y antes de crear una reproducción desde C++; la bridge retira también los ids públicos cuyo handle ya no esté activo.
- Los handles opacos siguen sin reutilizarse y `is_playing(handle)` conserva su significado.

## Consecuencias

- Subir o bajar el volumen maestro ya no anula el volumen elegido por sonido, y viceversa.
- Reproducir efectos cortos deja de acumular entradas en los mapas de Rust y de C++.
- Cada WAV se copia una sola vez al cargarlo; reproducirlo solo clona un `Arc`.
- No se añaden dependencias y `rodio` sigue confinado en `lunar_audio`; la ABI C++ y el esquema de escenas no cambian.
