//! Genera el logotipo y el icono del ejecutable a partir de `assets/logo.jpg`.

use image::ExtendedColorType::Rgba8;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::imageops::{FilterType, crop_imm, overlay, resize};
use image::{Rgba, RgbaImage};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Vuelve transparente el fondo blanco unido al borde; los blancos interiores se conservan.
fn cut_out(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let white = |p: &Rgba<u8>| p.0[3] > 0 && p.0[..3].iter().all(|&c| c > 225);
    let mut queue: Vec<(u32, u32)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).collect();
    queue.extend((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
    let clear = Rgba([0; 4]);
    while let Some((x, y)) = queue.pop() {
        if !white(img.get_pixel(x, y)) {
            continue;
        }
        img.put_pixel(x, y, clear);
        queue.extend([(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)]
            .into_iter().filter(|&(x, y)| x < w && y < h));
    }
    // Se quita también el filo, que mezcla el dibujo con el blanco de fondo.
    for _ in 0..3 {
        let old = img.clone();
        for (x, y, p) in img.enumerate_pixels_mut() {
            let near = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
            if near.iter().any(|&(x, y)| x < w && y < h && old.get_pixel(x, y).0[3] == 0) {
                *p = clear;
            }
        }
    }
}

/// Reduce con alfa premultiplicado: así los bordes no toman el color de lo transparente.
fn shrink(img: &RgbaImage, size: u32) -> RgbaImage {
    let mut img = img.clone();
    img.pixels_mut().for_each(|p| {
        let a = p.0[3] as u32;
        p.0[..3].iter_mut().for_each(|c| *c = (*c as u32 * a / 255) as u8);
    });
    let mut out = resize(&img, size, size, FilterType::Lanczos3);
    out.pixels_mut().for_each(|p| {
        let a = (p.0[3] as u32).max(1);
        p.0[..3].iter_mut().for_each(|c| *c = (*c as u32 * 255 / a).min(255) as u8);
    });
    out
}

/// Recorte cuadrado centrado sobre una zona del dibujo.
fn square(img: &RgbaImage, (x, y, w, h): (u32, u32, u32, u32)) -> RgbaImage {
    let side = w.max(h);
    let mut out = RgbaImage::new(side, side);
    let part = crop_imm(img, x, y, w, h).to_image();
    overlay(&mut out, &part, ((side - w) / 2).into(), ((side - h) / 2).into());
    out
}

fn main() {
    let mut art = image::open(format!("{ROOT}/crates/app/assets/logo.jpg")).unwrap().into_rgba8();
    cut_out(&mut art);
    let whole = square(&art, (290, 535, 1370, 975));
    // En tamaños pequeños no cabe todo: se acerca a la cara.
    let face = square(&art, (850, 535, 810, 960));

    let logo = shrink(&whole, 256);
    logo.save(format!("{ROOT}/crates/infrastructure/assets/logo.png")).unwrap();
    let frames: Vec<_> = [16, 24, 32, 48, 64, 128, 256]
        .map(|s| {
            let img = shrink(if s < 48 { &face } else { &whole }, s);
            IcoFrame::as_png(&img, s, s, Rgba8).unwrap()
        })
        .into();
    let file = std::fs::File::create(format!("{ROOT}/crates/app/assets/bknshot.ico")).unwrap();
    IcoEncoder::new(file).encode_images(&frames).unwrap();
}
