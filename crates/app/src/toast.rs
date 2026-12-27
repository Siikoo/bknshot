use std::time::{Duration, Instant};

use bknshot_application::Notice;
use bknshot_infrastructure::desktop;
use eframe::egui::{self, RichText, Sense, ViewportBuilder, ViewportId, pos2, vec2};

use crate::curtain::Curtain;
use crate::theme::{Theme, strong};

const TITLE: &str = "bknshot · aviso";

/// Aviso propio: dos líneas en la esquina, sin adornos y sin robar el foco.
pub struct Toast {
    notice: Notice,
    until: Instant,
    curtain: Curtain,
}

impl Toast {
    pub fn new(notice: Notice) -> Self {
        let seconds = if notice.error { 7 } else { 3 };
        Self { notice, until: Instant::now() + Duration::from_secs(seconds), curtain: Curtain::default() }
    }

    pub fn contents(&self, ui: &mut egui::Ui, t: &Theme) -> bool {
        let rect = ui.max_rect();
        let edge = if self.notice.error { t.danger } else { t.line };
        let stroke = egui::Stroke::new(1.0, edge);
        ui.painter().rect(rect, 8, t.panel, stroke, egui::StrokeKind::Inside);
        let inner = egui::UiBuilder::new().max_rect(rect.shrink2(vec2(14.0, 9.0)));
        ui.scope_builder(inner, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(&self.notice.title).font(strong(13.5)));
            let detail = RichText::new(&self.notice.detail).color(t.muted).size(12.5);
            ui.add(egui::Label::new(detail).truncate());
        });
        ui.interact(rect, egui::Id::unique("toast"), Sense::click()).clicked()
    }

    /// Devuelve `false` cuando debe desaparecer.
    pub fn show(&mut self, ctx: &egui::Context, t: &Theme) -> bool {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        ctx.request_repaint_after(left);
        let size = vec2(300.0, 54.0);
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1280.0, 720.0));
        let builder = ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size(size)
            .with_position(pos2(monitor.x - size.x - 16.0, monitor.y - size.y - 64.0))
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_active(false)
            .with_always_on_top();
        let id = ViewportId::from_hash_of("toast");
        let clicked = ctx.show_viewport_immediate(id, builder, |ui, _| self.contents(ui, t));
        self.curtain.after_frame(ctx, TITLE, true);
        // Si se captura mientras sigue visible, el aviso no sale en la foto.
        desktop::exclude_from_capture(TITLE);
        if clicked && let Some(f) = &self.notice.file {
            desktop::reveal(f);
        }
        !clicked
    }
}
