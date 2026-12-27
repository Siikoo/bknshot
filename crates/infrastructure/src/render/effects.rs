use bknshot_domain::RasterImage;
use tiny_skia::Pixmap;

/// Media móvil sobre una línea de `C` canales entrelazados, repitiendo los bordes.
fn box_line<const C: usize>(src: &[u8], dst: &mut [u8], radius: usize) {
    let n = src.len() / C;
    let window = (2 * radius + 1) as u32;
    for c in 0..C {
        let at = |i: isize| src[i.clamp(0, n as isize - 1) as usize * C + c] as u32;
        let r = radius as isize;
        let mut sum: u32 = (-r..=r).map(at).sum();
        for i in 0..n {
            dst[i * C + c] = ((sum + window / 2) / window) as u8;
            sum = sum + at(i as isize + r + 1) - at(i as isize - r);
        }
    }
}

fn transpose<const C: usize>(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0; src.len()];
    // Por bloques: recorrer columnas enteras de una imagen grande agota la caché.
    const B: usize = 32;
    for by in (0..h).step_by(B) {
        for bx in (0..w).step_by(B) {
            for y in by..(by + B).min(h) {
                for x in bx..(bx + B).min(w) {
                    let (s, d) = ((y * w + x) * C, (x * h + y) * C);
                    out[d..d + C].copy_from_slice(&src[s..s + C]);
                }
            }
        }
    }
    out
}

fn box_blur<const C: usize>(buf: Vec<u8>, w: usize, h: usize, radius: usize, passes: usize) -> Vec<u8> {
    let run = |mut a: Vec<u8>, w: usize| {
        let mut b = vec![0; a.len()];
        for _ in 0..passes {
            for (s, d) in a.chunks_exact(w * C).zip(b.chunks_exact_mut(w * C)) {
                box_line::<C>(s, d, radius);
            }
            std::mem::swap(&mut a, &mut b);
        }
        a
    };
    let rows = run(buf, w);
    let columns = run(transpose::<C>(&rows, w, h), h);
    transpose::<C>(&columns, h, w)
}

/// Tres pasadas de caja se aproximan a un desenfoque gaussiano.
pub fn blur(image: &mut RasterImage, radius: u32) {
    let (w, h) = (image.width as usize, image.height as usize);
    image.pixels = box_blur::<4>(std::mem::take(&mut image.pixels), w, h, radius as usize, 3);
}

/// Bloques con el color medio de su zona.
pub fn pixelate(image: &mut RasterImage, block: u32) {
    let (w, h, b) = (image.width as usize, image.height as usize, block.max(2) as usize);
    for by in (0..h).step_by(b) {
        for bx in (0..w).step_by(b) {
            let (ex, ey) = ((bx + b).min(w), (by + b).min(h));
            let mut sum = [0u32; 4];
            for y in by..ey {
                for px in image.pixels[(y * w + bx) * 4..(y * w + ex) * 4].chunks_exact(4) {
                    (0..4).for_each(|c| sum[c] += px[c] as u32);
                }
            }
            let count = ((ex - bx) * (ey - by)) as u32;
            let avg = sum.map(|s| (s / count) as u8);
            for y in by..ey {
                for px in image.pixels[(y * w + bx) * 4..(y * w + ex) * 4].chunks_exact_mut(4) {
                    px.copy_from_slice(&avg);
                }
            }
        }
    }
}

/// Sombra negra a partir de la silueta de `src`, desplazada hacia abajo.
pub fn shadow(src: &Pixmap, radius: u32, strength: f32, offset: usize) -> Pixmap {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let alpha: Vec<u8> = src.data().iter().skip(3).step_by(4).copied().collect();
    let soft = box_blur::<1>(alpha, w, h, radius as usize, 2);
    let mut out = Pixmap::new(src.width(), src.height()).expect("mismo tamaño que el origen");
    // Negro premultiplicado: solo hay que escribir el alfa.
    for (dst, &a) in out.data_mut()[(offset * w * 4).min(w * h * 4)..].chunks_exact_mut(4).zip(&soft) {
        dst[3] = (a as f32 * strength) as u8;
    }
    out
}
