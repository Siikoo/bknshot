use std::collections::HashMap;
use std::sync::Arc;

use bknshot_application::AnnotationRenderer;
use bknshot_domain::*;
use eframe::egui::{self, TextureHandle, Vec2};

use crate::theme::color_image;

/// Miniaturas dibujadas con el motor real: el botón enseña exactamente lo que se obtiene.
pub struct Thumbs {
    renderer: Arc<dyn AnnotationRenderer>,
    cache: HashMap<String, TextureHandle>,
}

impl Thumbs {
    pub fn new(renderer: Arc<dyn AnnotationRenderer>) -> Self {
        Self { renderer, cache: HashMap::new() }
    }

    pub fn get(&mut self, ctx: &egui::Context, tool: Tool, style: &Style, size: Vec2) -> TextureHandle {
        let key = format!("{tool:?}{style:?}{size:?}");
        if let Some(t) = self.cache.get(&key) {
            return t.clone();
        }
        // Al arrastrar un deslizador se genera una clave por valor: no se acumulan sin fin.
        if self.cache.len() > 300 {
            self.cache.clear();
        }
        // Se dibuja al doble y la GPU lo reduce, para bordes nítidos a cualquier DPI.
        let (w, h) = (size.x * 2.0, size.y * 2.0);
        let base = RasterImage::transparent(w as u32, h as u32);
        let mut style = *style;
        style.width = style.width.clamp(2.0, 9.0) * 1.3;
        style.size = h * 0.66;
        style.font_size = h * 0.5;
        let (l, r, mid) = (w * 0.16, w * 0.84, h / 2.0);
        let frame = Rect::from_points(Point::new(l, h * 0.22), Point::new(r, h * 0.78));
        let shape = match tool {
            Tool::Arrow => {
                let sag = style.arrow.bend * (r - l) * 0.35;
                Shape::Arrow {
                    from: Point::new(l, mid + sag),
                    to: Point::new(r, mid + sag),
                    bend: style.arrow.bend * 0.8,
                }
            }
            Tool::Line => Shape::Line { from: Point::new(l, mid), to: Point::new(r, mid) },
            Tool::Pen | Tool::Marker => {
                let wave = |i: i32| {
                    let t = i as f32 / 24.0;
                    Point::new(l + (r - l) * t, mid + (t * std::f32::consts::TAU).sin() * h * 0.2)
                };
                Shape::Pen((0..=24).map(wave).collect())
            }
            Tool::Ellipse => Shape::Ellipse(frame),
            Tool::Text => Shape::Text { at: Point::new(l, h * 0.16), text: "Aa".into() },
            Tool::Step => Shape::Step { center: Point::new(w / 2.0, mid), number: 1 },
            Tool::Icon => Shape::Icon { center: Point::new(w / 2.0, mid) },
            _ => Shape::Rect(frame),
        };
        let a = Annotation { id: AnnotationId(3), shape, style };
        let sprites: Vec<_> = self.renderer.render(&a, &base).map(Arc::new).into_iter().collect();
        let image = self
            .renderer
            .compose(&base, &base.bounds(), &sprites, &Backdrop::default())
            .unwrap_or(base);
        let tex = ctx.load_texture("thumb", color_image(&image), egui::TextureOptions::LINEAR);
        self.cache.insert(key, tex.clone());
        tex
    }
}
