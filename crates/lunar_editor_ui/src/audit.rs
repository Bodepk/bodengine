//! Auditoría automática del editor completo sin ventana ni GPU.
//!
//! No sustituye la revisión visual humana: comprueba que todas las superficies
//! de los hitos se dibujan juntas, sin panics, que los textos clave están
//! presentes y que la barra superior cabe en el tamaño mínimo soportado.

use egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};
use lunar_editor::EditorDocument;

use crate::app::EditorApp;
use crate::layout::TOOLBAR_HEIGHT;
use crate::tools::EntityTemplate;
use crate::view3d::{ShadingMode, ViewMode};

fn frame(app: &mut EditorApp, ctx: &Context, size: Vec2) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut output = ctx.run_pass(input, |ctx| {
        let builder = egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(Pos2::ZERO, size))
            .layout(egui::Layout::top_down(egui::Align::Min));
        let mut ui = egui::Ui::new(ctx.clone(), egui::Id::unique("auditoria"), builder);
        app.draw(&mut ui, ctx);
    });
    output.textures_delta.clear();
    output
}

fn render(app: &mut EditorApp, ctx: &Context, size: Vec2) -> FullOutput {
    frame(app, ctx, size);
    frame(app, ctx, size)
}

fn shapes(output: &FullOutput) -> Vec<&Shape> {
    fn collect<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, out);
                }
            }
            _ => out.push(shape),
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut out);
    }
    out
}

fn texts(output: &FullOutput) -> Vec<(String, Rect)> {
    shapes(output)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            _ => None,
        })
        .collect()
}

fn has_text(output: &FullOutput, expected: &str) -> bool {
    texts(output)
        .iter()
        .any(|(text, _)| text == expected || text.contains(expected))
}

fn app_at(size: Vec2) -> (Context, EditorApp) {
    let ctx = Context::default();
    let mut app = EditorApp::new(None, &ctx);
    app.path = std::env::temp_dir().join(format!("lunar_audit_{}.json", std::process::id()));
    app.document = EditorDocument::new();
    app.scene_stamp = None;
    app.view_mode = ViewMode::ThreeD;
    app.shading_mode = ShadingMode::Wireframe;
    app.show_grid3d = true;
    app.set_status("");
    let _ = size;
    (ctx, app)
}

#[test]
fn the_full_editor_draws_every_main_surface_at_supported_sizes() {
    for [width, height] in [crate::layout::WINDOW_SIZE, crate::layout::MIN_WINDOW_SIZE] {
        let size = Vec2::new(width, height);
        let (ctx, mut app) = app_at(size);
        let output = render(&mut app, &ctx, size);

        for expected in [
            "Archivo",
            "Editar",
            "Ver",
            "Jerarquía",
            "+ Crear",
            "Prefabs",
            "Assets",
            "Inspector",
            "Consola",
            "Listo",
            "2D",
            "3D",
            "Vista 3D",
            "Sombreado",
            "Rejilla",
            "Colisionadores",
            "Material:",
            "Luces:",
            "Global (Q)",
            "Local (Q)",
            "Restablecer cámara",
            "Encuadrar (F)",
            "?",
            "▶ Play",
        ] {
            assert!(
                has_text(&output, expected),
                "falta '{expected}' en {size:?}"
            );
        }
        for obsolete in [
            "Derecho orbitar",
            "Arrastra los ejes del grupo para trasladar",
            "Rotar/escalar desde el inspector",
            "W mover ·",
        ] {
            assert!(
                !has_text(&output, obsolete),
                "sobra texto de guía '{obsolete}' en {size:?}"
            );
        }
        assert!(
            !has_text(&output, "Lunar Editor"),
            "el título sobra junto al menú Archivo"
        );

        let toolbar = texts(&output)
            .into_iter()
            .filter(|(_, rect)| rect.min.y >= 0.0 && rect.max.y <= TOOLBAR_HEIGHT + 4.0)
            .collect::<Vec<_>>();
        assert!(toolbar.len() >= 5, "barra vacía en {size:?}");
        for (text, rect) in toolbar {
            assert!(
                rect.min.x >= -2.0 && rect.max.x <= width + 2.0,
                "texto '{text}' fuera de la barra en {size:?}: {rect:?}"
            );
        }
    }
}

#[test]
fn the_2d_canvas_also_offers_the_3d_switch() {
    let size = Vec2::new(1280.0, 720.0);
    let (ctx, mut app) = app_at(size);
    app.view_mode = ViewMode::TwoD;
    let output = render(&mut app, &ctx, size);
    for expected in [
        "2D",
        "3D",
        "Rejilla",
        "Col",
        "Snap 0.25 / 15°",
        "Zoom ",
        "Herramienta:",
        "Global (Q)",
        "Local (Q)",
        "?",
        "▶ Play",
    ] {
        assert!(has_text(&output, expected), "falta '{expected}' en 2D");
    }
    for obsolete in ["W mover ·", "F encuadrar"] {
        assert!(!has_text(&output, obsolete), "sobra '{obsolete}' en 2D");
    }
}

#[test]
fn collider_overlays_appear_in_both_viewports_and_can_be_hidden() {
    let size = Vec2::new(1280.0, 720.0);
    let (ctx, mut app) = app_at(size);
    app.create_from_template(EntityTemplate::Collider2D);
    app.create_from_template(EntityTemplate::Collider3D);

    let output = render(&mut app, &ctx, size);
    assert!(
        has_text(&output, "Fijo"),
        "falta la etiqueta del colisionador 3D"
    );

    app.view_mode = ViewMode::TwoD;
    app.select_clicked(1, false, false);
    let output = render(&mut app, &ctx, size);
    assert!(
        has_text(&output, "Fijo"),
        "falta la etiqueta del colisionador 2D"
    );

    app.show_colliders = false;
    let output = render(&mut app, &ctx, size);
    assert!(
        !has_text(&output, "Fijo"),
        "la superposición sigue visible al desactivarla"
    );
}

#[test]
fn all_milestone_windows_open_together_without_panics() {
    let size = Vec2::new(1600.0, 900.0);
    let (ctx, mut app) = app_at(size);
    app.show_environment = true;
    app.show_history = true;
    app.show_validation = true;
    app.show_timeline = true;
    app.show_log = true;
    app.show_ui_editor = true;
    app.show_recovery = true;
    app.persisted_windows = [true; 7];
    app.create_from_template(EntityTemplate::Cube);
    app.create_from_template(EntityTemplate::Light3D);

    let output = render(&mut app, &ctx, size);
    for expected in [
        "Entorno 3D",
        "Historial",
        "Validación de escena",
        "Exportar informe",
        "Errores",
        "Avisos",
        "Buscar:",
        "Categoría",
        "Timeline de animación",
        "Editor de UI",
        "Vista previa en el editor",
        "Autoguardado y recuperación",
        "Autoguardar cada",
        "Historial de estado",
        "Cubo 1",
        "Luz 3D 2",
    ] {
        assert!(has_text(&output, expected), "falta la ventana '{expected}'");
    }
    for expected in ["Entorno:", "?", "▶ Play"] {
        assert!(has_text(&output, expected), "falta '{expected}' en 3D");
    }
}

#[test]
fn every_shading_mode_draws_with_primitives_and_lights() {
    let size = Vec2::new(1280.0, 720.0);
    let (ctx, mut app) = app_at(size);
    app.create_from_template(EntityTemplate::Cube);
    app.create_from_template(EntityTemplate::Plane);
    app.create_from_template(EntityTemplate::Wall);
    app.create_from_template(EntityTemplate::Column);
    app.create_from_template(EntityTemplate::Ramp);
    app.create_from_template(EntityTemplate::Light3D);

    for mode in ShadingMode::ALL {
        app.shading_mode = mode;
        let output = render(&mut app, &ctx, size);
        assert!(has_text(&output, "Cubo 1"), "falló {}", mode.label());
        assert!(has_text(&output, "Rampa 5"), "falló {}", mode.label());
    }
}

#[test]
fn multi_selection_offers_alignment_and_distribution_controls() {
    let size = Vec2::new(1280.0, 720.0);
    let (ctx, mut app) = app_at(size);
    app.create_from_template(EntityTemplate::Empty);
    app.create_from_template(EntityTemplate::Empty);
    app.select_clicked(1, false, false);
    app.select_clicked(2, true, false);

    let output = render(&mut app, &ctx, size);
    for expected in [
        "Alinear y distribuir (ADR-117)",
        "Mín",
        "Centro",
        "Máx",
        "Distribuir",
    ] {
        assert!(has_text(&output, expected), "falta '{expected}'");
    }
}
