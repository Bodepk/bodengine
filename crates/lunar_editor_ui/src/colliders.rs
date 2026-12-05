//! Depuración de colisionadores en los viewports del editor (E51, ADR-053).
//!
//! Las formas se derivan de los componentes v2 y de la transformación que ya
//! usa cada vista. No se crea física de Rapier ni se toca la escena: es una
//! superposición de ayuda, dibujada con el `Painter` de `egui`.

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2};
use lunar_scenes::{BodyType, Component, SceneEntity, Shape2D, Shape3D, Transform};

use crate::app::EditorApp;
use crate::canvas::{self, View};
use crate::helpers::angle_from_quaternion;
use crate::view3d::{self, Camera3D};

/// Color de depuración por tipo de cuerpo, compartido por los dos viewports.
#[must_use]
pub(crate) fn body_color(body: BodyType) -> Color32 {
    match body {
        BodyType::Dynamic => Color32::from_rgb(90, 220, 255),
        BodyType::Fixed => Color32::from_rgb(120, 230, 140),
        BodyType::Sensor => Color32::from_rgb(200, 140, 255),
    }
}

/// Etiqueta corta del cuerpo para la entidad seleccionada.
#[must_use]
pub(crate) fn body_label(body: BodyType) -> &'static str {
    match body {
        BodyType::Dynamic => "Dinámico",
        BodyType::Fixed => "Fijo",
        BodyType::Sensor => "Sensor",
    }
}

/// Primer colisionador 2D de una entidad, en orden de componentes.
#[must_use]
pub(crate) fn collider2(entity: &SceneEntity) -> Option<(Shape2D, BodyType)> {
    entity
        .components
        .iter()
        .find_map(|component| match component {
            Component::Collider2D { shape, body } => Some((*shape, *body)),
            _ => None,
        })
}

/// Primer colisionador 3D de una entidad, en orden de componentes.
#[must_use]
pub(crate) fn collider3(entity: &SceneEntity) -> Option<(Shape3D, BodyType)> {
    entity
        .components
        .iter()
        .find_map(|component| match component {
            Component::Collider3D { shape, body } => Some((*shape, *body)),
            _ => None,
        })
}

/// Mitades en mundo de una forma 2D. Una bola ocupa su diámetro en cada eje.
#[must_use]
pub(crate) fn half2(shape: Shape2D) -> [f32; 2] {
    match shape {
        Shape2D::Ball { radius } => [radius; 2],
        Shape2D::Cuboid { half_extents } => half_extents,
    }
}

/// Mitades de la envolvente de una forma 3D, con la cápsula sobre Y.
#[must_use]
pub(crate) fn half3(shape: Shape3D) -> [f32; 3] {
    match shape {
        Shape3D::Ball { radius } => [radius; 3],
        Shape3D::Cuboid { half_extents } => half_extents,
        Shape3D::Capsule {
            half_height,
            radius,
        } => [radius, half_height + radius, radius],
    }
}

/// Una forma solo se dibuja si todas sus mitades son finitas y positivas.
#[must_use]
pub(crate) fn valid_half(half: &[f32]) -> bool {
    !half.is_empty() && half.iter().all(|value| value.is_finite() && *value > 0.0)
}

fn scaled(half: [f32; 3], scale: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|index| half[index] * scale[index].abs())
}

fn fill(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Dibuja los colisionadores 2D sobre el lienzo, después de las entidades.
pub(crate) fn paint_colliders2d(app: &EditorApp, ui: &mut Ui, rect: Rect, view: View) {
    if !app.show_colliders {
        return;
    }
    let painter = ui.painter();
    for entity in &app.document.scene().entities {
        if app.entity_hidden(entity.id) {
            continue;
        }
        let Some((shape, body)) = collider2(entity) else {
            continue;
        };
        let transform = view3d::displayed_transform(app, entity);
        let [half_x, half_y] = half2(shape);
        let half = [
            half_x * transform.scale[0].abs(),
            half_y * transform.scale[1].abs(),
        ];
        if !valid_half(&half) {
            continue;
        }
        let center = canvas::world_to_screen(
            [transform.translation[0], transform.translation[1]],
            rect,
            view,
        );
        let color = body_color(body);
        let stroke = Stroke::new(1.5, color);
        match shape {
            Shape2D::Ball { .. } => {
                let radius = half[0] * view.zoom;
                painter.circle_filled(center, radius, fill(color, 48));
                painter.circle_stroke(center, radius, stroke);
            }
            Shape2D::Cuboid { .. } => {
                let corners = rotated_corners(
                    center,
                    [half[0] * view.zoom, half[1] * view.zoom],
                    transform.rotation,
                );
                painter.add(egui::Shape::convex_polygon(
                    corners.to_vec(),
                    fill(color, 48),
                    Stroke::NONE,
                ));
                for index in 0..4 {
                    painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
                }
            }
        }
        if app.document.selection().contains(&entity.id) {
            painter.text(
                center + Vec2::new(0.0, 8.0),
                Align2::CENTER_TOP,
                body_label(body),
                FontId::proportional(11.0),
                color,
            );
        }
    }
}

/// Esquinas de pantalla TL, TR, BR, BL de una caja 2D rotada.
fn rotated_corners(center: Pos2, half: [f32; 2], rotation: [f32; 4]) -> [Pos2; 4] {
    let angle = angle_from_quaternion(rotation);
    let (sine, cosine) = angle.sin_cos();
    let offsets = [
        Vec2::new(-half[0], half[1]),
        Vec2::new(half[0], half[1]),
        Vec2::new(half[0], -half[1]),
        Vec2::new(-half[0], -half[1]),
    ];
    std::array::from_fn(|index| {
        let offset = offsets[index];
        let rotated = Vec2::new(
            offset.x * cosine - offset.y * sine,
            offset.x * sine + offset.y * cosine,
        );
        center + Vec2::new(rotated.x, -rotated.y)
    })
}

/// Dibuja las envolventes de los colisionadores 3D sobre la vista.
pub(crate) fn paint_colliders3d(app: &EditorApp, ui: &mut Ui, rect: Rect, camera: Camera3D) {
    if !app.show_colliders {
        return;
    }
    let painter = ui.painter();
    for entity in &app.document.scene().entities {
        if app.entity_hidden(entity.id) {
            continue;
        }
        let Some((shape, body)) = collider3(entity) else {
            continue;
        };
        let current = view3d::displayed_transform(app, entity);
        let half = scaled(half3(shape), current.scale);
        if !valid_half(&half) {
            continue;
        }
        let bounds = Transform {
            translation: current.translation,
            rotation: current.rotation,
            scale: half.map(|value| value * 2.0),
        };
        let corners = view3d::box_corners(bounds);
        let color = body_color(body);
        let stroke = Stroke::new(1.5, color);
        for (start, end) in view3d::EDGES {
            if let (Some(a), Some(b)) = (
                view3d::project(corners[start], camera, rect),
                view3d::project(corners[end], camera, rect),
            ) {
                painter.line_segment([a, b], stroke);
            }
        }
        if app.document.selection().contains(&entity.id)
            && let Some(center) = view3d::project(current.translation, camera, rect)
        {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                body_label(body),
                FontId::proportional(11.0),
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunar_scenes::SceneEntity;

    fn entity(component: Component) -> SceneEntity {
        let mut entity = SceneEntity::new(1);
        entity.components.push(component);
        entity
    }

    #[test]
    fn bodies_have_distinct_stable_colors_and_labels() {
        let bodies = [BodyType::Dynamic, BodyType::Fixed, BodyType::Sensor];
        let colors: Vec<Color32> = bodies.iter().map(|body| body_color(*body)).collect();
        let labels: Vec<&str> = bodies.iter().map(|body| body_label(*body)).collect();
        assert_eq!(labels, ["Dinámico", "Fijo", "Sensor"]);
        assert_eq!(colors.len(), 3);
        assert!(colors.iter().all(|color| color.a() == 255));
        for (index, color) in colors.iter().enumerate() {
            assert!(!colors[..index].contains(color));
        }
    }

    #[test]
    fn shapes_expose_their_world_space_halves() {
        assert_eq!(half2(Shape2D::Ball { radius: 0.5 }), [0.5, 0.5]);
        assert_eq!(
            half2(Shape2D::Cuboid {
                half_extents: [1.0, 2.0]
            }),
            [1.0, 2.0]
        );
        assert_eq!(half3(Shape3D::Ball { radius: 0.25 }), [0.25; 3]);
        assert_eq!(
            half3(Shape3D::Capsule {
                half_height: 1.0,
                radius: 0.5
            }),
            [0.5, 1.5, 0.5]
        );
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        assert!(valid_half(&[0.5, 1.0, 2.0]));
        assert!(!valid_half(&[]));
        assert!(!valid_half(&[0.0]));
        assert!(!valid_half(&[-1.0]));
        assert!(!valid_half(&[f32::NAN]));
        assert!(!valid_half(&[f32::INFINITY]));
    }

    #[test]
    fn the_first_collider_of_each_dimension_is_found() {
        let both = entity(Component::Collider2D {
            shape: Shape2D::Ball { radius: 0.5 },
            body: BodyType::Dynamic,
        });
        assert_eq!(
            collider2(&both),
            Some((Shape2D::Ball { radius: 0.5 }, BodyType::Dynamic))
        );
        assert!(collider3(&both).is_none());

        let three = entity(Component::Collider3D {
            shape: Shape3D::Cuboid {
                half_extents: [0.5; 3],
            },
            body: BodyType::Sensor,
        });
        assert!(collider2(&three).is_none());
        assert!(collider3(&three).is_some());
    }
}
