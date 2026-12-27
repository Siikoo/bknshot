use std::sync::Arc;

use bknshot_application::Sprite;
use bknshot_domain::{Backdrop, Color, RasterImage, Rect};
use tiny_skia::{
    BlendMode, FillRule, GradientStop, LinearGradient, Mask, Paint, Pixmap, PixmapPaint, PixmapRef,
    Point, SpreadMode, Transform,
};

use super::{effects, paint, path};

fn as_ref(image: &RasterImage) -> Option<PixmapRef<'_>> {
    PixmapRef::from_bytes(&image.pixels, image.width, image.height)
}

pub fn spotlight(holes: &[(Rect, f32)], area: &Rect, strength: f32) -> Option<Sprite> {
    let area = area.round();
    let mut pm = Pixmap::new(area.width() as u32, area.height() as u32)?;
    let alpha = 0.3 + 0.55 * (strength / 40.0).clamp(0.0, 1.0);
    pm.fill(tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, alpha)?);
    let clear = Paint { blend_mode: BlendMode::Clear, anti_alias: true, ..Paint::default() };
    let t = Transform::from_translate(-area.min.x, -area.min.y);
    for (hole, corner) in holes {
        if let Some(p) = path::round_rect(hole, *corner) {
            pm.fill_path(&p, &clear, FillRule::Winding, t, None);
        }
    }
    let image = RasterImage::new(pm.width(), pm.height(), pm.take());
    Some(Sprite { x: area.min.x as i32, y: area.min.y as i32, image })
}

pub fn compose(
    base: &RasterImage,
    region: &Rect,
    sprites: &[Arc<Sprite>],
    backdrop: &Backdrop,
) -> Option<RasterImage> {
    let region = region.round().intersect(&base.bounds())?;
    let crop = base.crop(&region)?;
    let size = tiny_skia::IntSize::from_wh(crop.width, crop.height)?;
    let mut shot = Pixmap::from_vec(crop.pixels, size)?;
    let (ox, oy) = (region.min.x as i32, region.min.y as i32);
    for s in sprites {
        shot.draw_pixmap(
            s.x - ox,
            s.y - oy,
            as_ref(&s.image)?,
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    let out = if backdrop.enabled { frame(&shot, backdrop)? } else { shot };
    Some(RasterImage::new(out.width(), out.height(), out.take()))
}

/// Captura con esquinas redondeadas y sombra sobre un degradado.
fn frame(shot: &Pixmap, b: &Backdrop) -> Option<Pixmap> {
    let pad = b.padding.max(0.0).round();
    let (sw, sh) = (shot.width() as f32, shot.height() as f32);
    let mut out = Pixmap::new((sw + pad * 2.0) as u32, (sh + pad * 2.0) as u32)?;
    let full = Rect::from_xywh(0.0, 0.0, out.width() as f32, out.height() as f32);
    let (from, to) = b.fill.stops();
    let stop = |at, c: Color| GradientStop::new(at, tiny_skia::Color::from_rgba8(c.r, c.g, c.b, 255));
    let gradient = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(full.max.x, full.max.y),
        vec![stop(0.0, from), stop(1.0, to)],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    let fill = Paint { shader: gradient, ..Paint::default() };
    let id = Transform::identity();
    out.fill_path(&path::round_rect(&full, 0.0)?, &fill, FillRule::Winding, id, None);

    let card = path::round_rect(&Rect::from_xywh(pad, pad, sw, sh), b.corner)?;
    if b.shadow && pad > 4.0 {
        let mut silhouette = Pixmap::new(out.width(), out.height())?;
        silhouette.fill_path(&card, &paint(Color::INK, 1.0), FillRule::Winding, id, None);
        let radius = (pad * 0.3).clamp(4.0, 24.0);
        let soft = effects::shadow(&silhouette, radius as u32, 0.45, (radius * 0.6) as usize);
        out.draw_pixmap(0, 0, soft.as_ref(), &PixmapPaint::default(), id, None);
    }
    let mut mask = Mask::new(out.width(), out.height())?;
    mask.fill_path(&card, FillRule::Winding, true, id);
    out.draw_pixmap(pad as i32, pad as i32, shot.as_ref(), &PixmapPaint::default(), id, Some(&mask));
    Some(out)
}
