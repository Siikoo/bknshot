//! Cómo liberar `Impr Pant`.

use bknshot_application::KeyConflict;
use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use egui_phosphor::regular as i;

use crate::theme::{Theme, strong};

/// Devuelve `true` si piden quitarle la tecla a Recortes.
pub fn card(ui: &mut Ui, t: &Theme, conflict: KeyConflict) -> bool {
    let frame = egui::Frame::new()
        .stroke(Stroke::new(1.5, t.danger))
        .corner_radius(10)
        .inner_margin(14)
        .outer_margin(egui::Margin { bottom: 10, ..Default::default() });
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match conflict {
                KeyConflict::SnippingTool => snipping(ui, t),
                KeyConflict::Lightshot => {
                    lightshot(ui, t);
                    false
                }
            }
        })
        .inner
}

fn snipping(ui: &mut Ui, t: &Theme) -> bool {
    title(ui, t, "Impr Pant abre la herramienta Recortes");
    ui.label("Windows se queda la tecla antes de que llegue a bknshot.");
    ui.add_space(8.0);
    let clicked = ui.button(format!("{}  Usar Impr Pant para bknshot", i::KEYBOARD)).clicked();
    ui.colored_label(t.muted, "Recortes seguirá disponible desde el menú Inicio y con Win + Mayús + S.");
    clicked
}

fn lightshot(ui: &mut Ui, t: &Theme) {
    title(ui, t, "Lightshot está abierto y usa Impr Pant");
    step(ui, "1", "Junto al reloj, clic derecho en el icono de la pluma y elige Options:");
    mock(ui, t, |ui| {
        ui.set_width(190.0);
        ui.label("Take screenshot");
        ui.label(RichText::new("Options…").font(strong(14.0)).background_color(t.raised));
        ui.label("About");
        ui.label("Exit");
    });
    step(ui, "2", "En la pestaña Hotkeys, desmarca las tres casillas y pulsa OK:");
    mock(ui, t, |ui| {
        ui.label(RichText::new("Hotkeys").font(strong(14.0)));
        for name in ["General hotkey", "Instant upload of the full screen", "Instant save of the full screen"] {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                ui.painter().rect_stroke(rect, 3, Stroke::new(1.5, t.text), StrokeKind::Inside);
                ui.label(name);
            });
        }
    });
    ui.colored_label(
        t.muted,
        "Los nombres cambian según el idioma de Lightshot. Si ya no lo usas, elige Exit \
         y desinstálalo.",
    );
}

fn title(ui: &mut Ui, t: &Theme, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(i::WARNING).size(20.0).color(t.danger));
        ui.label(RichText::new(text).font(strong(16.0)));
    });
}

fn step(ui: &mut Ui, number: &str, text: &str) {
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{number}.")).font(strong(14.0)));
        ui.label(text);
    });
}

/// Recuadro que imita un trozo de otra ventana.
fn mock(ui: &mut Ui, t: &Theme, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(t.raised.gamma_multiply(0.5))
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, content);
}
