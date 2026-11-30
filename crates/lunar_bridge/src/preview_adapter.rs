//! Adaptador Rust entre el contrato de preview y los POD de la bridge (ADR-067).
//!
//! No registra símbolos en `#[cxx::bridge]`: son helpers para Rust que
//! demuestran que `PreviewFrame` entra por la misma puerta que `ReplayFrameCpp`.

use lunar_editor::preview::PreviewFrame;

use crate::ReplayFrameCpp;

/// Convierte un frame del editor al POD que ya consume `Engine::load_replay_frames`.
#[must_use]
pub fn replay_frame_from_preview(frame: PreviewFrame) -> ReplayFrameCpp {
    ReplayFrameCpp {
        elapsed_ns: frame.elapsed_ns(),
        keys: frame.keys(),
        mouse: frame.mouse(),
        cursor_x: frame.cursor_x(),
        cursor_y: frame.cursor_y(),
        scroll_x: frame.scroll_x(),
        scroll_y: frame.scroll_y(),
    }
}

/// Reconstruye un frame del editor desde un POD de la bridge.
#[must_use]
pub fn preview_frame_from_replay(frame: ReplayFrameCpp) -> PreviewFrame {
    PreviewFrame::from_parts(
        frame.elapsed_ns,
        frame.keys,
        frame.mouse,
        frame.cursor_x,
        frame.cursor_y,
        frame.scroll_x,
        frame.scroll_y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::EngineConfig;
    use lunar_editor::preview::PreviewInput;

    fn config() -> EngineConfig {
        EngineConfig {
            title: "preview-adapter".to_owned(),
            width: 640,
            height: 360,
        }
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let frame = PreviewInput::default()
            .with_key(1, true)
            .with_key(9, true)
            .with_mouse(3, true)
            .with_cursor(12.5, -8.25)
            .with_scroll(0.5, -1.75)
            .frame(16_666_667);
        let converted = replay_frame_from_preview(frame);
        assert_eq!(preview_frame_from_replay(converted), frame);
        assert_eq!(converted.elapsed_ns, 16_666_667);
        assert_eq!(converted.keys, 1 | (1 << 8));
        assert_eq!(converted.mouse, 1 << 2);
        assert_eq!(converted.cursor_x, 12.5);
        assert_eq!(converted.scroll_y, -1.75);
    }

    #[test]
    fn non_finite_frames_are_rejected_on_both_sides() {
        let bad = PreviewFrame::from_parts(1, 0, 0, f32::NAN, 0.0, 0.0, 0.0);
        assert!(!bad.is_finite());
        let pod = replay_frame_from_preview(bad);
        assert!(!preview_frame_from_replay(pod).is_finite());
        let mut engine = crate::new_engine(config());
        assert!(!engine.load_replay_frames(&[pod]));
    }

    #[test]
    fn converted_frames_drive_the_existing_replay_api() {
        let frames: Vec<_> = (1..=4)
            .map(|n| {
                replay_frame_from_preview(
                    PreviewInput::default()
                        .with_key(5, n % 2 == 0)
                        .frame(n * 16_666_667),
                )
            })
            .collect();
        let mut recording = crate::new_engine(config());
        assert!(recording.load_replay_frames(&frames));
        assert!(recording.start_replay_playback());
        for _ in 0..frames.len() {
            recording.tick(999_999_999);
        }
        let expected = recording.state_hash();

        let mut replayed = crate::new_engine(config());
        assert!(replayed.load_replay_frames(&frames));
        assert!(replayed.start_replay_playback());
        for _ in 0..frames.len() {
            replayed.tick(999_999_999);
        }
        assert_eq!(replayed.state_hash(), expected);
    }
}
