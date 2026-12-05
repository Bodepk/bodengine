//! Alineación y distribución de la selección (E104, ADR-117).
//!
//! Son operaciones puras sobre traslaciones locales: la GUI decide el eje y el
//! modo, y `commands` convierte el resultado en un único `SetTransforms`.

use lunar_scenes::Transform;

use crate::helpers::snap_to_grid;

/// Eje del mundo sobre el que se alinea o distribuye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    /// Orden estable de la interfaz.
    pub(crate) const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

/// Borde o centro usado para alinear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlignMode {
    Min,
    Center,
    Max,
}

impl AlignMode {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Min => "mínimo",
            Self::Center => "centro",
            Self::Max => "máximo",
        }
    }
}

/// Alinea todas las traslaciones al mínimo, centro o máximo del eje. Con
/// `snap`, la coordenada destino se cuantiza al paso de 0.25 de ADR-041.
#[must_use]
pub(crate) fn align(
    originals: &[(u64, Transform)],
    axis: Axis,
    mode: AlignMode,
    snap: bool,
) -> Vec<(u64, Transform)> {
    let index = axis.index();
    let Some(first) = originals.first() else {
        return Vec::new();
    };
    let mut min = first.1.translation[index];
    let mut max = min;
    for (_, transform) in originals.iter().skip(1) {
        let value = transform.translation[index];
        if value < min {
            min = value;
        }
        if value > max {
            max = value;
        }
    }
    let target = match mode {
        AlignMode::Min => min,
        AlignMode::Center => (min + max) * 0.5,
        AlignMode::Max => max,
    };
    if !target.is_finite() {
        return originals.to_vec();
    }
    let target = if snap { snap_to_grid(target) } else { target };
    originals
        .iter()
        .map(|(id, transform)| {
            let mut next = *transform;
            next.translation[index] = target;
            (*id, next)
        })
        .collect()
}

/// Reparte linealmente las posiciones intermedias entre el mínimo y el máximo
/// del eje, conservando los dos extremos. Con `snap`, solo se cuantizan las
/// posiciones intermedias. Menos de tres entidades no cambia nada.
#[must_use]
pub(crate) fn distribute(
    originals: &[(u64, Transform)],
    axis: Axis,
    snap: bool,
) -> Vec<(u64, Transform)> {
    if originals.len() < 3 {
        return originals.to_vec();
    }
    let index = axis.index();
    let mut order: Vec<usize> = (0..originals.len()).collect();
    order.sort_by(|&left, &right| {
        originals[left].1.translation[index]
            .total_cmp(&originals[right].1.translation[index])
            .then_with(|| originals[left].0.cmp(&originals[right].0))
    });
    let min = originals[order[0]].1.translation[index];
    let max = originals[order[originals.len() - 1]].1.translation[index];
    let span = max - min;
    if !span.is_finite() || span <= f32::EPSILON {
        return originals.to_vec();
    }
    let step = span / (originals.len() - 1) as f32;
    let mut result = originals.to_vec();
    for rank in 1..originals.len() - 1 {
        let target = min + step * rank as f32;
        let target = if snap { snap_to_grid(target) } else { target };
        result[order[rank]].1.translation[index] = target;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(id: u64, translation: [f32; 3]) -> (u64, Transform) {
        (
            id,
            Transform {
                translation,
                rotation: [0.0, 0.0, 0.25, 0.968_245_75],
                scale: [2.0, 3.0, 4.0],
            },
        )
    }

    fn positions(transforms: &[(u64, Transform)], axis: Axis) -> Vec<f32> {
        transforms
            .iter()
            .map(|(_, transform)| transform.translation[axis.index()])
            .collect()
    }

    #[test]
    fn align_uses_the_three_extremes_of_each_axis() {
        let originals = vec![
            entity(1, [1.0, 9.0, -4.0]),
            entity(2, [3.0, 2.0, 8.0]),
            entity(3, [8.0, 5.0, 1.0]),
        ];
        assert_eq!(
            positions(&align(&originals, Axis::X, AlignMode::Min, false), Axis::X),
            [1.0, 1.0, 1.0]
        );
        assert_eq!(
            positions(
                &align(&originals, Axis::Y, AlignMode::Center, false),
                Axis::Y
            ),
            [5.5, 5.5, 5.5]
        );
        assert_eq!(
            positions(&align(&originals, Axis::Z, AlignMode::Max, false), Axis::Z),
            [8.0, 8.0, 8.0]
        );
    }

    #[test]
    fn align_keeps_rotation_scale_and_the_other_axes() {
        let originals = vec![entity(1, [1.0, 2.0, 3.0]), entity(2, [7.0, 8.0, 9.0])];
        let aligned = align(&originals, Axis::X, AlignMode::Center, false);
        assert_eq!(aligned[0].1.translation, [4.0, 2.0, 3.0]);
        assert_eq!(aligned[1].1.translation, [4.0, 8.0, 9.0]);
        for (next, original) in aligned.iter().zip(&originals) {
            assert_eq!(next.1.rotation, original.1.rotation);
            assert_eq!(next.1.scale, original.1.scale);
        }
    }

    #[test]
    fn align_snaps_the_target_to_the_existing_grid() {
        let originals = vec![entity(1, [0.1, 0.0, 0.0]), entity(2, [1.0, 0.0, 0.0])];
        let aligned = align(&originals, Axis::X, AlignMode::Center, true);
        assert_eq!(positions(&aligned, Axis::X), [0.5, 0.5]);
    }

    #[test]
    fn distribute_repartitions_the_interior_and_keeps_the_extremes() {
        let originals = vec![
            entity(1, [10.0, 0.0, 0.0]),
            entity(2, [0.0, 0.0, 0.0]),
            entity(3, [5.0, 0.0, 0.0]),
            entity(4, [20.0, 0.0, 0.0]),
        ];
        let distributed = distribute(&originals, Axis::X, false);
        let values = positions(&distributed, Axis::X);
        assert_eq!(values[1], 0.0);
        assert_eq!(values[3], 20.0);
        assert!((values[2] - 20.0 / 3.0).abs() < 1e-5);
        assert!((values[0] - 40.0 / 3.0).abs() < 1e-5);
    }

    #[test]
    fn distribute_snaps_only_the_interior_positions() {
        let originals = vec![
            entity(1, [0.0, 0.0, 0.0]),
            entity(2, [0.1, 0.0, 0.0]),
            entity(3, [1.1, 0.0, 0.0]),
        ];
        let distributed = distribute(&originals, Axis::X, true);
        assert_eq!(positions(&distributed, Axis::X), [0.0, 0.5, 1.1]);
    }

    #[test]
    fn distribute_without_span_or_with_few_entities_is_a_no_op() {
        let equal = vec![
            entity(1, [4.0, 0.0, 0.0]),
            entity(2, [4.0, 0.0, 0.0]),
            entity(3, [4.0, 0.0, 0.0]),
        ];
        assert_eq!(distribute(&equal, Axis::X, false), equal);
        let two = vec![entity(1, [1.0, 0.0, 0.0]), entity(2, [3.0, 0.0, 0.0])];
        assert_eq!(distribute(&two, Axis::X, false), two);
    }

    #[test]
    fn distribute_preserves_input_order() {
        let originals = vec![
            entity(4, [8.0, 0.0, 0.0]),
            entity(2, [0.0, 0.0, 0.0]),
            entity(1, [4.0, 0.0, 0.0]),
            entity(3, [2.0, 0.0, 0.0]),
        ];
        let distributed = distribute(&originals, Axis::X, false);
        let values = positions(&distributed, Axis::X);
        assert_eq!([values[0], values[1]], [8.0, 0.0]);
        assert!((values[2] - 16.0 / 3.0).abs() < 1e-5);
        assert!((values[3] - 8.0 / 3.0).abs() < 1e-5);
    }
}
