use bknshot_domain::Color;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};

use crate::theme::{Theme, c32};

/// Botón cuadrado de icono con ayuda emergente (nombre y atajo).
pub fn icon_button(
    ui: &mut Ui,
    t: &Theme,
    icon: &str,
    name: &str,
    key: &str,
    active: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), sense);
    let (fill, ink) = if active {
        (t.accent, t.on_accent)
    } else if !enabled {
        (Color32::TRANSPARENT, t.muted.gamma_multiply(0.45))
    } else if resp.is_pointer_button_down_on() {
        (t.line, t.text)
    } else if resp.hovered() || resp.has_focus() {
        (t.raised, t.text)
    } else {
        (Color32::TRANSPARENT, t.text)
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(7), fill);
    p.text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), ink);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, enabled, active, name)
    });
    resp.on_hover_ui(|ui| {
        ui.horizontal(|ui| {
            ui.label(name);
            if !key.is_empty() {
                ui.colored_label(t.muted, key);
            }
        });
    })
}

pub fn swatch(ui: &mut Ui, t: &Theme, color: Color, active: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let r = size / 2.0 - 3.0 + if resp.hovered() && !active { 1.0 } else { 0.0 };
    let p = ui.painter();
    p.circle(rect.center(), r, c32(color), Stroke::new(1.0, t.line));
    if active {
        p.circle_stroke(rect.center(), size / 2.0 - 0.75, Stroke::new(1.5, t.accent));
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, active, color.hex())
    });
    resp.on_hover_text(color.hex())
}

/// Opciones excluyentes en una fila. Devuelve `true` si cambió.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    t: &Theme,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
) -> bool {
    let mut changed = false;
    egui::Frame::new().fill(t.raised).corner_radius(9).inner_margin(2).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.horizontal(|ui| {
            for &o in options {
                let on = o == *value;
                let text = egui::RichText::new(label(o)).color(if on { t.on_accent } else { t.text });
                let fill = if on { t.accent } else { Color32::TRANSPARENT };
                let b = egui::Button::new(text).fill(fill).corner_radius(7).min_size(vec2(0.0, 26.0));
                if ui.add(b).clicked() && !on {
                    *value = o;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Miniatura pulsable con una textura centrada.
pub fn thumb(
    ui: &mut Ui,
    t: &Theme,
    texture: &egui::TextureHandle,
    size: egui::Vec2,
    dark_ink: bool,
    active: bool,
    name: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    // Un trazo oscuro no se vería sobre un panel oscuro, ni uno claro sobre papel.
    let paper = if dark_ink { Color32::from_gray(236) } else { Color32::from_gray(56) };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), paper);
    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    p.image(texture.id(), rect, uv, Color32::WHITE);
    let edge = if active {
        Stroke::new(2.0, t.accent)
    } else if resp.hovered() {
        Stroke::new(1.0, t.muted)
    } else {
        Stroke::NONE
    };
    p.rect_stroke(rect, CornerRadius::same(8), edge, StrokeKind::Inside);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, active, name)
    });
    resp.on_hover_text(name)
}

pub fn separator(ui: &mut Ui, t: &Theme, vertical: bool) {
    let size = if vertical { vec2(7.0, 24.0) } else { vec2(24.0, 7.0) };
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let (a, b) = if vertical {
        (r.center_top(), r.center_bottom())
    } else {
        (r.left_center(), r.right_center())
    };
    ui.painter().line_segment([a, b], Stroke::new(1.0, t.line));
}
