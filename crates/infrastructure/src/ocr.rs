use bknshot_application::{PortError, PortResult, TextRecognizer};
use bknshot_domain::RasterImage;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;

/// OCR integrado en Windows: funciona sin conexión con los idiomas instalados.
pub struct WindowsRecognizer;

impl TextRecognizer for WindowsRecognizer {
    fn recognize(&self, image: &RasterImage) -> PortResult<String> {
        let run = || -> windows::core::Result<String> {
            let image = prepare(image, OcrEngine::MaxImageDimension()?);
            let buffer = CryptographicBuffer::CreateFromByteArray(&image.pixels)?;
            let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
                &buffer,
                BitmapPixelFormat::Rgba8,
                image.width as i32,
                image.height as i32,
            )?;
            let bitmap = SoftwareBitmap::Convert(&bitmap, BitmapPixelFormat::Bgra8)?;
            let result = OcrEngine::TryCreateFromUserProfileLanguages()?
                .RecognizeAsync(&bitmap)?
                .join()?;
            let mut lines = Vec::new();
            for line in result.Lines()? {
                lines.push(line.Text()?.to_string_lossy());
            }
            Ok(lines.join("\n"))
        };
        run().map_err(|e| PortError::Recognition(e.message().to_string()))
    }
}

/// El texto pequeño de pantalla se reconoce mucho mejor ampliado al doble.
fn prepare(image: &RasterImage, max: u32) -> RasterImage {
    let longest = image.width.max(image.height);
    if longest * 2 <= max {
        return resize(image, image.width * 2, image.height * 2);
    }
    if longest > max {
        let k = max as f32 / longest as f32;
        let fit = |v: u32| ((v as f32 * k) as u32).max(1);
        return resize(image, fit(image.width), fit(image.height));
    }
    image.clone()
}

fn resize(image: &RasterImage, w: u32, h: u32) -> RasterImage {
    let buffer = ::image::RgbaImage::from_raw(image.width, image.height, image.pixels.clone())
        .expect("RasterImage garantiza el tamaño");
    let out = ::image::imageops::resize(&buffer, w, h, ::image::imageops::FilterType::Triangle);
    RasterImage::new(w, h, out.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SkiaRenderer;
    use bknshot_application::AnnotationRenderer;
    use bknshot_domain::*;
    use std::sync::Arc;

    #[test]
    fn reads_text_we_draw() {
        let base = RasterImage::new(420, 90, vec![255; 420 * 90 * 4]);
        let shape = Shape::Text { at: Point::new(20.0, 20.0), text: "Captura local 2026".into() };
        let style = Style { color: Color::INK, shadow: false, ..Style::default() };
        let r = SkiaRenderer::default();
        let s = r.render(&Annotation { id: AnnotationId(1), shape, style }, &base).unwrap();
        let img = r.compose(&base, &base.bounds(), &[Arc::new(s)], &Backdrop::default()).unwrap();
        match WindowsRecognizer.recognize(&img) {
            Ok(text) => assert!(text.contains("local 2026"), "{text:?}"),
            Err(e) => eprintln!("sin motor OCR en este equipo: {e}"),
        }
    }
}
