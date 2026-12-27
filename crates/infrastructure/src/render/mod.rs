//! Motor de dibujo sobre `tiny-skia`.
//!
//! Cada anotación se traduce a primitivas vectoriales ([`Ink`]) y todas pasan por el mismo
//! proceso: sombra, contorno y tinta. Así cualquier herramienta nueva hereda los tres.

mod arrow;
mod compose;
mod effects;
mod glyphs;
mod path;

use std::sync::Arc;

use bknshot_application::{AnnotationRenderer, Sprite};
use bknshot_domain::*;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, Pixmap, PixmapPaint, Stroke, StrokeDash, Transform,
};

use glyphs::Glyphs;

const OUTLINE: f32 = 2.5;
const SHADOW_BLUR: u32 = 5;
const SHADOW_OFFSET: f32 = 3.0;

/// Primitiva vectorial en coordenadas de la imagen.
pub(crate) enum Ink {
    Fill { path: Path, color: Color, alpha: f32 },
    Stroke { path: Path, color: Color, width: f32, line: LineStyle },
}

impl Ink {
    fn fill(path: Path, color: Color) -> Self {
        Self::Fill { path, color, alpha: 1.0 }
    }
    fn solid(path: Path, color: Color, width: f32) -> Self {
        Self::Stroke { path, color, width, line: LineStyle::Solid }
    }
    fn extent(&self) -> Rect {
        let (path, grow) = match self {
            Self::Fill { path, .. } => (path, 0.0),
            Self::Stroke { path, width, .. } => (path, width / 2.0),
        };
        let b = path.bounds();
        Rect::from_xywh(b.x(), b.y(), b.width(), b.height()).expand(grow)
    }
}

fn paint(color: Color, alpha: f32) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    p.set_color_rgba8(color.r, color.g, color.b, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
    p
}

fn stroke(width: f32, line: LineStyle) -> Stroke {
    let dash = match line {
        LineStyle::Solid => None,
        LineStyle::Dashed => StrokeDash::new(vec![width * 2.4 + 4.0, width * 1.8 + 4.0], 0.0),
        // Segmentos casi nulos con extremo redondo: puntos perfectos.
        LineStyle::Dotted => StrokeDash::new(vec![0.01, width * 2.0 + 1.0], 0.0),
    };
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, dash, ..Stroke::default() }
}

fn draw(pm: &mut Pixmap, inks: &[Ink], t: Transform) {
    for ink in inks {
        match ink {
            Ink::Fill { path, color, alpha } => {
                pm.fill_path(path, &paint(*color, *alpha), FillRule::Winding, t, None)
            }
            Ink::Stroke { path, color, width, line } => {
                pm.stroke_path(path, &paint(*color, 1.0), &stroke(*width, *line), t, None)
            }
        }
    }
}

/// Silueta ensanchada de las mismas primitivas, para que se lean sobre cualquier fondo.
fn draw_outline(pm: &mut Pixmap, inks: &[Ink], color: Color, t: Transform) {
    let p = paint(color, 1.0);
    for ink in inks {
        match ink {
            Ink::Fill { path, alpha, .. } if *alpha >= 1.0 => {
                pm.stroke_path(path, &p, &stroke(OUTLINE * 2.0, LineStyle::Solid), t, None);
                pm.fill_path(path, &p, FillRule::Winding, t, None);
            }
            Ink::Fill { .. } => {}
            Ink::Stroke { path, width, line, .. } => {
                // El patrón de guiones depende del ancho: se calcula con el original.
                let mut s = stroke(*width, *line);
                s.width = width + OUTLINE * 2.0;
                pm.stroke_path(path, &p, &s, t, None);
            }
        }
    }
}

pub struct SkiaRenderer {
    glyphs: Glyphs,
}

impl Default for SkiaRenderer {
    fn default() -> Self {
        Self { glyphs: Glyphs::load() }
    }
}

impl SkiaRenderer {
    fn inks(&self, a: &Annotation) -> Vec<Ink> {
        let s = &a.style;
        match &a.shape {
            Shape::Pen(pts) | Shape::Marker(pts) => path::smooth(pts)
                .map(|path| Ink::Stroke { path, color: s.color, width: s.width, line: s.line })
                .into_iter()
                .collect(),
            Shape::Line { from, to } => path::polyline(&[*from, *to], false)
                .map(|path| Ink::Stroke { path, color: s.color, width: s.width, line: s.line })
                .into_iter()
                .collect(),
            Shape::Arrow { from, to, bend } => arrow::inks(*from, *to, *bend, s, a.id.0),
            Shape::Rect(r) => outlined(path::round_rect(r, s.corner), s),
            Shape::Ellipse(r) => outlined(path::ellipse(r), s),
            Shape::Text { at, text } => self.text(*at, text, s),
            Shape::Step { center, number } => self.step(*center, *number, s),
            Shape::Icon { center } => self.icon(*center, s),
            Shape::Blur(_) | Shape::Pixelate(_) | Shape::Spotlight(_) => Vec::new(),
        }
    }

    fn text(&self, at: Point, text: &str, s: &Style) -> Vec<Ink> {
        let Some(block) = self.glyphs.text(s.font, text, at, s.font_size) else { return Vec::new() };
        if !s.text_background {
            return vec![Ink::fill(block.path, s.color)];
        }
        let pad = s.font_size * 0.32;
        let mut frame = block.frame.expand(pad * 0.5);
        frame.min.x -= pad * 0.5;
        frame.max.x += pad * 0.5;
        let mut inks: Vec<Ink> = path::round_rect(&frame, s.font_size * 0.3)
            .map(|p| Ink::fill(p, s.color))
            .into_iter()
            .collect();
        inks.push(Ink::fill(block.path, s.color.contrast()));
        inks
    }

    fn step(&self, c: Point, number: u32, s: &Style) -> Vec<Ink> {
        let r = s.size / 2.0;
        let frame = Rect::from_points(c.offset(-r, -r), c.offset(r, r));
        let label = number.to_string();
        // Los números largos encogen para no salirse.
        let font = s.size * [0.58, 0.58, 0.48, 0.38][label.len().min(3)];
        let ink = if s.step == StepShape::Ring { s.color } else { s.color.contrast() };
        let mut out = Vec::new();
        match s.step {
            StepShape::Circle => out.extend(path::ellipse(&frame).map(|p| Ink::fill(p, s.color))),
            StepShape::Square => {
                out.extend(path::round_rect(&frame, r * 0.45).map(|p| Ink::fill(p, s.color)))
            }
            StepShape::Ring => {
                let w = (s.size * 0.09).max(2.0);
                out.extend(path::ellipse(&frame).map(|p| Ink::fill(p, Color::WHITE)));
                let inner = frame.expand(-w / 2.0);
                out.extend(path::ellipse(&inner).map(|p| Ink::solid(p, s.color, w)));
            }
        }
        out.extend(self.glyphs.centered_text(&label, c, font).map(|p| Ink::fill(p, ink)));
        out
    }

    fn icon(&self, c: Point, s: &Style) -> Vec<Ink> {
        let r = s.size / 2.0;
        let frame = Rect::from_points(c.offset(-r, -r), c.offset(r, r));
        let framed = s.icon_frame != IconFrame::None;
        let mut out: Vec<Ink> = match s.icon_frame {
            IconFrame::None => None,
            IconFrame::Circle => path::ellipse(&frame),
            IconFrame::Square => path::round_rect(&frame, r * 0.45),
        }
        .map(|p| Ink::fill(p, s.color))
        .into_iter()
        .collect();
        let (size, color) =
            if framed { (s.size * 0.62, s.color.contrast()) } else { (s.size, s.color) };
        if let Some(glyph) = self.glyphs.icon(s.icon, c, size) {
            // Suelto sobre la captura, el hueco se rellena para que no se ensucie con el fondo.
            if !framed {
                out.extend(glyphs::holes(&glyph).map(|p| Ink::fill(p, color.contrast())));
            }
            out.push(Ink::fill(glyph, color));
        }
        out
    }

    fn render_inks(&self, inks: &[Ink], s: &Style, canvas: &Rect) -> Option<Sprite> {
        let extent = inks.iter().map(Ink::extent).reduce(|a, b| {
            Rect::bounding(&[a.min, a.max, b.min, b.max])
        })?;
        let margin = if s.shadow { SHADOW_BLUR as f32 * 2.0 + SHADOW_OFFSET } else { 0.0 }
            + if s.outline { OUTLINE } else { 0.0 }
            + 2.0;
        let area = extent.expand(margin).intersect(&canvas.expand(margin))?;
        let (x, y) = (area.min.x.floor(), area.min.y.floor());
        let (w, h) = ((area.max.x.ceil() - x) as u32, (area.max.y.ceil() - y) as u32);
        let t = Transform::from_translate(-x, -y);
        let mut pm = Pixmap::new(w, h)?;
        if s.outline {
            // El contorno contrasta con la tinta: blanco no serviría en trazos claros.
            draw_outline(&mut pm, inks, s.color.contrast(), t);
        }
        draw(&mut pm, inks, t);
        if s.shadow {
            let mut shadow = effects::shadow(&pm, SHADOW_BLUR, 0.42, SHADOW_OFFSET as usize);
            shadow.draw_pixmap(
                0,
                0,
                pm.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            pm = shadow;
        }
        let mut image = RasterImage::new(w, h, pm.take());
        if s.opacity < 1.0 {
            // Se aplica al conjunto: los trazos que se cruzan no se acumulan.
            let k = (s.opacity.clamp(0.05, 1.0) * 256.0) as u32;
            image.pixels.iter_mut().for_each(|v| *v = ((*v as u32 * k) >> 8) as u8);
        }
        Some(Sprite { x: x as i32, y: y as i32, image })
    }
}

/// Marco con relleno opcional.
fn outlined(path: Option<Path>, s: &Style) -> Vec<Ink> {
    let Some(path) = path else { return Vec::new() };
    let mut out = Vec::new();
    match s.fill {
        Fill::None => {}
        Fill::Tint => out.push(Ink::Fill { path: path.clone(), color: s.color, alpha: 0.22 }),
        Fill::Solid => out.push(Ink::fill(path.clone(), s.color)),
    }
    out.push(Ink::Stroke { path, color: s.color, width: s.width, line: s.line });
    out
}

impl AnnotationRenderer for SkiaRenderer {
    fn render(&self, a: &Annotation, base: &RasterImage) -> Option<Sprite> {
        match &a.shape {
            Shape::Blur(r) | Shape::Pixelate(r) => {
                let area = r.round().intersect(&base.bounds())?;
                let mut image = base.crop(&area)?;
                let strength = a.style.intensity.round().max(4.0) as u32;
                if matches!(a.shape, Shape::Blur(_)) {
                    effects::blur(&mut image, strength);
                } else {
                    effects::pixelate(&mut image, strength);
                }
                Some(Sprite { x: area.min.x as i32, y: area.min.y as i32, image })
            }
            Shape::Spotlight(_) => None,
            _ => self.render_inks(&self.inks(a), &a.style, &base.bounds()),
        }
    }

    fn render_spotlight(&self, holes: &[(Rect, f32)], area: &Rect, strength: f32) -> Option<Sprite> {
        compose::spotlight(holes, area, strength)
    }

    fn compose(
        &self,
        base: &RasterImage,
        region: &Rect,
        sprites: &[Arc<Sprite>],
        backdrop: &Backdrop,
    ) -> Option<RasterImage> {
        compose::compose(base, region, sprites, backdrop)
    }
}

#[cfg(test)]
mod tests;
