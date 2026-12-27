use super::*;

fn white(w: u32, h: u32) -> RasterImage {
    RasterImage::new(w, h, vec![255; (w * h * 4) as usize])
}
fn noise(w: u32, h: u32) -> RasterImage {
    let px = (0..w * h).flat_map(|i| {
        let v = (i.wrapping_mul(2_654_435_761) >> 24) as u8;
        [v, v, v, 255]
    });
    RasterImage::new(w, h, px.collect())
}
fn annotation(shape: Shape, style: Style) -> Annotation {
    Annotation { id: AnnotationId(1), shape, style }
}
fn flat() -> Style {
    Style { shadow: false, ..Style::default() }
}
fn alpha_at(s: &Sprite, x: i32, y: i32) -> u8 {
    s.image.pixel(x - s.x, y - s.y).map_or(0, |p| p[3])
}

#[test]
fn every_arrow_combination_touches_both_ends() {
    let r = SkiaRenderer::default();
    let base = white(300, 200);
    let (from, to) = (Point::new(40.0, 150.0), Point::new(250.0, 40.0));
    for &body in ArrowBody::ALL {
        for &head in ArrowTip::ALL {
            for bend in [-0.4, 0.0, 0.4] {
                let arrow = ArrowStyle { body, head, tail: head, bend, ..Default::default() };
                let a = annotation(Shape::Arrow { from, to, bend }, Style { arrow, ..flat() });
                let s = r.render(&a, &base).expect("la flecha se dibuja");
                let near = |p: Point| {
                    (-7..=7).any(|dx| {
                        (-7..=7).any(|dy| alpha_at(&s, p.x as i32 + dx, p.y as i32 + dy) > 128)
                    })
                };
                assert!(near(from) && near(to), "{body:?} {head:?} {bend}");
            }
        }
    }
}

#[test]
fn every_icon_and_font_has_ink() {
    let r = SkiaRenderer::default();
    let base = white(200, 200);
    for &icon in Icon::ALL {
        let shape = Shape::Icon { center: Point::new(100.0, 100.0) };
        let s = r.render(&annotation(shape, Style { icon, ..flat() }), &base).unwrap();
        let ink = s.image.pixels.iter().skip(3).step_by(4).filter(|a| **a > 200).count();
        assert!(ink > 100, "{icon:?}: {ink}");
    }
    for &font in FontChoice::ALL {
        let shape = Shape::Text { at: Point::new(20.0, 20.0), text: "Ñandú\nágil".into() };
        assert!(r.render(&annotation(shape, Style { font, ..flat() }), &base).is_some());
    }
}

#[test]
fn hollow_rect_is_transparent_inside() {
    let a = annotation(Shape::Rect(Rect::from_xywh(20.0, 20.0, 100.0, 60.0)), flat());
    let s = SkiaRenderer::default().render(&a, &white(200, 200)).unwrap();
    assert_eq!(alpha_at(&s, 70, 50), 0);
    assert_eq!(alpha_at(&s, 70, 20), 255);
}

#[test]
fn blur_and_pixelate_destroy_detail_only_inside() {
    let base = noise(120, 80);
    let r = SkiaRenderer::default();
    let area = Rect::from_xywh(30.0, 20.0, 40.0, 40.0);
    let spread = |i: &RasterImage| {
        let v: Vec<f32> = i.pixels.iter().step_by(4).map(|&v| v as f32).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    };
    let before = spread(&base.crop(&area).unwrap());
    for shape in [Shape::Blur(area), Shape::Pixelate(area)] {
        let s = r.render(&annotation(shape, flat()), &base).unwrap();
        assert_eq!((s.x, s.y, s.image.width, s.image.height), (30, 20, 40, 40));
        assert!(spread(&s.image) < before * 0.25);
    }
}

#[test]
fn overlapping_spotlights_stay_lit() {
    let holes =
        [(Rect::from_xywh(10.0, 10.0, 30.0, 30.0), 0.0), (Rect::from_xywh(30.0, 30.0, 30.0, 30.0), 0.0)];
    let s = SkiaRenderer::default()
        .render_spotlight(&holes, &Rect::from_xywh(0.0, 0.0, 100.0, 100.0), 20.0)
        .unwrap();
    assert_eq!(alpha_at(&s, 35, 35), 0);
    assert_eq!(alpha_at(&s, 15, 15), 0);
    assert!(alpha_at(&s, 90, 90) > 100);
}

#[test]
fn compose_places_sprites_relative_to_region_and_adds_backdrop() {
    let r = SkiaRenderer::default();
    let base = white(200, 200);
    let region = Rect::from_xywh(50.0, 50.0, 80.0, 60.0);
    let fill = Style { fill: Fill::Solid, color: Color::rgb(200, 0, 0), corner: 0.0, ..flat() };
    let a = annotation(Shape::Rect(Rect::from_xywh(60.0, 60.0, 20.0, 20.0)), fill);
    let sprite = Arc::new(r.render(&a, &base).unwrap());
    let plain = r.compose(&base, &region, std::slice::from_ref(&sprite), &Backdrop::default()).unwrap();
    assert_eq!((plain.width, plain.height), (80, 60));
    assert_eq!(plain.pixel(20, 20), Some([200, 0, 0, 255]));
    assert_eq!(plain.pixel(70, 50), Some([255; 4]));
    let b = Backdrop { enabled: true, padding: 30.0, ..Default::default() };
    let framed = r.compose(&base, &region, &[sprite], &b).unwrap();
    assert_eq!((framed.width, framed.height), (140, 120));
    assert_eq!(framed.pixel(50, 50), Some([200, 0, 0, 255]));
}

/// Un gesto a pantalla completa debe caber en un fotograma holgado.
#[test]
fn big_shapes_render_fast_enough() {
    let r = SkiaRenderer::default();
    let base = noise(1920, 1080);
    let a = annotation(Shape::Rect(Rect::from_xywh(10.0, 10.0, 1900.0, 1060.0)), Style::default());
    r.render(&a, &base);
    let t = std::time::Instant::now();
    r.render(&a, &base);
    let took = t.elapsed();
    println!("marco 1900x1060 con sombra: {took:?}");
    assert!(took.as_millis() < 250, "{took:?}");
}
