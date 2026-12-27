use serde::{Deserialize, Serialize};

/// Punto en píxeles físicos de la imagen base.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }
    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self::new(self.x + (other.x - self.x) * t, self.y + (other.y - self.y) * t)
    }

    /// Ajusta `self` para que el segmento desde `from` caiga en múltiplos de 45°.
    pub fn snap_angle(self, from: Self) -> Self {
        let step = std::f32::consts::FRAC_PI_4;
        let len = from.distance(self);
        let angle = ((self.y - from.y).atan2(self.x - from.x) / step).round() * step;
        from.offset(len * angle.cos(), len * angle.sin())
    }

    /// Ajusta `self` para que el rectángulo con esquina en `from` sea cuadrado.
    pub fn snap_square(self, from: Self) -> Self {
        let side = (self.x - from.x).abs().max((self.y - from.y).abs());
        from.offset(side.copysign(self.x - from.x), side.copysign(self.y - from.y))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min: Point,
    pub max: Point,
}

/// Los ocho tiradores de un rectángulo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Side {
    pub const ALL: [Side; 8] = [
        Side::TopLeft,
        Side::Top,
        Side::TopRight,
        Side::Right,
        Side::BottomRight,
        Side::Bottom,
        Side::BottomLeft,
        Side::Left,
    ];
}

impl Rect {
    /// Rectángulo normalizado a partir de dos esquinas cualesquiera.
    pub fn from_points(a: Point, b: Point) -> Self {
        Self {
            min: Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: Point::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }
    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::from_points(Point::new(x, y), Point::new(x + w, y + h))
    }
    pub fn bounding(points: &[Point]) -> Self {
        let mut it = points.iter();
        let Some(&first) = it.next() else { return Self::default() };
        it.fold(Self { min: first, max: first }, |r, p| Self {
            min: Point::new(r.min.x.min(p.x), r.min.y.min(p.y)),
            max: Point::new(r.max.x.max(p.x), r.max.y.max(p.y)),
        })
    }
    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }
    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }
    pub fn center(&self) -> Point {
        self.min.lerp(self.max, 0.5)
    }
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    /// Punto del rectángulo más cercano a `p`.
    pub fn clamp(&self, p: Point) -> Point {
        Point::new(p.x.clamp(self.min.x, self.max.x), p.y.clamp(self.min.y, self.max.y))
    }
    pub fn expand(&self, by: f32) -> Self {
        Self { min: self.min.offset(-by, -by), max: self.max.offset(by, by) }
    }
    pub fn translate(&self, dx: f32, dy: f32) -> Self {
        Self { min: self.min.offset(dx, dy), max: self.max.offset(dx, dy) }
    }
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let min = Point::new(self.min.x.max(other.min.x), self.min.y.max(other.min.y));
        let max = Point::new(self.max.x.min(other.max.x), self.max.y.min(other.max.y));
        (max.x > min.x && max.y > min.y).then_some(Self { min, max })
    }
    /// Redondea a píxeles enteros.
    pub fn round(&self) -> Self {
        Self {
            min: Point::new(self.min.x.round(), self.min.y.round()),
            max: Point::new(self.max.x.round(), self.max.y.round()),
        }
    }
    /// Desplaza el rectángulo lo justo para que quepa en `bounds`, sin cambiar su tamaño.
    pub fn keep_inside(&self, bounds: &Self) -> Self {
        let dx = (bounds.min.x - self.min.x).max(0.0) + (bounds.max.x - self.max.x).min(0.0);
        let dy = (bounds.min.y - self.min.y).max(0.0) + (bounds.max.y - self.max.y).min(0.0);
        self.translate(dx, dy)
    }
    pub fn side_point(&self, side: Side) -> Point {
        let c = self.center();
        let (l, t, r, b) = (self.min.x, self.min.y, self.max.x, self.max.y);
        match side {
            Side::TopLeft => Point::new(l, t),
            Side::Top => Point::new(c.x, t),
            Side::TopRight => Point::new(r, t),
            Side::Right => Point::new(r, c.y),
            Side::BottomRight => Point::new(r, b),
            Side::Bottom => Point::new(c.x, b),
            Side::BottomLeft => Point::new(l, b),
            Side::Left => Point::new(l, c.y),
        }
    }
    /// Mueve un tirador; si cruza el lado opuesto, el rectángulo se voltea.
    pub fn drag_side(&self, side: Side, p: Point) -> Self {
        let (mut a, mut b) = (self.min, self.max);
        use Side::*;
        if matches!(side, TopLeft | Left | BottomLeft) {
            a.x = p.x;
        }
        if matches!(side, TopRight | Right | BottomRight) {
            b.x = p.x;
        }
        if matches!(side, TopLeft | Top | TopRight) {
            a.y = p.y;
        }
        if matches!(side, BottomLeft | Bottom | BottomRight) {
            b.y = p.y;
        }
        Self::from_points(a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_snaps_to_45_degrees_keeping_length() {
        let p = Point::new(100.0, 8.0).snap_angle(Point::default());
        assert!(p.y.abs() < 1e-3 && (p.x - 100.32).abs() < 0.1);
    }

    #[test]
    fn square_snap_keeps_direction() {
        assert_eq!(Point::new(-10.0, 4.0).snap_square(Point::default()), Point::new(-10.0, 10.0));
    }

    #[test]
    fn dragging_past_opposite_side_flips() {
        let r = Rect::from_xywh(10.0, 10.0, 20.0, 20.0).drag_side(Side::Left, Point::new(50.0, 0.0));
        assert_eq!(r, Rect::from_xywh(30.0, 10.0, 20.0, 20.0));
    }

    #[test]
    fn keep_inside_preserves_size() {
        let b = Rect::from_xywh(0.0, 0.0, 100.0, 100.0);
        let r = Rect::from_xywh(90.0, -5.0, 20.0, 20.0).keep_inside(&b);
        assert_eq!(r, Rect::from_xywh(80.0, 0.0, 20.0, 20.0));
    }
}
