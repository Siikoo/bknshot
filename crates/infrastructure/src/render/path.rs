use bknshot_domain::{Point, Rect};
use tiny_skia::{Path, PathBuilder};

pub fn polyline(pts: &[Point], close: bool) -> Option<Path> {
    let (first, rest) = pts.split_first()?;
    let mut b = PathBuilder::new();
    b.move_to(first.x, first.y);
    rest.iter().for_each(|p| b.line_to(p.x, p.y));
    if close {
        b.close();
    }
    b.finish()
}

/// Curva suave que pasa por los puntos medios del trazo a mano alzada.
pub fn smooth(pts: &[Point]) -> Option<Path> {
    let (&first, &last) = (pts.first()?, pts.last()?);
    let mut b = PathBuilder::new();
    b.move_to(first.x, first.y);
    if pts.len() < 3 {
        // Un toque suelto deja un punto visible.
        let end = if first == last { last.offset(0.1, 0.0) } else { last };
        b.line_to(end.x, end.y);
        return b.finish();
    }
    for w in pts[1..].windows(2) {
        let mid = w[0].lerp(w[1], 0.5);
        b.quad_to(w[0].x, w[0].y, mid.x, mid.y);
    }
    b.line_to(last.x, last.y);
    b.finish()
}

fn skia(r: &Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y)
        .filter(|r| r.width() > 0.0 && r.height() > 0.0)
}

pub fn ellipse(r: &Rect) -> Option<Path> {
    PathBuilder::from_oval(skia(r)?)
}

pub fn round_rect(r: &Rect, corner: f32) -> Option<Path> {
    let rect = skia(r)?;
    let c = corner.min(r.width() / 2.0).min(r.height() / 2.0);
    if c < 0.5 {
        return Some(PathBuilder::from_rect(rect));
    }
    // Distancia de control que aproxima un cuarto de círculo.
    let k = c * 0.447_715;
    let (l, t, rr, bb) = (r.min.x, r.min.y, r.max.x, r.max.y);
    let mut b = PathBuilder::new();
    b.move_to(l + c, t);
    b.line_to(rr - c, t);
    b.cubic_to(rr - k, t, rr, t + k, rr, t + c);
    b.line_to(rr, bb - c);
    b.cubic_to(rr, bb - k, rr - k, bb, rr - c, bb);
    b.line_to(l + c, bb);
    b.cubic_to(l + k, bb, l, bb - k, l, bb - c);
    b.line_to(l, t + c);
    b.cubic_to(l, t + k, l + k, t, l + c, t);
    b.close();
    b.finish()
}
