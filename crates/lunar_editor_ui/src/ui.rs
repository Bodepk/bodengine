//! Editor de UI del juego como datos editor-owned (E56, ADR-064).
//!
//! El documento vive en `ui.map.txt` junto a la escena. No hay componentes de
//! UI en el esquema v2 ni consumo en runtime: es una superficie de edición con
//! GUID opacos para los widgets y GUID de assets para las imágenes.

use std::collections::BTreeMap;
use std::collections::HashSet;
use std::path::Path;

use egui::{
    Align2, Color32, ComboBox, FontId, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke,
    TextEdit, Ui, Vec2,
};

use crate::align::AlignMode;
use crate::app::EditorApp;
use crate::guids::GuidIndex;
use crate::helpers::snap_to_grid;
use crate::validation::{Issue, IssueCategory};

/// Nombre del fichero lateral de la UI del juego.
pub(crate) const MAP_FILE: &str = "ui.map.txt";
/// Lienzo lógico usado cuando el fichero no existe o no es válido.
pub(crate) const DEFAULT_CANVAS: [f32; 2] = [1280.0, 720.0];

/// Tipo de elemento editable. Todos son descriptores del editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiKind {
    Panel,
    Text,
    Button,
    Image,
}

impl UiKind {
    pub(crate) const ALL: [Self; 4] = [Self::Panel, Self::Text, Self::Button, Self::Image];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Panel => "Panel",
            Self::Text => "Texto",
            Self::Button => "Botón",
            Self::Image => "Imagen",
        }
    }

    fn token(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Text => "text",
            Self::Button => "button",
            Self::Image => "image",
        }
    }

    fn from_token(token: &str) -> Option<Self> {
        match token {
            "panel" => Some(Self::Panel),
            "text" => Some(Self::Text),
            "button" => Some(Self::Button),
            "image" => Some(Self::Image),
            _ => None,
        }
    }
}

/// Coordenada de UI sobre la que se alinea o distribuye la selección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiAxis {
    X,
    Y,
}

impl UiAxis {
    pub(crate) const ALL: [Self; 2] = [Self::X, Self::Y];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
        }
    }

    fn value(self, widget: &UiWidget) -> f32 {
        match self {
            Self::X => widget.x,
            Self::Y => widget.y,
        }
    }

    fn set(self, widget: &mut UiWidget, value: f32) {
        match self {
            Self::X => widget.x = value,
            Self::Y => widget.y = value,
        }
    }
}

/// Esquina que se arrastra para redimensionar un widget en el lienzo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Gesto activo sobre la vista previa del editor de UI. No se persiste.
#[derive(Debug, Clone, Default)]
pub(crate) enum UiDrag {
    #[default]
    None,
    Move {
        start: Pos2,
        originals: Vec<(String, UiWidget)>,
    },
    Resize {
        guid: String,
        handle: UiHandle,
        original: UiWidget,
    },
    Select {
        start: Pos2,
        current: Pos2,
        additive: bool,
        base: Vec<String>,
    },
}

/// Punto de referencia para `x` e `y` dentro del lienzo lógico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiAnchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

impl UiAnchor {
    pub(crate) const ALL: [Self; 5] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
        Self::Center,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Superior izq.",
            Self::TopRight => "Superior der.",
            Self::BottomLeft => "Inferior izq.",
            Self::BottomRight => "Inferior der.",
            Self::Center => "Centro",
        }
    }

    fn token(self) -> &'static str {
        match self {
            Self::TopLeft => "tl",
            Self::TopRight => "tr",
            Self::BottomLeft => "bl",
            Self::BottomRight => "br",
            Self::Center => "c",
        }
    }

    fn from_token(token: &str) -> Option<Self> {
        match token {
            "tl" => Some(Self::TopLeft),
            "tr" => Some(Self::TopRight),
            "bl" => Some(Self::BottomLeft),
            "br" => Some(Self::BottomRight),
            "c" => Some(Self::Center),
            _ => None,
        }
    }
}

/// Un widget del documento de UI.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UiWidget {
    pub(crate) guid: String,
    pub(crate) kind: UiKind,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) anchor: UiAnchor,
    pub(crate) text: String,
    pub(crate) color: [f32; 3],
    pub(crate) asset_guid: Option<String>,
    pub(crate) z: i32,
    /// Claves escritas por versiones futuras que se conservan sin interpretar.
    pub(crate) extra: BTreeMap<String, String>,
}

impl UiWidget {
    fn new(guid: String, kind: UiKind) -> Self {
        Self {
            guid,
            kind,
            x: 64.0,
            y: 64.0,
            w: 240.0,
            h: 80.0,
            anchor: UiAnchor::TopLeft,
            text: match kind {
                UiKind::Panel => String::new(),
                other => other.label().to_owned(),
            },
            color: [0.78, 0.84, 0.92],
            asset_guid: None,
            z: 0,
            extra: BTreeMap::new(),
        }
    }
}

/// Documento de UI persistido fuera de la escena.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UiDocument {
    pub(crate) canvas: [f32; 2],
    pub(crate) widgets: Vec<UiWidget>,
    /// Avisos de líneas omitidas al decodificar; no se escriben en el fichero.
    pub(crate) warnings: Vec<String>,
}

impl Default for UiDocument {
    fn default() -> Self {
        Self {
            canvas: DEFAULT_CANVAS,
            widgets: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

impl UiDocument {
    /// Orden canónico: por `z` y, si empatan, por GUID.
    pub(crate) fn sort(&mut self) {
        self.widgets
            .sort_by(|a, b| a.z.cmp(&b.z).then_with(|| a.guid.cmp(&b.guid)));
    }

    /// Codifica el documento con un orden estable, sin `NaN` ni líneas muertas.
    #[must_use]
    pub(crate) fn encode(&self) -> String {
        let mut text = format!(
            "canvas={}x{}\n",
            finite_number(self.canvas[0]),
            finite_number(self.canvas[1])
        );
        for widget in &self.widgets {
            text.push_str(&format!(
                "{}={};x={};y={};w={};h={};anchor={};text={};color={};asset_guid={};z={}",
                widget.guid,
                widget.kind.token(),
                finite_number(widget.x),
                finite_number(widget.y),
                finite_number(widget.w),
                finite_number(widget.h),
                widget.anchor.token(),
                escape(&widget.text),
                color_text(widget.color),
                widget.asset_guid.as_deref().unwrap_or_default(),
                widget.z,
            ));
            for (key, value) in &widget.extra {
                text.push_str(&format!(";{}={}", escape(key), escape(value)));
            }
            text.push('\n');
        }
        text
    }

    /// Decodifica tolerantly: las líneas inválidas se omiten y se reportan.
    #[must_use]
    pub(crate) fn decode(text: &str) -> Self {
        let mut document = Self::default();
        let mut warnings = Vec::new();
        let mut guids = HashSet::new();

        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line_number = index + 1;
            let Some((key, value)) = line.split_once('=') else {
                warnings.push(format!("{MAP_FILE}:{line_number}: línea sin '='; se omite"));
                continue;
            };
            if key.trim() == "canvas" {
                match parse_canvas(value.trim()) {
                    Some(canvas) => document.canvas = canvas,
                    None => warnings.push(format!(
                        "{MAP_FILE}:{line_number}: lienzo inválido; se mantiene el default"
                    )),
                }
                continue;
            }

            let guid = key.trim();
            if !is_guid(guid) {
                warnings.push(format!(
                    "{MAP_FILE}:{line_number}: GUID de widget inválido; se omite la línea"
                ));
                continue;
            }
            let mut fields = value.split(';');
            let Some(kind) = fields
                .next()
                .and_then(|token| UiKind::from_token(token.trim()))
            else {
                warnings.push(format!(
                    "{MAP_FILE}:{line_number}: tipo de widget desconocido; se omite la línea"
                ));
                continue;
            };
            let mut widget = UiWidget::new(guid.to_owned(), kind);
            let mut valid = true;
            for field in fields {
                let Some((name, raw_value)) = field.split_once('=') else {
                    warnings.push(format!(
                        "{MAP_FILE}:{line_number}: campo '{field}' inválido; se omite la línea"
                    ));
                    valid = false;
                    continue;
                };
                let name = name.trim();
                let value = unescape(raw_value);
                match name {
                    "x" => {
                        if let Some(number) = finite(value.trim()) {
                            widget.x = number;
                        } else {
                            valid = false;
                        }
                    }
                    "y" => {
                        if let Some(number) = finite(value.trim()) {
                            widget.y = number;
                        } else {
                            valid = false;
                        }
                    }
                    "w" => match finite(value.trim()) {
                        Some(number) if number > 0.0 => widget.w = number,
                        _ => valid = false,
                    },
                    "h" => match finite(value.trim()) {
                        Some(number) if number > 0.0 => widget.h = number,
                        _ => valid = false,
                    },
                    "anchor" => match UiAnchor::from_token(value.trim()) {
                        Some(anchor) => widget.anchor = anchor,
                        None => valid = false,
                    },
                    "text" => widget.text = value,
                    "color" => match parse_color(&value) {
                        Some(color) => widget.color = color,
                        None => valid = false,
                    },
                    "asset_guid" => {
                        let value = value.trim();
                        if value.is_empty() {
                            widget.asset_guid = None;
                        } else if is_guid(value) {
                            widget.asset_guid = Some(value.to_owned());
                        } else {
                            valid = false;
                        }
                    }
                    "z" => match value.trim().parse::<i32>() {
                        Ok(z) => widget.z = z,
                        Err(_) => valid = false,
                    },
                    "guid" | "kind" => {}
                    _ => {
                        widget.extra.insert(unescape(name), value);
                    }
                }
            }
            if !valid {
                warnings.push(format!(
                    "{MAP_FILE}:{line_number}: campo inválido en widget {guid}; se omite la línea"
                ));
                continue;
            }
            if !guids.insert(guid.to_owned()) {
                warnings.push(format!(
                    "{MAP_FILE}:{line_number}: GUID duplicado {guid}; se omite la línea"
                ));
                continue;
            }
            document.widgets.push(widget);
        }

        document.sort();
        document.warnings = warnings;
        document
    }

    /// GUID opaco nuevo, sin colisionar con los widgets ya presentes.
    #[must_use]
    pub(crate) fn fresh_guid(&self) -> String {
        let mut seed = crate::guids::fresh_seed();
        loop {
            let guid = crate::guids::generate_guid(seed);
            if !self.widgets.iter().any(|widget| widget.guid == guid) {
                return guid;
            }
            seed = seed.wrapping_add(1);
        }
    }

    /// Añade un widget y lo deja encima de los demás.
    pub(crate) fn add(&mut self, kind: UiKind) -> usize {
        let guid = self.fresh_guid();
        let z = self
            .widgets
            .iter()
            .map(|widget| widget.z)
            .max()
            .unwrap_or(-1)
            + 1;
        let mut widget = UiWidget::new(guid, kind);
        widget.z = z;
        self.widgets.push(widget);
        self.sort();
        self.widgets
            .iter()
            .position(|widget| widget.z == z && widget.kind == kind)
            .unwrap_or(self.widgets.len().saturating_sub(1))
    }

    /// Duplica un widget con GUID nuevo y un pequeño desplazamiento.
    pub(crate) fn duplicate(&mut self, index: usize) -> Option<usize> {
        let mut widget = self.widgets.get(index)?.clone();
        widget.guid = self.fresh_guid();
        widget.x += 16.0;
        widget.y += 16.0;
        widget.z = self.widgets.iter().map(|item| item.z).max().unwrap_or(-1) + 1;
        self.widgets.insert(index + 1, widget.clone());
        self.sort();
        self.widgets
            .iter()
            .position(|item| item.guid == widget.guid)
    }

    /// Sube o baja un widget en el orden de dibujo, renumerando `z`.
    pub(crate) fn move_widget(&mut self, index: usize, delta: isize) -> bool {
        let target = index as isize + delta;
        if target < 0 || target as usize >= self.widgets.len() {
            return false;
        }
        self.widgets.swap(index, target as usize);
        for (position, widget) in self.widgets.iter_mut().enumerate() {
            widget.z = position as i32;
        }
        true
    }

    pub(crate) fn position(&self, guid: &str) -> Option<usize> {
        self.widgets.iter().position(|widget| widget.guid == guid)
    }

    /// Duplica todos los widgets seleccionados y devuelve los GUID nuevos.
    pub(crate) fn duplicate_selected(&mut self, selection: &[String]) -> Vec<String> {
        let mut copies = Vec::new();
        for guid in selection {
            if let Some(index) = self.position(guid)
                && let Some(index) = self.duplicate(index)
            {
                copies.push(self.widgets[index].guid.clone());
            }
        }
        copies
    }

    /// Borra los widgets seleccionados y renumera `z`. Devuelve cuántos quitó.
    pub(crate) fn delete_selected(&mut self, selection: &[String]) -> usize {
        let selected: HashSet<&str> = selection.iter().map(String::as_str).collect();
        let before = self.widgets.len();
        self.widgets
            .retain(|widget| !selected.contains(widget.guid.as_str()));
        for (position, widget) in self.widgets.iter_mut().enumerate() {
            widget.z = position as i32;
        }
        before - self.widgets.len()
    }

    /// Alinea las coordenadas `x` o `y` de los widgets seleccionados. Devuelve
    /// `false` si hay menos de dos, si el destino no es finito o si no cambió
    /// nada.
    pub(crate) fn align_selection(
        &mut self,
        selection: &[String],
        axis: UiAxis,
        mode: AlignMode,
        snap: bool,
    ) -> bool {
        let selected: HashSet<&str> = selection.iter().map(String::as_str).collect();
        let positions: Vec<(usize, f32)> = self
            .widgets
            .iter()
            .enumerate()
            .filter(|(_, widget)| selected.contains(widget.guid.as_str()))
            .map(|(index, widget)| (index, axis.value(widget)))
            .collect();
        if positions.len() < 2 {
            return false;
        }
        let mut min = positions[0].1;
        let mut max = min;
        for (_, value) in positions.iter().skip(1) {
            min = min.min(*value);
            max = max.max(*value);
        }
        if !min.is_finite() || !max.is_finite() {
            return false;
        }
        let mut target = match mode {
            AlignMode::Min => min,
            AlignMode::Center => (min + max) * 0.5,
            AlignMode::Max => max,
        };
        if !target.is_finite() {
            return false;
        }
        if snap {
            target = snap_to_grid(target);
        }
        let mut changed = false;
        for (index, value) in positions {
            if value != target {
                axis.set(&mut self.widgets[index], target);
                changed = true;
            }
        }
        changed
    }

    /// Reparte linealmente las coordenadas de los widgets seleccionados,
    /// conservando los extremos. Devuelve `false` si hay menos de tres, si el
    /// intervalo no es finito o si no cambió nada.
    pub(crate) fn distribute_selection(
        &mut self,
        selection: &[String],
        axis: UiAxis,
        snap: bool,
    ) -> bool {
        let selected: HashSet<&str> = selection.iter().map(String::as_str).collect();
        let mut positions: Vec<(usize, f32)> = self
            .widgets
            .iter()
            .enumerate()
            .filter(|(_, widget)| selected.contains(widget.guid.as_str()))
            .map(|(index, widget)| (index, axis.value(widget)))
            .collect();
        if positions.len() < 3 {
            return false;
        }
        positions.sort_by(|left, right| {
            left.1
                .total_cmp(&right.1)
                .then_with(|| self.widgets[left.0].guid.cmp(&self.widgets[right.0].guid))
        });
        let min = positions[0].1;
        let max = positions[positions.len() - 1].1;
        let span = max - min;
        if !span.is_finite() || span <= f32::EPSILON {
            return false;
        }
        let step = span / (positions.len() - 1) as f32;
        let mut changed = false;
        for (rank, &(index, value)) in positions
            .iter()
            .enumerate()
            .take(positions.len() - 1)
            .skip(1)
        {
            let mut target = min + step * rank as f32;
            if snap {
                target = snap_to_grid(target);
            }
            if value != target {
                axis.set(&mut self.widgets[index], target);
                changed = true;
            }
        }
        changed
    }

    /// Problemas estructurales que alimentan la validación de ADR-062.
    #[must_use]
    pub(crate) fn issues(&self, guids: &GuidIndex) -> Vec<Issue> {
        let mut issues = Vec::new();
        for warning in &self.warnings {
            issues.push(Issue::warn(IssueCategory::Ui, None, warning.clone()));
        }
        let mut seen = HashSet::new();
        for widget in &self.widgets {
            if !seen.insert(widget.guid.as_str()) {
                issues.push(Issue::error(
                    IssueCategory::Ui,
                    None,
                    format!("ui.map.txt: GUID de widget duplicado {}", widget.guid),
                ));
            }
            for (name, value) in [("ancho", widget.w), ("alto", widget.h)] {
                if !value.is_finite() || value <= 0.0 {
                    issues.push(Issue::error(
                        IssueCategory::Ui,
                        None,
                        format!("ui.map.txt: {name} no válido en widget {}", widget.guid),
                    ));
                }
            }
            for (name, value) in [
                ("x", widget.x),
                ("y", widget.y),
                ("color", widget.color[0]),
                ("color", widget.color[1]),
                ("color", widget.color[2]),
            ] {
                if !value.is_finite() || (name == "color" && !(0.0..=1.0).contains(&value)) {
                    issues.push(Issue::error(
                        IssueCategory::Ui,
                        None,
                        format!("ui.map.txt: {name} no válido en widget {}", widget.guid),
                    ));
                }
            }
            if let Some(asset) = &widget.asset_guid
                && !guids.is_empty()
                && !guids.has_guid(asset)
            {
                issues.push(Issue::warn(
                    IssueCategory::Ui,
                    None,
                    format!("ui.map.txt: GUID de asset roto {asset}"),
                ));
            }
        }
        issues
    }
}

fn finite_number(value: f32) -> String {
    if value.is_finite() {
        format!("{value}")
    } else {
        "0".to_owned()
    }
}

fn color_text(color: [f32; 3]) -> String {
    color
        .iter()
        .map(|value| format!("{:.4}", value.clamp(0.0, 1.0)))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_color(text: &str) -> Option<[f32; 3]> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut color = [0.0; 3];
    for (slot, part) in color.iter_mut().zip(parts) {
        let value = part.trim().parse::<f32>().ok()?;
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return None;
        }
        *slot = value;
    }
    Some(color)
}

fn parse_canvas(text: &str) -> Option<[f32; 2]> {
    let (width, height) = text.split_once('x')?;
    let width = finite(width.trim())?;
    let height = finite(height.trim())?;
    if width > 0.0 && height > 0.0 {
        Some([width, height])
    } else {
        None
    }
}

fn finite(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
}

fn is_guid(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Escapa los caracteres que delimitan el formato sin añadir dependencias.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("%3B"),
            '=' => out.push_str("%3D"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            '%' => out.push_str("%25"),
            _ => out.push(character),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        if characters[index] == '\\' && index + 1 < characters.len() {
            out.push(characters[index + 1]);
            index += 2;
            continue;
        }
        if characters[index] == '%' && index + 2 < characters.len() {
            let token: String = characters[index + 1..index + 3].iter().collect();
            let decoded = match token.as_str() {
                "3B" => Some(';'),
                "3D" => Some('='),
                "0A" => Some('\n'),
                "0D" => Some('\r'),
                "25" => Some('%'),
                _ => None,
            };
            if let Some(character) = decoded {
                out.push(character);
                index += 3;
                continue;
            }
        }
        out.push(characters[index]);
        index += 1;
    }
    out
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn color32(color: [f32; 3]) -> Color32 {
    Color32::from_rgb(channel(color[0]), channel(color[1]), channel(color[2]))
}

fn top_left(widget: &UiWidget, canvas: [f32; 2]) -> Pos2 {
    let x = match widget.anchor {
        UiAnchor::TopLeft | UiAnchor::BottomLeft => widget.x,
        UiAnchor::TopRight | UiAnchor::BottomRight => canvas[0] - widget.w - widget.x,
        UiAnchor::Center => canvas[0] * 0.5 + widget.x - widget.w * 0.5,
    };
    let y = match widget.anchor {
        UiAnchor::TopLeft | UiAnchor::TopRight => widget.y,
        UiAnchor::BottomLeft | UiAnchor::BottomRight => canvas[1] - widget.h - widget.y,
        UiAnchor::Center => canvas[1] * 0.5 + widget.y - widget.h * 0.5,
    };
    Pos2::new(x, y)
}

const MIN_WIDGET_SIZE: f32 = 8.0;
const HANDLE_RADIUS: f32 = 4.0;
const HANDLE_HIT_RADIUS: f32 = 7.0;

#[derive(Clone, Copy)]
struct CanvasView {
    origin: Pos2,
    scale: f32,
    canvas: [f32; 2],
}

impl CanvasView {
    fn to_screen(self, point: Pos2) -> Pos2 {
        self.origin + Vec2::new(point.x * self.scale, point.y * self.scale)
    }

    fn to_logical(self, point: Pos2) -> Pos2 {
        Pos2::new(
            (point.x - self.origin.x) / self.scale,
            (point.y - self.origin.y) / self.scale,
        )
    }

    fn widget_rect(self, widget: &UiWidget) -> Rect {
        let top_left = top_left(widget, self.canvas);
        Rect::from_min_size(
            self.to_screen(top_left),
            Vec2::new(widget.w * self.scale, widget.h * self.scale),
        )
    }
}

fn handle_points(rect: Rect) -> [(UiHandle, Pos2); 4] {
    [
        (UiHandle::TopLeft, rect.left_top()),
        (UiHandle::TopRight, rect.right_top()),
        (UiHandle::BottomLeft, rect.left_bottom()),
        (UiHandle::BottomRight, rect.right_bottom()),
    ]
}

fn widget_at(document: &UiDocument, point: Pos2, view: CanvasView) -> Option<usize> {
    document
        .widgets
        .iter()
        .enumerate()
        .rev()
        .find(|(_, widget)| view.widget_rect(widget).contains(point))
        .map(|(index, _)| index)
}

fn handle_at(
    app: &EditorApp,
    document: &UiDocument,
    point: Pos2,
    view: CanvasView,
) -> Option<(String, UiHandle, UiWidget)> {
    if app.ui_selection.len() != 1 {
        return None;
    }
    let guid = app.ui_selection.last()?;
    let index = document.position(guid)?;
    let original = document.widgets[index].clone();
    let rect = view.widget_rect(&original);
    handle_points(rect)
        .into_iter()
        .find(|(_, handle)| handle.distance(point) <= HANDLE_HIT_RADIUS)
        .map(|(handle, _)| (guid.clone(), handle, original))
}

fn select_on_canvas(app: &mut EditorApp, document: &UiDocument, guid: &str, modifiers: Modifiers) {
    if modifiers.shift {
        app.ui_selection = select_range(document, &app.ui_selection, guid);
    } else if modifiers.command {
        if app.ui_selection.iter().any(|selected| selected == guid) {
            app.ui_selection.retain(|selected| selected != guid);
        } else {
            app.ui_selection.push(guid.to_owned());
        }
    } else {
        app.ui_selection = vec![guid.to_owned()];
    }
}

fn stored_from_top_left(
    widget: &UiWidget,
    canvas: [f32; 2],
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) -> (f32, f32) {
    let x = match widget.anchor {
        UiAnchor::TopLeft | UiAnchor::BottomLeft => left,
        UiAnchor::TopRight | UiAnchor::BottomRight => canvas[0] - width - left,
        UiAnchor::Center => left - canvas[0] * 0.5 + width * 0.5,
    };
    let y = match widget.anchor {
        UiAnchor::TopLeft | UiAnchor::TopRight => top,
        UiAnchor::BottomLeft | UiAnchor::BottomRight => canvas[1] - height - top,
        UiAnchor::Center => top - canvas[1] * 0.5 + height * 0.5,
    };
    (x, y)
}

fn moved_widget(original: &UiWidget, dx: f32, dy: f32, canvas: [f32; 2], snap: bool) -> UiWidget {
    let top_left = top_left(original, canvas);
    let mut left = top_left.x + dx;
    let mut top = top_left.y + dy;
    if snap {
        left = snap_to_grid(left);
        top = snap_to_grid(top);
    }
    let (x, y) = stored_from_top_left(original, canvas, left, top, original.w, original.h);
    let mut widget = original.clone();
    widget.x = x;
    widget.y = y;
    widget
}

fn resized_widget(
    original: &UiWidget,
    handle: UiHandle,
    pointer: Pos2,
    canvas: [f32; 2],
    snap: bool,
) -> UiWidget {
    let top_left = top_left(original, canvas);
    let mut left = top_left.x;
    let mut top = top_left.y;
    let mut right = left + original.w;
    let mut bottom = top + original.h;
    let snapped = |value: f32| {
        if snap { snap_to_grid(value) } else { value }
    };
    match handle {
        UiHandle::TopLeft => {
            left = snapped(pointer.x).min(right - MIN_WIDGET_SIZE);
            top = snapped(pointer.y).min(bottom - MIN_WIDGET_SIZE);
        }
        UiHandle::TopRight => {
            right = snapped(pointer.x).max(left + MIN_WIDGET_SIZE);
            top = snapped(pointer.y).min(bottom - MIN_WIDGET_SIZE);
        }
        UiHandle::BottomLeft => {
            left = snapped(pointer.x).min(right - MIN_WIDGET_SIZE);
            bottom = snapped(pointer.y).max(top + MIN_WIDGET_SIZE);
        }
        UiHandle::BottomRight => {
            right = snapped(pointer.x).max(left + MIN_WIDGET_SIZE);
            bottom = snapped(pointer.y).max(top + MIN_WIDGET_SIZE);
        }
    }
    let width = right - left;
    let height = bottom - top;
    let (x, y) = stored_from_top_left(original, canvas, left, top, width, height);
    let mut widget = original.clone();
    widget.x = x;
    widget.y = y;
    widget.w = width;
    widget.h = height;
    widget
}

/// Vista previa 2D: solo edición, sin runtime ni render del motor. Devuelve
/// `true` mientras un gesto de arrastre sigue activo y no debe confirmarse.
fn preview(ui: &mut Ui, app: &mut EditorApp, document: &mut UiDocument) -> bool {
    let height = 220.0;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(420.0), height),
        Sense::click_and_drag(),
    );
    if document.canvas[0] <= 0.0 || document.canvas[1] <= 0.0 {
        app.ui_drag = UiDrag::None;
        return false;
    }
    let scale = (rect.width() / document.canvas[0])
        .min(rect.height() / document.canvas[1])
        .max(0.01);
    let origin = rect.center()
        - Vec2::new(
            document.canvas[0] * scale * 0.5,
            document.canvas[1] * scale * 0.5,
        );
    let view = CanvasView {
        origin,
        scale,
        canvas: document.canvas,
    };
    let pointer = ui.input(|input| input.pointer.interact_pos());
    let primary_down = ui.input(|input| input.pointer.button_down(PointerButton::Primary));

    if response.drag_started()
        && primary_down
        && let Some(pointer) = pointer
    {
        if let Some((guid, handle, original)) = handle_at(app, document, pointer, view) {
            app.ui_drag = UiDrag::Resize {
                guid,
                handle,
                original,
            };
        } else if let Some(index) = widget_at(document, pointer, view) {
            let guid = document.widgets[index].guid.clone();
            if !app.ui_selection.iter().any(|selected| selected == &guid) {
                let modifiers = ui.input(|input| input.modifiers);
                select_on_canvas(app, document, &guid, modifiers);
            }
            let originals: Vec<(String, UiWidget)> = app
                .ui_selection
                .iter()
                .filter_map(|guid| {
                    document
                        .position(guid)
                        .map(|index| (guid.clone(), document.widgets[index].clone()))
                })
                .collect();
            if !originals.is_empty() {
                app.ui_drag = UiDrag::Move {
                    start: pointer,
                    originals,
                };
            }
        } else {
            let modifiers = ui.input(|input| input.modifiers);
            let additive = modifiers.shift || modifiers.command;
            app.ui_drag = UiDrag::Select {
                start: pointer,
                current: pointer,
                additive,
                base: if additive {
                    app.ui_selection.clone()
                } else {
                    Vec::new()
                },
            };
        }
    }

    match app.ui_drag.clone() {
        UiDrag::None => {}
        UiDrag::Move { start, originals } => {
            if let Some(pointer) = pointer {
                let dx = (pointer.x - start.x) / view.scale;
                let dy = (pointer.y - start.y) / view.scale;
                let canvas = document.canvas;
                for (guid, original) in &originals {
                    if let Some(index) = document.position(guid) {
                        document.widgets[index] = moved_widget(original, dx, dy, canvas, app.snap);
                    }
                }
            }
        }
        UiDrag::Resize {
            guid,
            handle,
            original,
        } => {
            if let Some(pointer) = pointer {
                let logical = view.to_logical(pointer);
                if let Some(index) = document.position(&guid) {
                    document.widgets[index] =
                        resized_widget(&original, handle, logical, document.canvas, app.snap);
                }
            }
        }
        UiDrag::Select {
            start,
            additive,
            base,
            ..
        } => {
            if let Some(pointer) = pointer {
                app.ui_drag = UiDrag::Select {
                    start,
                    current: pointer,
                    additive,
                    base,
                };
            }
        }
    }

    if ui.input(|input| input.pointer.any_released()) {
        if let UiDrag::Select {
            start,
            current,
            base,
            ..
        } = app.ui_drag.clone()
        {
            let area = Rect::from_two_pos(start, current);
            let mut selection = base;
            for widget in &document.widgets {
                if view.widget_rect(widget).intersects(area) && !selection.contains(&widget.guid) {
                    selection.push(widget.guid.clone());
                }
            }
            app.ui_selection = selection;
        }
        app.ui_drag = UiDrag::None;
    }

    if response.clicked()
        && let Some(pointer) = pointer
    {
        if let Some(index) = widget_at(document, pointer, view) {
            let guid = document.widgets[index].guid.clone();
            let modifiers = ui.input(|input| input.modifiers);
            select_on_canvas(app, document, &guid, modifiers);
        } else {
            let modifiers = ui.input(|input| input.modifiers);
            if !modifiers.shift && !modifiers.command {
                app.ui_selection.clear();
            }
        }
    }

    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 22, 30));
    for widget in &document.widgets {
        let bounds = view.widget_rect(widget);
        let fill = Color32::from_rgba_unmultiplied(
            channel(widget.color[0]),
            channel(widget.color[1]),
            channel(widget.color[2]),
            90,
        );
        painter.rect_filled(bounds, 2.0, fill);
        let selected = app.ui_selection.iter().any(|guid| guid == &widget.guid);
        let (width, stroke_color) = if selected {
            (2.0, Color32::from_rgb(255, 214, 90))
        } else {
            (1.0, color32(widget.color))
        };
        painter.rect_stroke(
            bounds,
            2.0,
            Stroke::new(width, stroke_color),
            egui::StrokeKind::Outside,
        );
        let label = match widget.kind {
            UiKind::Image => widget.asset_guid.as_deref().unwrap_or("Imagen sin GUID"),
            _ => widget.text.as_str(),
        };
        painter.text(
            bounds.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional((11.0 * scale).clamp(8.0, 14.0)),
            Color32::from_rgb(245, 247, 250),
        );
    }
    if app.ui_selection.len() == 1
        && let Some(index) = selected_widget(document, app.ui_selection.last().map(String::as_str))
    {
        for (_, corner) in handle_points(view.widget_rect(&document.widgets[index])) {
            painter.rect_filled(
                Rect::from_center_size(corner, Vec2::splat(HANDLE_RADIUS * 2.0)),
                1.0,
                Color32::from_rgb(255, 214, 90),
            );
        }
    }
    if let UiDrag::Select { start, current, .. } = app.ui_drag {
        let area = Rect::from_two_pos(start, current);
        painter.rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(90, 150, 255, 30));
        painter.rect_stroke(
            area,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(90, 150, 255)),
            egui::StrokeKind::Inside,
        );
    }
    !matches!(app.ui_drag, UiDrag::None)
}

/// Ventana del editor de UI. Cada frame compara el documento y hace un único
/// `commit` cuando hay cambios, de modo que todos los campos comparten undo.
pub(crate) fn ui_editor_ui(app: &mut EditorApp, ui: &mut Ui) {
    let mut next = app.ui_document.clone();
    ui.horizontal(|ui| {
        for kind in UiKind::ALL {
            if ui.button(format!("+ {}", kind.label())).clicked() {
                let index = next.add(kind);
                app.ui_selection = next
                    .widgets
                    .get(index)
                    .map(|widget| vec![widget.guid.clone()])
                    .unwrap_or_default();
            }
        }
    });
    ui.horizontal(|ui| {
        let primary = selected_widget(&next, app.ui_selection.last().map(String::as_str));
        let has_selection = !app.ui_selection.is_empty();
        let single = app.ui_selection.len() == 1;
        if ui
            .add_enabled(has_selection, egui::Button::new("Duplicar"))
            .clicked()
        {
            let copies = next.duplicate_selected(&app.ui_selection);
            if !copies.is_empty() {
                app.ui_selection = copies;
            }
        }
        if ui.add_enabled(single, egui::Button::new("Subir")).clicked()
            && let Some(index) = primary
        {
            next.move_widget(index, -1);
        }
        if ui.add_enabled(single, egui::Button::new("Bajar")).clicked()
            && let Some(index) = primary
        {
            next.move_widget(index, 1);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Borrar"))
            .clicked()
        {
            next.delete_selected(&app.ui_selection);
            app.ui_selection.clear();
        }
    });
    ui.horizontal(|ui| {
        let can_align = app.ui_selection.len() >= 2;
        for axis in UiAxis::ALL {
            ui.label(format!("Alinear {}", axis.label()));
            for mode in [AlignMode::Min, AlignMode::Center, AlignMode::Max] {
                if ui
                    .add_enabled(can_align, egui::Button::new(mode.label()))
                    .on_hover_text("Alinea las coordenadas almacenadas; respeta el snap activo")
                    .clicked()
                {
                    next.align_selection(&app.ui_selection, axis, mode, app.snap);
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let can_distribute = app.ui_selection.len() >= 3;
        for axis in UiAxis::ALL {
            if ui
                .add_enabled(
                    can_distribute,
                    egui::Button::new(format!("Distribuir {}", axis.label())),
                )
                .on_hover_text("Reparte las coordenadas intermedias; respeta el snap activo")
                .clicked()
            {
                next.distribute_selection(&app.ui_selection, axis, app.snap);
            }
        }
    });
    ui.separator();

    ui.horizontal(|ui| {
        egui::ScrollArea::vertical()
            .max_height(190.0)
            .show(ui, |ui| {
                for widget in &next.widgets {
                    let label = format!(
                        "{} · {} ({})",
                        widget.kind.label(),
                        if widget.text.is_empty() {
                            widget.guid[..8].to_owned()
                        } else {
                            widget.text.chars().take(18).collect()
                        },
                        widget.z
                    );
                    let selected = app.ui_selection.iter().any(|guid| guid == &widget.guid);
                    if ui.selectable_label(selected, label).clicked() {
                        let modifiers = ui.input(|input| input.modifiers);
                        if modifiers.shift {
                            app.ui_selection = select_range(&next, &app.ui_selection, &widget.guid);
                        } else if modifiers.command {
                            if selected {
                                app.ui_selection.retain(|guid| guid != &widget.guid);
                            } else {
                                app.ui_selection.push(widget.guid.clone());
                            }
                        } else {
                            app.ui_selection = vec![widget.guid.clone()];
                        }
                    }
                }
            });
        ui.vertical(|ui| {
            widget_fields(ui, &mut next, app.ui_selection.last().map(String::as_str));
        });
    });
    ui.separator();
    ui.colored_label(
        Color32::from_gray(150),
        "Vista previa en el editor; arrastra para mover y usa las esquinas para redimensionar sin enviarla al juego",
    );
    let gesture_active = preview(ui, app, &mut next);
    if next != app.ui_document && !gesture_active {
        app.commit_ui(next);
    }
}

fn selected_widget(document: &UiDocument, guid: Option<&str>) -> Option<usize> {
    guid.and_then(|guid| document.position(guid))
}

fn select_range(document: &UiDocument, selection: &[String], guid: &str) -> Vec<String> {
    let Some(clicked) = document.position(guid) else {
        return vec![guid.to_owned()];
    };
    let Some(anchor) = selection
        .last()
        .and_then(|anchor| document.position(anchor))
    else {
        return vec![guid.to_owned()];
    };
    let (start, end) = if anchor <= clicked {
        (anchor, clicked)
    } else {
        (clicked, anchor)
    };
    document.widgets[start..=end]
        .iter()
        .map(|widget| widget.guid.clone())
        .collect()
}

fn widget_fields(ui: &mut Ui, document: &mut UiDocument, guid: Option<&str>) {
    let Some(index) = selected_widget(document, guid) else {
        ui.label("Selecciona un widget para editarlo");
        return;
    };
    let widget = &mut document.widgets[index];
    ui.horizontal(|ui| {
        ui.label("Tipo");
        ComboBox::from_id_salt("ui_kind")
            .selected_text(widget.kind.label())
            .show_ui(ui, |ui| {
                for kind in UiKind::ALL {
                    if ui
                        .selectable_label(widget.kind == kind, kind.label())
                        .clicked()
                    {
                        widget.kind = kind;
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Posición");
        ui.add(
            egui::DragValue::new(&mut widget.x)
                .speed(1.0)
                .range(-10000.0..=10000.0),
        );
        ui.add(
            egui::DragValue::new(&mut widget.y)
                .speed(1.0)
                .range(-10000.0..=10000.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Tamaño");
        ui.add(
            egui::DragValue::new(&mut widget.w)
                .speed(1.0)
                .range(1.0..=10000.0),
        );
        ui.add(
            egui::DragValue::new(&mut widget.h)
                .speed(1.0)
                .range(1.0..=10000.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Ancla");
        ComboBox::from_id_salt("ui_anchor")
            .selected_text(widget.anchor.label())
            .show_ui(ui, |ui| {
                for anchor in UiAnchor::ALL {
                    if ui
                        .selectable_label(widget.anchor == anchor, anchor.label())
                        .clicked()
                    {
                        widget.anchor = anchor;
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Texto");
        ui.add(
            TextEdit::singleline(&mut widget.text)
                .desired_width(150.0)
                .hint_text("Etiqueta"),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Color");
        let mut rgba = [widget.color[0], widget.color[1], widget.color[2], 1.0];
        if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
            widget.color = [rgba[0], rgba[1], rgba[2]];
        }
    });
    ui.horizontal(|ui| {
        ui.label("Asset GUID");
        let mut asset = widget.asset_guid.clone().unwrap_or_default();
        if ui
            .add(
                TextEdit::singleline(&mut asset)
                    .desired_width(150.0)
                    .hint_text("Opcional"),
            )
            .changed()
        {
            widget.asset_guid = if asset.trim().is_empty() {
                None
            } else {
                Some(asset.trim().to_owned())
            };
        }
    });
    ui.horizontal(|ui| {
        ui.label("Orden");
        ui.add(egui::DragValue::new(&mut widget.z).speed(1));
    });
}

/// Lee el sidecar de UI y calcula su huella (E81, ADR-093).
#[must_use]
pub(crate) fn load_sidecar(path: &Path) -> (UiDocument, u64) {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    (
        UiDocument::decode(&text),
        crate::import_options::stamp(path),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_sidecar_decodes_ui_and_stamp() {
        let path = std::env::temp_dir().join(format!("lunar_e81_ui_{}.txt", std::process::id()));
        let document = UiDocument {
            canvas: [900.0, 600.0],
            ..UiDocument::default()
        };
        std::fs::write(&path, document.encode()).expect("sidecar");
        let (decoded, stamp) = load_sidecar(&path);
        assert_eq!(decoded, document);
        assert!(stamp > 0);
        let _ = std::fs::remove_file(&path);
    }

    fn guid(seed: u64) -> String {
        crate::guids::generate_guid(seed)
    }

    #[test]
    fn encode_decode_round_trip_preserves_widgets_and_unknown_keys() {
        let mut document = UiDocument::default();
        let mut widget = UiWidget::new(guid(1), UiKind::Button);
        widget.x = -12.5;
        widget.y = 8.25;
        widget.w = 180.0;
        widget.h = 44.0;
        widget.anchor = UiAnchor::BottomRight;
        widget.text = "Guardar; listo=ahora\nlínea".to_owned();
        widget.color = [0.1, 0.5, 0.9];
        widget.asset_guid = Some(guid(2));
        widget.z = 0;
        widget.extra.insert("future".to_owned(), "a;b=c".to_owned());
        document.widgets.push(widget);
        let mut panel = UiWidget::new(guid(3), UiKind::Panel);
        panel.z = 1;
        document.widgets.push(panel);

        let decoded = UiDocument::decode(&document.encode());
        assert_eq!(decoded.canvas, document.canvas);
        assert_eq!(decoded.widgets.len(), 2);
        assert_eq!(decoded.widgets[0].text, "Guardar; listo=ahora\nlínea");
        assert_eq!(
            decoded.widgets[0].extra.get("future").map(String::as_str),
            Some("a;b=c")
        );
        assert_eq!(
            decoded.widgets[0].asset_guid,
            document.widgets[0].asset_guid
        );
        assert_eq!(decoded.widgets[0].anchor, UiAnchor::BottomRight);
        assert!(decoded.warnings.is_empty());
    }

    #[test]
    fn invalid_lines_are_omitted_and_reported() {
        let text = format!(
            "canvas=nanx720\n\
             {}=text;x=1;y=2;w=0;h=3;anchor=tl;text=x;color=0,0,0;asset_guid=;z=0\n\
             {}=panel;x=1;y=2;w=10;h=3;anchor=bad;text=x;color=0,0,0;asset_guid=;z=0\n\
            图上\n",
            guid(4),
            guid(5)
        );
        let document = UiDocument::decode(&text);
        assert_eq!(document.canvas, DEFAULT_CANVAS);
        assert!(document.widgets.is_empty());
        assert_eq!(document.warnings.len(), 4);
    }

    #[test]
    fn duplicate_guids_are_reported_by_validation() {
        let mut document = UiDocument::default();
        let duplicate = UiWidget::new(guid(6), UiKind::Text);
        document.widgets.push(duplicate.clone());
        document.widgets.push(duplicate);
        let issues = document.issues(&GuidIndex::default());
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("duplicado"))
        );
    }

    #[test]
    fn move_duplicate_and_add_keep_a_stable_order() {
        let mut document = UiDocument::default();
        let first = document.add(UiKind::Panel);
        let second = document.add(UiKind::Text);
        assert_eq!(first, 0);
        assert_eq!(second, 1);
        assert!(document.move_widget(1, -1));
        assert_eq!(document.widgets[0].kind, UiKind::Text);
        assert!(document.duplicate(0).is_some());
        for (index, widget) in document.widgets.iter().enumerate() {
            assert_eq!(widget.z, index as i32);
        }
        assert!(!document.move_widget(0, -1));
    }

    fn widget(seed: u64, x: f32, y: f32) -> UiWidget {
        let mut widget = UiWidget::new(guid(seed), UiKind::Panel);
        widget.x = x;
        widget.y = y;
        widget
    }

    #[test]
    fn stored_top_left_round_trips_for_every_anchor() {
        for anchor in UiAnchor::ALL {
            let mut widget = widget(30, 0.0, 0.0);
            widget.w = 100.0;
            widget.h = 50.0;
            widget.anchor = anchor;
            let (x, y) = stored_from_top_left(&widget, DEFAULT_CANVAS, 200.0, 300.0, 100.0, 50.0);
            widget.x = x;
            widget.y = y;
            let top_left = top_left(&widget, DEFAULT_CANVAS);
            assert!((top_left.x - 200.0).abs() < 1e-4, "{anchor:?}");
            assert!((top_left.y - 300.0).abs() < 1e-4, "{anchor:?}");
        }
    }

    #[test]
    fn dragging_moves_the_visual_corner_for_every_anchor_and_snaps() {
        for anchor in UiAnchor::ALL {
            let mut widget = widget(31, 64.0, 64.0);
            widget.w = 100.0;
            widget.h = 50.0;
            widget.anchor = anchor;
            let before = top_left(&widget, DEFAULT_CANVAS);
            let moved = moved_widget(&widget, 30.0, -20.0, DEFAULT_CANVAS, false);
            let after = top_left(&moved, DEFAULT_CANVAS);
            assert!((after.x - (before.x + 30.0)).abs() < 1e-4, "{anchor:?}");
            assert!((after.y - (before.y - 20.0)).abs() < 1e-4, "{anchor:?}");
            assert_eq!(moved.w, widget.w);
            assert_eq!(moved.h, widget.h);
            assert_eq!(moved.anchor, widget.anchor);
        }

        let widget = widget(32, 10.1, 20.1);
        let moved = moved_widget(&widget, 0.0, 0.0, DEFAULT_CANVAS, true);
        let top_left = top_left(&moved, DEFAULT_CANVAS);
        assert_eq!(top_left.x, 10.0);
        assert_eq!(top_left.y, 20.0);
    }

    #[test]
    fn resizing_each_corner_updates_size_and_keeps_the_opposite_edge() {
        let original = {
            let mut widget = widget(33, 100.0, 100.0);
            widget.w = 100.0;
            widget.h = 50.0;
            widget.text = "Botón".to_owned();
            widget.z = 4;
            widget
        };
        let cases = [
            (
                UiHandle::TopLeft,
                Pos2::new(120.0, 120.0),
                (120.0, 120.0, 80.0, 30.0),
            ),
            (
                UiHandle::TopRight,
                Pos2::new(250.0, 120.0),
                (100.0, 120.0, 150.0, 30.0),
            ),
            (
                UiHandle::BottomLeft,
                Pos2::new(120.0, 200.0),
                (120.0, 100.0, 80.0, 100.0),
            ),
            (
                UiHandle::BottomRight,
                Pos2::new(250.0, 200.0),
                (100.0, 100.0, 150.0, 100.0),
            ),
        ];
        for (handle, pointer, expected) in cases {
            let resized = resized_widget(&original, handle, pointer, DEFAULT_CANVAS, false);
            assert_eq!((resized.x, resized.y, resized.w, resized.h), expected);
            assert_eq!(resized.text, "Botón");
            assert_eq!(resized.z, 4);
        }
    }

    #[test]
    fn resizing_clamps_to_the_minimum_and_snaps_the_moved_edge() {
        let original = {
            let mut widget = widget(34, 100.0, 100.0);
            widget.w = 100.0;
            widget.h = 50.0;
            widget
        };
        let resized = resized_widget(
            &original,
            UiHandle::BottomRight,
            Pos2::new(0.0, 0.0),
            DEFAULT_CANVAS,
            false,
        );
        assert_eq!(
            (resized.x, resized.y, resized.w, resized.h),
            (100.0, 100.0, 8.0, 8.0)
        );
        let resized = resized_widget(
            &original,
            UiHandle::TopLeft,
            Pos2::new(250.0, 250.0),
            DEFAULT_CANVAS,
            false,
        );
        assert_eq!(
            (resized.x, resized.y, resized.w, resized.h),
            (192.0, 142.0, 8.0, 8.0)
        );
        let resized = resized_widget(
            &original,
            UiHandle::BottomRight,
            Pos2::new(250.1, 200.1),
            DEFAULT_CANVAS,
            true,
        );
        assert_eq!(
            (resized.x, resized.y, resized.w, resized.h),
            (100.0, 100.0, 150.0, 100.0)
        );
    }

    #[test]
    fn align_selection_uses_min_center_max_and_preserves_fields() {
        let mut first = widget(10, 1.0, 9.0);
        first.w = 120.0;
        first.h = 40.0;
        first.anchor = UiAnchor::BottomRight;
        first.z = 0;
        let mut second = widget(11, 3.0, 2.0);
        second.z = 1;
        let mut third = widget(12, 8.0, 8.0);
        third.z = 2;
        let mut document = UiDocument {
            widgets: vec![first, second, third],
            ..UiDocument::default()
        };
        let selection: Vec<String> = document
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();

        assert!(document.align_selection(&selection, UiAxis::X, AlignMode::Min, false));
        assert_eq!(
            document
                .widgets
                .iter()
                .map(|widget| widget.x)
                .collect::<Vec<_>>(),
            [1.0, 1.0, 1.0]
        );
        assert_eq!(document.widgets[0].w, 120.0);
        assert_eq!(document.widgets[0].h, 40.0);
        assert_eq!(document.widgets[0].anchor, UiAnchor::BottomRight);
        assert!(document.align_selection(&selection, UiAxis::Y, AlignMode::Max, false));
        assert_eq!(
            document
                .widgets
                .iter()
                .map(|widget| widget.y)
                .collect::<Vec<_>>(),
            [9.0, 9.0, 9.0]
        );
        for (widget, y) in document.widgets.iter_mut().zip([9.0, 2.0, 8.0]) {
            widget.y = y;
        }
        assert!(document.align_selection(&selection, UiAxis::Y, AlignMode::Center, false));
        assert_eq!(
            document
                .widgets
                .iter()
                .map(|widget| widget.y)
                .collect::<Vec<_>>(),
            [5.5, 5.5, 5.5]
        );
        assert!(!document.align_selection(&selection, UiAxis::X, AlignMode::Min, false));
    }

    #[test]
    fn align_selection_snaps_the_target_to_the_existing_grid() {
        let mut document = UiDocument {
            widgets: vec![widget(13, 0.1, 0.0), widget(14, 1.0, 0.0)],
            ..UiDocument::default()
        };
        let selection: Vec<String> = document
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();

        assert!(document.align_selection(&selection, UiAxis::X, AlignMode::Center, true));

        assert_eq!(
            document
                .widgets
                .iter()
                .map(|widget| widget.x)
                .collect::<Vec<_>>(),
            [0.5, 0.5]
        );
    }

    #[test]
    fn distribute_selection_keeps_extremes_and_snaps_only_the_interior() {
        let mut document = UiDocument {
            widgets: vec![
                widget(15, 10.0, 1.0),
                widget(16, 0.0, 2.0),
                widget(17, 5.0, 3.0),
                widget(18, 20.0, 4.0),
            ],
            ..UiDocument::default()
        };
        let selection: Vec<String> = document
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();

        assert!(document.distribute_selection(&selection, UiAxis::X, false));

        let values: Vec<f32> = document.widgets.iter().map(|widget| widget.x).collect();
        assert!((values[0] - 40.0 / 3.0).abs() < 1e-5);
        assert_eq!(values[1], 0.0);
        assert!((values[2] - 20.0 / 3.0).abs() < 1e-5);
        assert_eq!(values[3], 20.0);
        assert_eq!(
            document
                .widgets
                .iter()
                .map(|widget| widget.y)
                .collect::<Vec<_>>(),
            [1.0, 2.0, 3.0, 4.0]
        );

        let mut snapped = UiDocument {
            widgets: vec![
                widget(19, 0.0, 0.0),
                widget(20, 0.1, 0.0),
                widget(21, 1.1, 0.0),
            ],
            ..UiDocument::default()
        };
        let selection: Vec<String> = snapped
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();
        assert!(snapped.distribute_selection(&selection, UiAxis::X, true));
        assert_eq!(snapped.widgets[1].x, 0.5);
    }

    #[test]
    fn ui_alignment_and_distribution_require_the_minimum_selection() {
        let mut document = UiDocument {
            widgets: vec![
                widget(22, 4.0, 0.0),
                widget(23, 4.0, 0.0),
                widget(24, 4.0, 0.0),
            ],
            ..UiDocument::default()
        };
        let selection: Vec<String> = document
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();

        assert!(!document.align_selection(&selection[..1], UiAxis::X, AlignMode::Min, false));
        assert!(!document.distribute_selection(&selection[..2], UiAxis::X, false));
        assert!(!document.distribute_selection(&selection, UiAxis::X, false));
        assert!(!document.align_selection(&selection, UiAxis::X, AlignMode::Min, false));
    }

    #[test]
    fn multi_selection_duplicates_deletes_and_extends_by_document_order() {
        let mut document = UiDocument {
            widgets: vec![
                widget(25, 0.0, 0.0),
                widget(26, 10.0, 0.0),
                widget(27, 20.0, 0.0),
                widget(28, 30.0, 0.0),
            ],
            ..UiDocument::default()
        };
        let guids: Vec<String> = document
            .widgets
            .iter()
            .map(|widget| widget.guid.clone())
            .collect();

        let range = select_range(&document, &[guids[1].clone()], &guids[3]);
        assert_eq!(range, guids[1..=3].to_vec());
        let range = select_range(&document, &[guids[3].clone()], &guids[0]);
        assert_eq!(range, guids[..=3].to_vec());

        let copies = document.duplicate_selected(&[guids[0].clone(), guids[2].clone()]);
        assert_eq!(copies.len(), 2);
        assert_eq!(document.widgets.len(), 6);
        assert!(copies.iter().all(|guid| !guids.contains(guid)));

        let removed = document.delete_selected(&[guids[0].clone(), guids[2].clone()]);
        assert_eq!(removed, 2);
        for (position, widget) in document.widgets.iter().enumerate() {
            assert_eq!(widget.z, position as i32);
        }
    }

    #[test]
    fn a_broken_asset_guid_is_reported_when_the_index_is_loaded() {
        let mut document = UiDocument::default();
        let mut widget = UiWidget::new(guid(7), UiKind::Image);
        widget.asset_guid = Some(guid(8));
        document.widgets.push(widget);
        assert!(document.issues(&GuidIndex::default()).is_empty());

        let guids = GuidIndex::from_pairs(
            &[("assets/sprite.png".to_owned(), guid(9))],
            &GuidIndex::default(),
        );
        let issues = document.issues(&guids);
        assert!(issues.iter().any(|issue| issue.message.contains("roto")));
    }
}
