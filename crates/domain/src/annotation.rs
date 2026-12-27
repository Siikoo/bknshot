use crate::{Point, Rect, Side, Style, Tool};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnnotationId(pub u64);

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Pen(Vec<Point>),
    Marker(Vec<Point>),
    Line { from: Point, to: Point },
    /// `bend`: desplazamiento perpendicular del centro como fracción de la longitud.
    Arrow { from: Point, to: Point, bend: f32 },
    Rect(Rect),
    Ellipse(Rect),
    Text { at: Point, text: String },
    Step { center: Point, number: u32 },
    Icon { center: Point },
    Blur(Rect),
    Pixelate(Rect),
    Spotlight(Rect),
}

/// Punto arrastrable de una anotación seleccionada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    From,
    To,
    Bend,
    Side(Side),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub id: AnnotationId,
    pub shape: Shape,
    pub style: Style,
}

/// Punto medio visible de una flecha curvada.
pub fn bend_point(from: Point, to: Point, bend: f32) -> Point {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    from.lerp(to, 0.5).offset(dy * bend, -dx * bend)
}

/// 1 si apunta a la derecha y -1 si apunta a la izquierda.
fn facing(from: Point, to: Point) -> f32 {
    if to.x < from.x { -1.0 } else { 1.0 }
}

fn bend_from_point(from: Point, to: Point, p: Point) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let len2 = dx * dx + dy * dy;
    if len2 < 1.0 {
        return 0.0;
    }
    let mid = from.lerp(to, 0.5);
    let bend = ((p.x - mid.x) * dy - (p.y - mid.y) * dx) / len2;
    // Zona muerta para poder volver a dejarla recta con facilidad.
    if bend.abs() < 0.03 { 0.0 } else { bend.clamp(-1.0, 1.0) }
}

impl Shape {
    /// Forma inicial al empezar a dibujar en `p`. `Select` y `Text` no se dibujan arrastrando.
    pub fn start(tool: Tool, p: Point, style: &Style, next_step: u32) -> Option<Self> {
        let r = Rect { min: p, max: p };
        Some(match tool {
            Tool::Select | Tool::Text => return None,
            Tool::Pen => Self::Pen(vec![p]),
            Tool::Marker => Self::Marker(vec![p]),
            Tool::Line => Self::Line { from: p, to: p },
            Tool::Arrow => Self::Arrow { from: p, to: p, bend: style.arrow.bend },
            Tool::Rect => Self::Rect(r),
            Tool::Ellipse => Self::Ellipse(r),
            Tool::Step => Self::Step { center: p, number: next_step },
            Tool::Icon => Self::Icon { center: p },
            Tool::Blur => Self::Blur(r),
            Tool::Pixelate => Self::Pixelate(r),
            Tool::Spotlight => Self::Spotlight(r),
        })
    }

    /// Actualiza la forma mientras se arrastra desde `origin` hasta `p`.
    pub fn drag_to(&mut self, origin: Point, p: Point, constrain: bool) {
        match self {
            Self::Pen(pts) => {
                if pts.last().is_none_or(|l| l.distance(p) >= 1.5) {
                    pts.push(p);
                }
            }
            Self::Marker(pts) => {
                if constrain {
                    *pts = vec![origin, p.snap_angle(origin)];
                } else if pts.last().is_none_or(|l| l.distance(p) >= 1.5) {
                    pts.push(p);
                }
            }
            Self::Line { to, .. } => *to = if constrain { p.snap_angle(origin) } else { p },
            Self::Arrow { from, to, bend } => {
                let before = facing(*from, *to);
                *to = if constrain { p.snap_angle(origin) } else { p };
                // El arco se abre siempre hacia el mismo lado visual, vaya a izquierda o derecha.
                *bend *= before * facing(*from, *to);
            }
            Self::Rect(r) | Self::Ellipse(r) | Self::Blur(r) | Self::Pixelate(r) | Self::Spotlight(r) => {
                *r = Rect::from_points(origin, if constrain { p.snap_square(origin) } else { p })
            }
            Self::Step { center, .. } | Self::Icon { center } => *center = p,
            Self::Text { at, .. } => *at = p,
        }
    }

    /// Un clic sin arrastre no debe dejar formas invisibles en el documento.
    pub fn is_degenerate(&self) -> bool {
        match self {
            Self::Line { from, to } | Self::Arrow { from, to, .. } => from.distance(*to) < 4.0,
            Self::Rect(r) | Self::Ellipse(r) | Self::Blur(r) | Self::Pixelate(r) | Self::Spotlight(r) => {
                r.width() < 3.0 || r.height() < 3.0
            }
            Self::Text { text, .. } => text.trim().is_empty(),
            _ => false,
        }
    }

    /// Aplica la curvatura del estilo a una flecha ya dibujada.
    pub fn set_bend(&mut self, curvature: f32) {
        if let Self::Arrow { from, to, bend } = self {
            *bend = curvature * facing(*from, *to);
        }
    }

    pub fn tool(&self) -> Tool {
        match self {
            Self::Pen(_) => Tool::Pen,
            Self::Marker(_) => Tool::Marker,
            Self::Line { .. } => Tool::Line,
            Self::Arrow { .. } => Tool::Arrow,
            Self::Rect(_) => Tool::Rect,
            Self::Ellipse(_) => Tool::Ellipse,
            Self::Text { .. } => Tool::Text,
            Self::Step { .. } => Tool::Step,
            Self::Icon { .. } => Tool::Icon,
            Self::Blur(_) => Tool::Blur,
            Self::Pixelate(_) => Tool::Pixelate,
            Self::Spotlight(_) => Tool::Spotlight,
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Self::Pen(pts) | Self::Marker(pts) => {
                pts.iter_mut().for_each(|p| *p = p.offset(dx, dy))
            }
            Self::Line { from, to } | Self::Arrow { from, to, .. } => {
                *from = from.offset(dx, dy);
                *to = to.offset(dx, dy);
            }
            Self::Rect(r) | Self::Ellipse(r) | Self::Blur(r) | Self::Pixelate(r) | Self::Spotlight(r) => {
                *r = r.translate(dx, dy)
            }
            Self::Text { at: p, .. } | Self::Step { center: p, .. } | Self::Icon { center: p } => {
                *p = p.offset(dx, dy)
            }
        }
    }

    pub fn handles(&self) -> Vec<(Handle, Point)> {
        match self {
            Self::Line { from, to } => vec![(Handle::From, *from), (Handle::To, *to)],
            Self::Arrow { from, to, bend } => vec![
                (Handle::From, *from),
                (Handle::To, *to),
                (Handle::Bend, bend_point(*from, *to, *bend)),
            ],
            Self::Rect(r) | Self::Ellipse(r) | Self::Blur(r) | Self::Pixelate(r) | Self::Spotlight(r) => {
                Side::ALL.iter().map(|&s| (Handle::Side(s), r.side_point(s))).collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn drag_handle(&mut self, handle: Handle, p: Point, constrain: bool) {
        match (self, handle) {
            (Self::Line { from, to } | Self::Arrow { from, to, .. }, Handle::From) => {
                *from = if constrain { p.snap_angle(*to) } else { p }
            }
            (Self::Line { from, to } | Self::Arrow { from, to, .. }, Handle::To) => {
                *to = if constrain { p.snap_angle(*from) } else { p }
            }
            (Self::Arrow { from, to, bend }, Handle::Bend) => *bend = bend_from_point(*from, *to, p),
            (
                Self::Rect(r) | Self::Ellipse(r) | Self::Blur(r) | Self::Pixelate(r) | Self::Spotlight(r),
                Handle::Side(s),
            ) => *r = r.drag_side(s, p),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bend_handle_roundtrips() {
        let (a, b) = (Point::new(10.0, 20.0), Point::new(210.0, 120.0));
        let mut s = Shape::Arrow { from: a, to: b, bend: 0.0 };
        s.drag_handle(Handle::Bend, bend_point(a, b, 0.4), false);
        let Shape::Arrow { bend, .. } = s else { unreachable!() };
        assert!((bend - 0.4).abs() < 1e-4);
    }

    #[test]
    fn arrows_bulge_upwards_in_both_directions() {
        let a = Point::new(100.0, 100.0);
        for x in [0.0, 200.0] {
            let mut style = Style::default();
            style.arrow.bend = 0.2;
            let mut s = Shape::start(Tool::Arrow, a, &style, 1).unwrap();
            // Pasa por el otro lado antes de llegar: el signo no debe acumularse.
            for x in [200.0, 0.0, x] {
                s.drag_to(a, Point::new(x, 100.0), false);
            }
            let Shape::Arrow { from, to, bend } = s else { unreachable!() };
            assert!(bend_point(from, to, bend).y < 90.0);
        }
    }

    #[test]
    fn click_without_drag_is_degenerate_except_stamps() {
        let p = Point::new(5.0, 5.0);
        for &t in Tool::ALL {
            let Some(s) = Shape::start(t, p, &Style::default(), 1) else { continue };
            let stamp = matches!(t, Tool::Pen | Tool::Marker | Tool::Step | Tool::Icon);
            assert_eq!(s.is_degenerate(), !stamp, "{t:?}");
            assert_eq!(s.tool(), t);
        }
    }
}
