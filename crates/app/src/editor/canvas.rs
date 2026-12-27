//! Pintado del lienzo: captura congelada, capas, selección y lupa.

use std::collections::HashMap;

use bknshot_application::{EditorSession, LayerKey};
use bknshot_domain::{self as domain, BackdropFill, Handle, Point};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind,
    TextureHandle, TextureOptions, pos2, vec2,
};

use crate::theme::{Theme, c32, color_image, strong};

const DIM: Color32 = Color32::from_black_alpha(120);
const UV: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };

/// Relación entre píxeles de la imagen y puntos de la interfaz.
#[derive(Clone, Copy)]
pub struct View {
    pub origin: Pos2,
    pub scale: f32,
}

impl View {
    pub fn pos(&self, p: Point) -> Pos2 {
        self.origin + vec2(p.x, p.y) * self.scale
    }
    pub fn rect(&self, r: &domain::Rect) -> Rect {
        Rect::from_min_max(self.pos(r.min), self.pos(r.max))
    }
    pub fn image(&self, p: Pos2) -> Point {
        let v = (p - self.origin) / self.scale;
        Point::new(v.x, v.y)
    }
}

#[derive(Default)]
pub struct Textures {
    base: Option<TextureHandle>,
    layers: HashMap<LayerKey, (u64, TextureHandle)>,
}

impl Textures {
    pub fn base(&mut self, ctx: &egui::Context, s: &EditorSession) -> TextureHandle {
        self.base
            .get_or_insert_with(|| {
                let options = TextureOptions {
                    magnification: egui::TextureFilter::Nearest,
                    ..TextureOptions::LINEAR
                };
                ctx.load_texture("base", color_image(s.base()), options)
            })
            .clone()
    }
}

pub fn gradient(p: &Painter, r: Rect, fill: BackdropFill) {
    let (a, b) = fill.stops();
    let (a, b) = (c32(a), c32(b));
    let mid = a.lerp_to_gamma(b, 0.5);
    let mut m = egui::Mesh::default();
    for (at, c) in
        [(r.left_top(), a), (r.right_top(), mid), (r.right_bottom(), b), (r.left_bottom(), mid)]
    {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Oscurece todo menos `hole`.
fn dim_around(p: &Painter, screen: Rect, hole: Rect) {
    let h = hole.intersect(screen);
    for r in [
        Rect::from_min_max(screen.min, pos2(screen.right(), h.top())),
        Rect::from_min_max(pos2(screen.left(), h.bottom()), screen.max),
        Rect::from_min_max(pos2(screen.left(), h.top()), pos2(h.left(), h.bottom())),
        Rect::from_min_max(pos2(h.right(), h.top()), pos2(screen.right(), h.bottom())),
    ] {
        p.rect_filled(r, 0, DIM);
    }
}

/// Etiqueta legible sobre cualquier captura.
fn pill(p: &Painter, t: &Theme, anchor: Align2, at: Pos2, text: &str) -> Rect {
    let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(13.0), t.text);
    let rect = anchor.anchor_size(at, galley.size() + vec2(16.0, 8.0));
    p.rect(rect, 8, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
    p.galley(rect.min + vec2(8.0, 4.0), galley, t.text);
    rect
}

/// Ayuda inicial: qué hacer y las tres teclas que ahorran trabajo.
fn hint(p: &Painter, t: &Theme, monitor: Rect) {
    const KEYS: [(&str, &str); 3] =
        [("Ctrl A", "Toda la pantalla"), ("Ctrl clic", "Una ventana"), ("Esc", "Cancelar")];
    const HEIGHT: f32 = 44.0;
    const PAD: f32 = 16.0;
    let title = p.layout_no_wrap("Selecciona un área".into(), strong(14.0), t.text);
    let keys = KEYS.map(|(key, action)| {
        let small = |text: &str, color| {
            p.layout_no_wrap(text.to_owned(), FontId::proportional(12.5), color)
        };
        (small(key, t.text), small(action, t.muted))
    });
    // tecla (con 7 de margen a cada lado) + 7 + acción, y 16 entre grupos
    let group = |k: &egui::Galley, a: &egui::Galley| k.size().x + 14.0 + 7.0 + a.size().x;
    let width = PAD * 2.0
        + title.size().x
        + 33.0
        + keys.iter().map(|(k, a)| group(k, a)).sum::<f32>()
        + 16.0 * (KEYS.len() - 1) as f32;
    let card = Rect::from_center_size(
        pos2(monitor.center().x, monitor.top() + 28.0 + HEIGHT / 2.0),
        vec2(width, HEIGHT),
    );
    let shadow = egui::Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    p.add(shadow.as_shape(card, CornerRadius::same(12)));
    p.rect(card, 12, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let mid = card.center().y;
    let mut x = card.left() + PAD;
    let put = |x: f32, g: std::sync::Arc<egui::Galley>, color| {
        let size = g.size();
        p.galley(pos2(x, mid - size.y / 2.0), g, color);
        size.x
    };
    x += put(x, title, t.text) + 16.0;
    p.line_segment([pos2(x, mid - 10.0), pos2(x, mid + 10.0)], Stroke::new(1.0, t.line));
    x += 17.0;
    for (key, action) in keys {
        let cap = Rect::from_min_size(pos2(x, mid - 12.0), vec2(key.size().x + 14.0, 24.0));
        p.rect(cap, 6, t.raised, Stroke::new(1.0, t.line), StrokeKind::Inside);
        put(x + 7.0, key, t.text);
        x = cap.right() + 7.0;
        x += put(x, action, t.muted) + 16.0;
    }
}

pub fn paint(
    p: &Painter,
    t: &Theme,
    s: &mut EditorSession,
    tx: &mut Textures,
    view: &View,
    pointer: Option<Pos2>,
    show_loupe: bool,
) {
    let screen = p.clip_rect();
    let base = tx.base(p.ctx(), s);
    let bounds = view.rect(&s.base().bounds());
    p.rect_filled(screen, 0, Color32::from_gray(20));
    p.image(base.id(), bounds, UV, Color32::WHITE);

    let Some(selection) = s.selection() else {
        // Todo oscuro por igual; con Ctrl se ilumina la ventana que se elegiría.
        let window = pointer
            .filter(|_| p.ctx().input(|i| i.modifiers.command) && !s.is_selecting())
            .map(|q| view.rect(&s.window_at(view.image(q))).intersect(screen));
        match window {
            Some(r) => {
                dim_around(p, screen, r);
                p.rect_stroke(r.shrink(1.0), 0, Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
            None => {
                p.rect_filled(screen, 0, DIM);
            }
        }
        if show_loupe && let Some(q) = pointer {
            loupe(p, t, s, base.id(), view, q);
        }
        if !s.is_selecting() {
            // Solo en el monitor donde se está trabajando: repetirlo en todos distrae.
            let at = pointer.map_or_else(|| s.monitors()[0].center(), |q| view.image(q));
            hint(p, t, view.rect(&s.monitor_at(at)));
        }
        return;
    };

    let r = view.rect(&selection);
    dim_around(p, screen, r);
    if s.backdrop.enabled {
        let b = s.backdrop;
        gradient(p, r.expand(b.padding * view.scale).intersect(screen), b.fill);
        let size = bounds.size();
        let uv = Rect::from_min_max(
            ((r.min - bounds.min) / size).to_pos2(),
            ((r.max - bounds.min) / size).to_pos2(),
        );
        let corner = CornerRadius::same((b.corner * view.scale).min(255.0) as u8);
        if b.shadow {
            let shadow = egui::Shadow {
                offset: [0, 6],
                blur: 22,
                spread: 0,
                color: Color32::from_black_alpha(110),
            };
            p.add(shadow.as_shape(r, corner));
        }
        p.add(egui::epaint::RectShape::filled(r, corner, Color32::WHITE).with_texture(base.id(), uv));
    }

    // Capas: solo se sube a la GPU la que cambió desde el último fotograma.
    let layers = s.layers();
    tx.layers.retain(|k, _| layers.iter().any(|l| l.key == *k));
    let inner = p.with_clip_rect(r.intersect(screen));
    for l in &layers {
        let image = &l.sprite.image;
        let entry = tx.layers.entry(l.key).or_insert_with(|| {
            (l.revision, p.ctx().load_texture("layer", color_image(image), TextureOptions::LINEAR))
        });
        if entry.0 != l.revision {
            entry.0 = l.revision;
            entry.1.set(color_image(image), TextureOptions::LINEAR);
        }
        let at = domain::Rect::from_xywh(
            l.sprite.x as f32,
            l.sprite.y as f32,
            image.width as f32,
            image.height as f32,
        );
        inner.image(entry.1.id(), view.rect(&at), UV, Color32::WHITE);
    }

    // Doble línea, clara y oscura: se distingue sobre cualquier captura.
    p.rect_stroke(r.expand(1.0), 0, Stroke::new(1.0, Color32::from_black_alpha(150)), StrokeKind::Outside);
    p.rect_stroke(r, 0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Outside);
    for side in domain::Side::ALL {
        let c = view.pos(selection.side_point(side));
        p.circle(c, 4.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(40)));
    }
    let label = format!("{} × {}", selection.width(), selection.height());
    let above = r.top() - 32.0 >= view.rect(&s.monitor_at(selection.min)).top();
    let at = if above { r.left_top() - vec2(0.0, 6.0) } else { r.left_top() + vec2(8.0, 8.0) };
    pill(p, t, if above { Align2::LEFT_BOTTOM } else { Align2::LEFT_TOP }, at, &label);

    if let Some(a) = s.selected() {
        for (h, q) in a.shape.handles() {
            let q = view.pos(q);
            // El tirador de curvatura se distingue de los extremos.
            let (dark, light) = (Color32::from_gray(40), Color32::WHITE);
            let (fill, edge) = if h == Handle::Bend { (dark, light) } else { (light, dark) };
            p.circle(q, 5.0, fill, Stroke::new(1.5, edge));
        }
    }
    if show_loupe
        && s.is_selecting()
        && let Some(q) = pointer
    {
        loupe(p, t, s, base.id(), view, q);
    }
}

/// Lupa de píxeles con el color exacto bajo el puntero.
fn loupe(p: &Painter, t: &Theme, s: &EditorSession, base: egui::TextureId, view: &View, at: Pos2) {
    const CELLS: f32 = 15.0;
    const SIDE: f32 = 120.0;
    let ip = view.image(at);
    let Some(color) = s.color_at(ip) else { return };
    // Lupa y guías se quedan en el monitor del puntero.
    let screen = view.rect(&s.monitor_at(ip));
    for (a, b) in [
        (pos2(screen.left(), at.y), pos2(screen.right(), at.y)),
        (pos2(at.x, screen.top()), pos2(at.x, screen.bottom())),
    ] {
        p.line_segment([a, b], Stroke::new(1.0, Color32::from_white_alpha(90)));
    }
    let size = vec2(SIDE, SIDE + 62.0);
    let mut min = at + vec2(22.0, 22.0);
    if min.x + size.x > screen.right() {
        min.x = at.x - 22.0 - size.x;
    }
    if min.y + size.y > screen.bottom() {
        min.y = at.y - 22.0 - size.y;
    }
    let card = Rect::from_min_size(min, size);
    p.rect(card, 12, t.panel, Stroke::new(1.0, t.line), StrokeKind::Outside);
    let lens = Rect::from_min_size(min, vec2(SIDE, SIDE)).shrink(5.0);
    let (w, h) = (s.base().width as f32, s.base().height as f32);
    let (cx, cy) = (ip.x.floor() + 0.5, ip.y.floor() + 0.5);
    let uv = Rect::from_min_max(
        pos2((cx - CELLS / 2.0) / w, (cy - CELLS / 2.0) / h),
        pos2((cx + CELLS / 2.0) / w, (cy + CELLS / 2.0) / h),
    );
    p.add(egui::epaint::RectShape::filled(lens, 8, Color32::WHITE).with_texture(base, uv));
    let cell = Rect::from_center_size(lens.center(), vec2(lens.width(), lens.width()) / CELLS);
    p.rect_stroke(cell, 0, Stroke::new(1.5, t.accent), StrokeKind::Outside);
    let y = lens.bottom() + 13.0;
    p.circle(pos2(lens.left() + 8.0, y), 6.0, c32(color), Stroke::new(1.0, t.line));
    let text = |y, s: String, c| {
        p.text(pos2(lens.left() + 20.0, y), Align2::LEFT_CENTER, s, FontId::monospace(12.0), c);
    };
    text(y, color.hex(), t.text);
    text(y + 18.0, format!("{}, {}", ip.x as i32, ip.y as i32), t.muted);
    p.text(
        pos2(lens.center().x, y + 36.0),
        Align2::CENTER_CENTER,
        "C copia el color",
        FontId::proportional(11.5),
        t.muted,
    );
}
