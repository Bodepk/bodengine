//! Dibujo de la ventana del editor y sincronización del inspector (E86, ADR-098).
//!
//! Este módulo solo orquesta paneles, ventanas y el orden de un frame. Las
//! mutaciones de la escena siguen viviendo en `EditorApp` y pasan por el
//! historial transaccional.

use egui::Ui;

use crate::app::{ComponentEdit, EditorApp};
use crate::assets::assets_ui;
use crate::canvas::canvas_ui;
use crate::layout;
use crate::view3d::ViewMode;
use crate::{hierarchy, inspector};

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.draw(ui, &ctx);
    }

    fn on_exit(&mut self) {
        self.clear_autosave_on_exit();
    }
}

impl EditorApp {
    /// Compara las ventanas auxiliares con la última combinación persistida.
    /// Detecta tanto cierres dentro de `egui` como aperturas desde botones.
    pub(crate) fn sync_window_flags(&mut self) -> bool {
        let current = [
            self.show_log,
            self.show_history,
            self.show_validation,
            self.show_timeline,
            self.show_environment,
            self.show_ui_editor,
            self.show_recovery,
        ];
        let changed = current != self.persisted_windows;
        self.persisted_windows = current;
        changed
    }

    /// Sincroniza los buffers del inspector cuando cambian la selección o la
    /// escena (E86, ADR-098).
    pub(crate) fn sync_inspector(&mut self) {
        let selection = self.document.selection().to_vec();
        if self.synced_selection == selection && self.synced_revision == self.revision {
            return;
        }
        self.synced_selection = selection.clone();
        self.synced_revision = self.revision;

        let Some(id) = selection.first().copied() else {
            self.name_buffer.clear();
            self.translation = [0.0; 3];
            self.rotation = [0.0, 0.0, 0.0, 1.0];
            self.rotation_degrees = [0.0; 3];
            self.scale = [1.0; 3];
            self.component_edit = None;
            return;
        };
        let Some(entity) = self
            .document
            .scene()
            .entities
            .iter()
            .find(|entity| entity.id == id)
            .cloned()
        else {
            return;
        };
        self.name_buffer = entity.name.unwrap_or_default();
        self.translation = entity.transform.translation;
        self.rotation = entity.transform.rotation;
        self.rotation_degrees = crate::helpers::degrees_from_quaternion(entity.transform.rotation);
        self.scale = entity.transform.scale;

        let active = self.component_edit.take().and_then(|edit| {
            let current = self
                .document
                .scene()
                .entities
                .iter()
                .find(|candidate| candidate.id == edit.id)?;
            let component = current.components.get(edit.index)?.clone();
            Some(ComponentEdit { component, ..edit })
        });
        self.component_edit = active;
    }

    /// Dibuja la ventana completa. Separado de `eframe::App` para poder
    /// ejecutarlo en pruebas sin una ventana real (auditoría de UI).
    pub(crate) fn draw(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let ctx = ctx.clone();
        let dt = ctx.input(|input| input.stable_dt);
        let now_ms = (ctx.input(|input| input.time) * 1000.0) as u64;
        self.tick_autosave(std::time::Instant::now());
        ctx.request_repaint_after(self.autosave_interval());
        self.capture_play_input(&ctx);
        self.tick_play(dt);
        self.tick_timeline(dt);
        self.tick_reimport(&ctx, now_ms);
        self.tick_scripts(now_ms);
        self.handle_shortcuts(&ctx);
        self.handle_dropped_preview_files(&ctx);
        self.sync_inspector();

        egui::Panel::top("toolbar")
            .size_range(layout::TOOLBAR_HEIGHT..=layout::TOOLBAR_HEIGHT)
            .resizable(false)
            .show(ui, |ui| hierarchy::toolbar_ui(self, ui));
        let hierarchy_panel = egui::Panel::left("hierarchy")
            .size_range(layout::HIERARCHY_RANGE.0..=layout::HIERARCHY_RANGE.1)
            .default_size(self.hierarchy_width)
            .show(ui, |ui| hierarchy::hierarchy_ui(self, ui));
        let hierarchy_width = hierarchy_panel.response.rect.width();
        let assets_panel = egui::Panel::left("assets")
            .size_range(layout::ASSETS_RANGE.0..=layout::ASSETS_RANGE.1)
            .default_size(self.assets_width)
            .show(ui, |ui| assets_ui(self, ui));
        let assets_width = assets_panel.response.rect.width();
        let inspector_panel = egui::Panel::right("inspector")
            .size_range(layout::INSPECTOR_RANGE.0..=layout::INSPECTOR_RANGE.1)
            .default_size(self.inspector_width)
            .show(ui, |ui| inspector::inspector_ui(self, ui));
        let inspector_width = inspector_panel.response.rect.width();
        // El primero de los paneles inferiores queda pegado al borde de la
        // ventana; la consola se apila encima de la barra de estado.
        egui::Panel::bottom("status")
            .size_range(layout::STATUS_HEIGHT..=layout::STATUS_HEIGHT)
            .resizable(false)
            .show(ui, |ui| {
                let entities = self.document.scene().entities.len();
                if self.status.is_empty() {
                    ui.label(format!("Listo · {entities} entidad(es)"));
                } else {
                    ui.colored_label(
                        egui::Color32::LIGHT_GREEN,
                        format!("{} · {entities} entidad(es)", self.status),
                    );
                }
            });
        let console_panel = egui::Panel::bottom("console")
            .size_range(layout::CONSOLE_RANGE.0..=layout::CONSOLE_RANGE.1)
            .default_size(self.console_height)
            .show(ui, |ui| crate::status::console_ui(self, ui));
        let console_height = console_panel.response.rect.height();
        let sizes_changed = self.sync_panel_sizes(
            hierarchy_width,
            assets_width,
            inspector_width,
            console_height,
        );
        egui::CentralPanel::default().show(ui, |ui| match self.view_mode {
            ViewMode::TwoD => canvas_ui(self, ui),
            ViewMode::ThreeD => crate::view3d::view3d_ui(self, ui),
        });
        crate::dialogs::show(self, &ctx);
        crate::status::log_window(self, &ctx);
        let mut validation_open = self.show_validation;
        if validation_open {
            egui::Window::new("Validación de escena")
                .open(&mut validation_open)
                .show(&ctx, |ui| crate::validation::validation_ui(self, ui));
            self.show_validation = validation_open;
        }
        let mut history_open = self.show_history;
        if history_open {
            egui::Window::new("Historial")
                .open(&mut history_open)
                .show(&ctx, |ui| crate::history::history_ui(self, ui));
            self.show_history = history_open;
        }
        let mut timeline_open = self.show_timeline;
        if timeline_open {
            egui::Window::new("Timeline de animación")
                .open(&mut timeline_open)
                .show(&ctx, |ui| crate::timeline::timeline_ui(self, ui));
            self.show_timeline = timeline_open;
        }
        let mut environment_open = self.show_environment;
        if environment_open {
            egui::Window::new("Entorno 3D")
                .open(&mut environment_open)
                .show(&ctx, |ui| crate::environment::environment_ui(self, ui));
            self.show_environment = environment_open;
        }
        let mut ui_editor_open = self.show_ui_editor;
        if ui_editor_open {
            egui::Window::new("Editor de UI")
                .open(&mut ui_editor_open)
                .show(&ctx, |ui| crate::ui::ui_editor_ui(self, ui));
            self.show_ui_editor = ui_editor_open;
        }
        let mut recovery_open = self.show_recovery;
        if recovery_open {
            egui::Window::new("Autoguardado y recuperación")
                .open(&mut recovery_open)
                .show(&ctx, |ui| crate::recovery::recovery_ui(self, ui));
            self.show_recovery = recovery_open;
        }
        let window_changed = crate::settings::sync_window_state(self, &ctx);
        let filters_changed = crate::settings::sync_filter_state(self);
        let timeline_changed = crate::settings::sync_timeline_state(self);
        if sizes_changed
            || window_changed
            || filters_changed
            || timeline_changed
            || self.sync_window_flags()
        {
            self.save_settings();
        }
    }
}
