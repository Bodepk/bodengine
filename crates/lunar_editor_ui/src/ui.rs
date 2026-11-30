//! Editor de UI del juego como datos editor-owned (E56, ADR-064).
//!
//! El documento vive en `ui.map.txt` junto a la escena. No hay componentes de
//! UI en el esquema v2 ni consumo en runtime: es una superficie de edición con
//! GUID opacos para los widgets y GUID de assets para las imágenes.

use std::collections::BTreeMap;
use std::collections::HashSet;
use std::path::Path;

use egui::{Align2, Color32, ComboBox, FontId, Pos2, Rect, Sense, Stroke, TextEdit, Ui, Vec2};

use crate::app::EditorApp;
use crate::guids::GuidIndex;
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

/// Vista previa 2D: solo edición, sin runtime ni render del motor.
fn preview(ui: &mut Ui, document: &UiDocument) {
    let height = 220.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(420.0), height),
        Sense::hover(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 22, 30));
    if document.canvas[0] <= 0.0 || document.canvas[1] <= 0.0 {
        return;
    }
    let scale = (rect.width() / document.canvas[0])
        .min(rect.height() / document.canvas[1])
        .max(0.01);
    let origin = rect.center()
        - Vec2::new(
            document.canvas[0] * scale * 0.5,
            document.canvas[1] * scale * 0.5,
        );
    for widget in &document.widgets {
        let top_left = top_left(widget, document.canvas);
        let min = origin + Vec2::new(top_left.x * scale, top_left.y * scale);
        let max = min + Vec2::new(widget.w * scale, widget.h * scale);
        let bounds = Rect::from_min_max(min, max);
        let fill = Color32::from_rgba_unmultiplied(
            channel(widget.color[0]),
            channel(widget.color[1]),
            channel(widget.color[2]),
            90,
        );
        painter.rect_filled(bounds, 2.0, fill);
        painter.rect_stroke(
            bounds,
            2.0,
            Stroke::new(1.0, color32(widget.color)),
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
}

/// Ventana del editor de UI. Cada frame compara el documento y hace un único
/// `commit` cuando hay cambios, de modo que todos los campos comparten undo.
pub(crate) fn ui_editor_ui(app: &mut EditorApp, ui: &mut Ui) {
    let mut next = app.ui_document.clone();
    ui.horizontal(|ui| {
        for kind in UiKind::ALL {
            if ui.button(format!("+ {}", kind.label())).clicked() {
                let index = next.add(kind);
                app.ui_selected_guid = next.widgets.get(index).map(|widget| widget.guid.clone());
            }
        }
    });
    ui.horizontal(|ui| {
        let selected = selected_widget(&next, app.ui_selected_guid.as_deref());
        let has_selection = selected.is_some();
        if ui
            .add_enabled(has_selection, egui::Button::new("Duplicar"))
            .clicked()
            && let Some(index) = selected
        {
            app.ui_selected_guid = next
                .duplicate(index)
                .map(|index| next.widgets[index].guid.clone());
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Subir"))
            .clicked()
            && let Some(index) = selected
        {
            next.move_widget(index, -1);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Bajar"))
            .clicked()
            && let Some(index) = selected
        {
            next.move_widget(index, 1);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new("Borrar"))
            .clicked()
            && let Some(index) = selected
        {
            app.ui_selected_guid = None;
            next.widgets.remove(index);
            for (position, widget) in next.widgets.iter_mut().enumerate() {
                widget.z = position as i32;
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
                    if ui
                        .selectable_label(
                            app.ui_selected_guid.as_deref() == Some(widget.guid.as_str()),
                            label,
                        )
                        .clicked()
                    {
                        app.ui_selected_guid = Some(widget.guid.clone());
                    }
                }
            });
        ui.vertical(|ui| {
            widget_fields(ui, &mut next, app.ui_selected_guid.as_deref());
        });
    });
    ui.separator();
    ui.colored_label(
        Color32::from_gray(150),
        "Vista previa en el editor; no se compila ni se envía al juego",
    );
    preview(ui, &next);
    if next != app.ui_document {
        app.commit_ui(next);
    }
}

fn selected_widget(document: &UiDocument, guid: Option<&str>) -> Option<usize> {
    guid.and_then(|guid| document.position(guid))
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
