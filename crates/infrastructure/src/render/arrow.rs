//! Geometría de las flechas: cuerpo × punta × cola, rectas o curvadas.

use bknshot_domain::annotation::bend_point;
use bknshot_domain::*;

use super::{Ink, path};

/// Curva cuadrática muestreada con longitud acumulada.
struct Spine {
    pts: Vec<Point>,
    at: Vec<f32>,
}

impl Spine {
    fn new(from: Point, to: Point, bend: f32) -> Self {
        let mid = bend_point(from, to, bend);
        // El control se aleja el doble para que la curva pase por el tirador.
        let c = Point::new(2.0 * mid.x - (from.x + to.x) / 2.0, 2.0 * mid.y - (from.y + to.y) / 2.0);
        let n = if bend == 0.0 { 24 } else { 64 };
        let pts: Vec<Point> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                from.lerp(c, t).lerp(c.lerp(to, t), t)
            })
            .collect();
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        Self { pts, at }
    }
    fn len(&self) -> f32 {
        self.at[self.at.len() - 1]
    }
    fn point(&self, d: f32) -> Point {
        let d = d.clamp(0.0, self.len());
        let i = self.at.partition_point(|&a| a < d).clamp(1, self.pts.len() - 1);
        let span = (self.at[i] - self.at[i - 1]).max(1e-4);
        self.pts[i - 1].lerp(self.pts[i], (d - self.at[i - 1]) / span)
    }
    /// Tramo entre dos distancias.
    fn slice(&self, a: f32, b: f32) -> Vec<Point> {
        let n = 48;
        (0..=n).map(|i| self.point(a + (b - a) * i as f32 / n as f32)).collect()
    }
}

fn unit(a: Point, b: Point) -> Point {
    let d = a.distance(b).max(1e-4);
    Point::new((b.x - a.x) / d, (b.y - a.y) / d)
}

/// Coordenadas locales de una punta: `along` hacia atrás desde el extremo, `side` lateral.
fn local(tip: Point, dir: Point, along: f32, side: f32) -> Point {
    Point::new(
        tip.x - dir.x * along - dir.y * side,
        tip.y - dir.y * along + dir.x * side,
    )
}

/// Longitud que la punta ocupa sobre el cuerpo.
fn tip_length(tip: ArrowTip, width: f32, scale: f32) -> f32 {
    let base = width * 2.2 + 9.0;
    scale
        * match tip {
            ArrowTip::Swept => base * 1.35,
            ArrowTip::Round => base * 1.3,
            ArrowTip::Triangle | ArrowTip::Open => base * 1.1,
            ArrowTip::Circle | ArrowTip::Diamond => base * 0.8,
            ArrowTip::Bar | ArrowTip::None => 0.0,
        }
}

/// Dónde debe terminar el cuerpo para no asomar por la punta.
fn body_inset(tip: ArrowTip, len: f32, width: f32) -> f32 {
    match tip {
        ArrowTip::Swept => len * 0.7,
        ArrowTip::Triangle | ArrowTip::Round => len * 0.75,
        ArrowTip::Circle | ArrowTip::Diamond => len * 0.5,
        ArrowTip::Bar => width / 2.0,
        ArrowTip::Open | ArrowTip::None => 0.0,
    }
}

/// Polígono con las esquinas redondeadas en un radio `r`.
fn soft(pts: &[Point], r: f32, color: Color) -> Vec<Ink> {
    let Some(p) = path::polyline(pts, true) else { return Vec::new() };
    vec![Ink::fill(p.clone(), color), Ink::solid(p, color, r * 2.0)]
}

fn tip_inks(kind: ArrowTip, tip: Point, dir: Point, len: f32, s: &Style) -> Vec<Ink> {
    let l = |along: f32, side: f32| local(tip, dir, along, side);
    let half = len * 0.5;
    let r = len * 0.08;
    let line = |pts: &[Point]| {
        path::polyline(pts, false).map(|p| Ink::solid(p, s.color, s.width)).into_iter().collect()
    };
    match kind {
        ArrowTip::None => Vec::new(),
        ArrowTip::Round => {
            let r = len * 0.17;
            let side = half * 1.12 - r;
            soft(&[l(r * 1.3, 0.0), l(len - r, side), l(len - r, -side)], r, s.color)
        }
        ArrowTip::Swept => {
            let side = half * 0.92;
            soft(&[l(r, 0.0), l(len, side), l(len * 0.76, 0.0), l(len, -side)], r, s.color)
        }
        ArrowTip::Triangle => {
            soft(&[l(r, 0.0), l(len, half * 1.05), l(len, -half * 1.05)], r, s.color)
        }
        ArrowTip::Diamond => {
            let side = half * 0.85;
            soft(&[l(r, 0.0), l(half, side), l(len, 0.0), l(half, -side)], r, s.color)
        }
        ArrowTip::Circle => {
            let c = l(half, 0.0);
            path::ellipse(&Rect::from_points(c.offset(-half, -half), c.offset(half, half)))
                .map(|p| Ink::fill(p, s.color))
                .into_iter()
                .collect()
        }
        ArrowTip::Open => line(&[l(len * 0.8, len * 0.62), l(0.0, 0.0), l(len * 0.8, -len * 0.62)]),
        ArrowTip::Bar => {
            let half = (s.width * 1.6 + 6.0) * s.arrow.head_scale;
            line(&[l(0.0, half), l(0.0, -half)])
        }
    }
}

/// Cinta de ancho variable alrededor de `pts`.
fn ribbon(pts: &[Point], width: impl Fn(f32) -> f32) -> Vec<Point> {
    let n = pts.len() - 1;
    let side = |sign: f32| {
        let width = &width;
        move |i: usize| {
            let dir = unit(pts[i.saturating_sub(1)], pts[(i + 1).min(n)]);
            local(pts[i], dir, 0.0, sign * width(i as f32 / n as f32) / 2.0)
        }
    };
    (0..=n).map(side(1.0)).chain((0..=n).rev().map(side(-1.0))).collect()
}

/// Ruido determinista: la flecha no "tiembla" al volver a dibujarla.
fn noise(seed: u64, i: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    (x % 2000) as f32 / 1000.0 - 1.0
}

/// Desvía el trazo con una ondulación suave, como hecha a pulso.
fn wobble(pts: &[Point], amount: f32, seed: u64) -> Vec<Point> {
    let n = pts.len() - 1;
    let knots = 5;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * knots as f32;
            let k = t.floor();
            let f = (t - k) * (t - k) * (3.0 - 2.0 * (t - k));
            let off = noise(seed, k as u64) * (1.0 - f) + noise(seed, k as u64 + 1) * f;
            let dir = unit(pts[i.saturating_sub(1)], pts[(i + 1).min(n)]);
            local(pts[i], dir, 0.0, off * amount)
        })
        .collect()
}

pub(super) fn inks(from: Point, to: Point, bend: f32, s: &Style, seed: u64) -> Vec<Ink> {
    let spine = Spine::new(from, to, bend);
    let total = spine.len();
    if total < 1.0 {
        return Vec::new();
    }
    let a = &s.arrow;
    if a.body == ArrowBody::Block {
        return block(&spine, s);
    }
    // En flechas cortas las puntas encogen en proporción.
    let (mut head, mut tail) = (
        tip_length(a.head, s.width, a.head_scale),
        tip_length(a.tail, s.width, a.head_scale),
    );
    let fit = (total * 0.85 / (head + tail).max(1.0)).min(1.0);
    head *= fit;
    tail *= fit;

    let start = body_inset(a.tail, tail, s.width);
    let end = total - body_inset(a.head, head, s.width);
    let body = spine.slice(start, end.max(start + 0.5));
    let stroke = |pts: &[Point], width| {
        path::polyline(pts, false).map(|path| Ink::Stroke { path, color: s.color, width, line: s.line })
    };
    let mut out = Vec::new();
    match a.body {
        // Un cuerpo afilado no admite guiones; con ellos se usa ancho uniforme.
        ArrowBody::Tapered if s.line == LineStyle::Solid && a.tail == ArrowTip::None => {
            let ribbon = ribbon(&body, |t| s.width * (0.22 + 0.98 * t));
            out.extend(path::polyline(&ribbon, true).map(|p| Ink::fill(p, s.color)));
        }
        ArrowBody::Sketch => {
            let amount = (total * 0.012).clamp(1.0, 6.0);
            out.extend(stroke(&wobble(&body, amount, seed), s.width));
            out.extend(stroke(&wobble(&body, amount, seed + 77), s.width * 0.6));
        }
        _ => out.extend(stroke(&body, s.width)),
    }
    let head_dir = unit(spine.point(total - head.max(4.0)), to);
    let tail_dir = unit(spine.point(tail.max(4.0)), from);
    out.extend(tip_inks(a.head, to, head_dir, head, s));
    out.extend(tip_inks(a.tail, from, tail_dir, tail, s));
    out
}

/// Flecha maciza de una sola pieza.
fn block(spine: &Spine, s: &Style) -> Vec<Ink> {
    let total = spine.len();
    // Contorno grueso del mismo color: redondea todas las esquinas, también las de la cola.
    let round = s.width * 1.1 + 4.0;
    let body_w = s.width * 1.5 + 1.0;
    let head = ((s.width * 3.2 + 12.0) * s.arrow.head_scale).min(total * 0.6);
    let half = (body_w * 0.95 + 4.0) * s.arrow.head_scale.max(0.8);
    let (start, end) = (round / 2.0, total - round / 2.0);
    let body = spine.slice(start, (end - head).max(start + 0.5));
    let mut outline = ribbon(&body, |_| body_w);
    let n = body.len();
    let tip = spine.point(end);
    let dir = unit(spine.point(end - head), tip);
    // La punta se inserta entre los dos lados del cuerpo.
    outline.splice(
        n..n,
        [local(tip, dir, head, half), tip, local(tip, dir, head, -half)],
    );
    let Some(path) = path::polyline(&outline, true) else { return Vec::new() };
    let round = Ink::solid(path.clone(), s.color, round);
    vec![Ink::fill(path, s.color), round]
}
