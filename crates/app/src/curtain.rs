use bknshot_infrastructure::desktop;
use eframe::egui::Context;

/// Telón de una ventana nueva. Nace tapada (ver [`desktop::cloak_new_windows`]) y se destapa
/// cuando ya está colocada y pintada: nunca se ve un recuadro en blanco.
#[derive(Default)]
pub struct Curtain {
    frames: u8,
}

/// Pase lo que pase, una ventana no se queda tapada más de estos fotogramas.
const LIMIT: u8 = 12;

impl Curtain {
    pub fn is_new(&self) -> bool {
        self.frames == 0
    }

    /// Llamar tras dibujar cada fotograma. `settled`: la ventana ya tiene su tamaño final.
    pub fn after_frame(&mut self, ctx: &Context, title: &str, settled: bool) {
        if self.frames >= LIMIT {
            return;
        }
        self.frames += 1;
        if settled || self.frames == LIMIT {
            desktop::cloak(title, false);
            self.frames = LIMIT;
        }
        ctx.request_repaint();
    }
}
