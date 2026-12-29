//! Cómo liberar `Impr Pant`.

use bknshot_application::KeyConflict;
use bknshot_infrastructure::keyboard;
use eframe::egui::{self, RichText, Stroke, Ui};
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
    ui.label("Desmarcar sus atajos puede no bastar. Para usar bknshot, desinstálalo.");
    ui.add_space(8.0);
    if ui.button(format!("{}  Abrir aplicaciones instaladas", i::ARROW_SQUARE_OUT)).clicked() {
        keyboard::open_installed_apps();
    }
    ui.colored_label(t.muted, "Si prefieres conservarlo, elige abajo otro atajo para bknshot.");
}

fn title(ui: &mut Ui, t: &Theme, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(i::WARNING).size(20.0).color(t.danger));
        ui.label(RichText::new(text).font(strong(16.0)));
    });
}
