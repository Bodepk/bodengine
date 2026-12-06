//! Interfaz gráfica opcional del editor (ADR-019).
//!
//! Este crate es solo un frente: abre una ventana con `egui`, muestra la
//! jerarquía y el inspector, y delega cada cambio a `lunar_editor`. No crea
//! dispositivos GPU propios ni expone `wgpu` en su API.

mod align;
mod app;
mod assets;
#[cfg(test)]
mod audit;
mod canvas;
mod colliders;
mod commands;
mod components;
mod config;
mod console;
mod dialogs;
mod dnd;
mod draw;
mod editor_flags;
mod environment;
mod file_picker;
mod gizmo;
mod guids;
mod helpers;
mod hierarchy;
mod history;
mod import_options;
mod inspector;
mod layout;
mod lights;
mod materials;
mod play;
mod prefabs;
mod preview_io;
mod recent;
mod recovery;
mod repair;
mod scene_io;
mod scripts;
mod settings;
mod shortcuts;
mod status;
mod timeline;
mod tools;
mod ui;
mod validation;
mod view3d;
mod viewport_bar;

use std::path::PathBuf;

pub use helpers::next_entity_id;

/// Abre la ventana del editor. El primer argumento, si existe, es un JSON de escena.
pub fn run() -> eframe::Result<()> {
    let scene_path = std::env::args().nth(1).map(PathBuf::from);
    // Icono fijado en el repo: el mismo que eframe 0.37 usa por defecto, para
    // que la ventana y la barra de tareas no dependan de esa versión.
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("el icono embebido del editor es válido");
    // La geometría se restaura antes de crear la ventana (E89, ADR-099).
    let settings = settings::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lunar Editor")
        .with_inner_size(settings.window_size)
        .with_min_inner_size(layout::MIN_WINDOW_SIZE)
        .with_maximized(settings.window_maximized)
        .with_icon(icon);
    if let Some(position) = settings.window_position {
        viewport = viewport.with_position(position);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "lunar_editor_ui",
        options,
        Box::new(move |cc| {
            let mut app = app::EditorApp::new(scene_path.clone(), &cc.egui_ctx);
            app.load_pending_recovery();
            Ok(Box::new(app))
        }),
    )
}
