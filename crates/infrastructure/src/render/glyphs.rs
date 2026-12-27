use ab_glyph::{Font, FontVec, OutlineCurve};
use bknshot_domain::{FontChoice, Icon, Point, Rect};
use tiny_skia::{Path, PathBuilder};

use crate::{fonts, icons};

/// Texto convertido a contornos vectoriales.
pub struct TextBlock {
    pub path: Path,
    /// Caja tipográfica (no la de tinta), para que el fondo no salte según las letras.
    pub frame: Rect,
}

pub struct Glyphs {
    fonts: Vec<(FontChoice, FontVec)>,
    icons: FontVec,
}

struct Pen<'a> {
    font: &'a FontVec,
    scale: f32,
    builder: PathBuilder,
}

impl<'a> Pen<'a> {
    fn new(font: &'a FontVec, px: f32) -> Self {
        let em = font.units_per_em().unwrap_or(1000.0);
        Self { font, scale: px / em, builder: PathBuilder::new() }
    }
    /// Añade el glifo con el origen en la línea base y devuelve su avance.
    fn glyph(&mut self, c: char, at: Point) -> f32 {
        let id = self.font.glyph_id(c);
        let k = self.scale;
        let map = |p: ab_glyph::Point| (at.x + p.x * k, at.y - p.y * k);
        let mut last = None;
        for curve in self.font.outline(id).map(|o| o.curves).unwrap_or_default() {
            let (from, to) = match &curve {
                OutlineCurve::Line(a, b) => (*a, *b),
                OutlineCurve::Quad(a, _, b) => (*a, *b),
                OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
            };
            if last != Some(from) {
                if last.is_some() {
                    self.builder.close();
                }
                let (x, y) = map(from);
                self.builder.move_to(x, y);
            }
            let (x, y) = map(to);
            match curve {
                OutlineCurve::Line(..) => self.builder.line_to(x, y),
                OutlineCurve::Quad(_, c, _) => {
                    let c = map(c);
                    self.builder.quad_to(c.0, c.1, x, y)
                }
                OutlineCurve::Cubic(_, c, d, _) => {
                    let (c, d) = (map(c), map(d));
                    self.builder.cubic_to(c.0, c.1, d.0, d.1, x, y)
                }
            }
            last = Some(to);
        }
        if last.is_some() {
            self.builder.close();
        }
        self.font.h_advance_unscaled(id) * k
    }
}

impl Glyphs {
    pub fn load() -> Self {
        let load = |f: FontChoice| {
            let font = FontVec::try_from_vec(fonts::bytes(f).into_owned())
                .or_else(|_| FontVec::try_from_vec(epaint_default_fonts::UBUNTU_LIGHT.to_vec()))
                .expect("la fuente incluida es válida");
            (f, font)
        };
        Self {
            fonts: FontChoice::ALL.iter().map(|&f| load(f)).collect(),
            icons: FontVec::try_from_vec(egui_phosphor::Variant::Fill.font_bytes().to_vec())
                .expect("la fuente de iconos incluida es válida"),
        }
    }

    fn font(&self, choice: FontChoice) -> &FontVec {
        let found = self.fonts.iter().find(|(f, _)| *f == choice);
        &found.expect("se cargan todas las variantes").1
    }

    /// `at` es la esquina superior izquierda del bloque.
    pub fn text(&self, choice: FontChoice, text: &str, at: Point, px: f32) -> Option<TextBlock> {
        let font = self.font(choice);
        let mut pen = Pen::new(font, px);
        let ascent = font.ascent_unscaled() * pen.scale;
        let line = (font.height_unscaled() + font.line_gap_unscaled()) * pen.scale;
        let (mut y, mut right, mut lines) = (at.y + ascent, at.x, 0);
        for row in text.lines() {
            let mut x = at.x;
            for c in row.chars() {
                x += pen.glyph(if c == '\t' { ' ' } else { c }, Point::new(x, y));
            }
            right = right.max(x);
            y += line;
            lines += 1;
        }
        let frame = Rect::from_xywh(at.x, at.y, right - at.x, line * lines as f32);
        Some(TextBlock { path: pen.builder.finish()?, frame })
    }

    /// Texto centrado ópticamente: usa la caja de tinta, no la tipográfica.
    pub fn centered_text(&self, text: &str, center: Point, px: f32) -> Option<Path> {
        let mut pen = Pen::new(self.font(FontChoice::Sans), px);
        let mut x = 0.0;
        for c in text.chars() {
            x += pen.glyph(c, Point::new(x, 0.0));
        }
        center_on(pen.builder.finish()?, center)
    }

    pub fn icon(&self, icon: Icon, center: Point, px: f32) -> Option<Path> {
        let mut pen = Pen::new(&self.icons, px);
        pen.glyph(icons::glyph(icon).chars().next()?, Point::default());
        center_on(pen.builder.finish()?, center)
    }
}

/// Contornos encerrados en otro: los huecos de un icono (la marca dentro del círculo).
pub fn holes(path: &Path) -> Option<Path> {
    use tiny_skia::PathSegment as S;
    let mut contours: Vec<PathBuilder> = Vec::new();
    for s in path.segments() {
        if let S::MoveTo(p) = s {
            let mut b = PathBuilder::new();
            b.move_to(p.x, p.y);
            contours.push(b);
            continue;
        }
        let b = contours.last_mut()?;
        match s {
            S::LineTo(p) => b.line_to(p.x, p.y),
            S::QuadTo(c, p) => b.quad_to(c.x, c.y, p.x, p.y),
            S::CubicTo(c, d, p) => b.cubic_to(c.x, c.y, d.x, d.y, p.x, p.y),
            S::Close => b.close(),
            S::MoveTo(_) => {}
        }
    }
    let contours: Vec<Path> = contours.into_iter().filter_map(PathBuilder::finish).collect();
    let inside = |a: tiny_skia::Rect, b: tiny_skia::Rect| {
        a.left() > b.left() && a.top() > b.top() && a.right() < b.right() && a.bottom() < b.bottom()
    };
    let mut out = PathBuilder::new();
    for c in &contours {
        if contours.iter().any(|o| inside(c.bounds(), o.bounds())) {
            out.push_path(c);
        }
    }
    out.finish()
}

fn center_on(path: Path, c: Point) -> Option<Path> {
    let b = path.bounds();
    let (dx, dy) = (c.x - (b.left() + b.right()) / 2.0, c.y - (b.top() + b.bottom()) / 2.0);
    path.transform(tiny_skia::Transform::from_translate(dx, dy))
}
