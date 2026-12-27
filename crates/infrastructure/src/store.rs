use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use bknshot_application::{ImageFormat, ImageStore, PortError, PortResult, Settings};
use bknshot_domain::RasterImage;
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub struct DiskImageStore;

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::Storage(e.to_string())
}

pub(crate) fn unpremultiply(image: &RasterImage) -> Vec<u8> {
    let mut out = image.pixels.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            px[..3].iter_mut().for_each(|c| *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8);
        }
    }
    out
}

pub(crate) fn premultiply(w: u32, h: u32, mut px: Vec<u8>) -> RasterImage {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
    }
    RasterImage::new(w, h, px)
}

pub(crate) fn encode(
    image: &RasterImage,
    format: ImageFormat,
    quality: u8,
    out: impl Write,
) -> PortResult<()> {
    let (w, h) = (image.width, image.height);
    match format {
        ImageFormat::Png => PngEncoder::new(out)
            .write_image(&unpremultiply(image), w, h, ExtendedColorType::Rgba8)
            .map_err(err),
        ImageFormat::Jpeg => {
            // Sin alfa en JPEG: premultiplicado + (255 - a) equivale a componer sobre blanco.
            let rgb: Vec<u8> = image
                .pixels
                .chunks_exact(4)
                .flat_map(|p| [0, 1, 2].map(|c| p[c].saturating_add(255 - p[3])))
                .collect();
            JpegEncoder::new_with_quality(out, quality.clamp(1, 100))
                .write_image(&rgb, w, h, ExtendedColorType::Rgb8)
                .map_err(err)
        }
    }
}

fn file_stem(pattern: &str) -> String {
    // SAFETY: función sin precondiciones que devuelve la hora por valor.
    let t = unsafe { GetLocalTime() };
    let stem = pattern
        .replace("{fecha}", &format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay))
        .replace("{hora}", &format!("{:02}-{:02}-{:02}", t.wHour, t.wMinute, t.wSecond));
    sanitize(&stem)
}

/// Quita lo que Windows no admite en un nombre; también impide salirse de la carpeta.
fn sanitize(stem: &str) -> String {
    let clean: String = stem
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .collect();
    let clean = clean.trim().trim_matches('.').to_owned();
    if clean.is_empty() { "Captura".into() } else { clean }
}

fn write_new(dir: &Path, stem: &str, image: &RasterImage, s: &Settings) -> PortResult<PathBuf> {
    fs::create_dir_all(dir).map_err(err)?;
    let ext = s.format.extension();
    for n in 1..10_000 {
        let name =
            if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let path = dir.join(name);
        // `create_new` es atómico: dos guardados a la vez nunca se pisan.
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => {
                let mut out = BufWriter::new(f);
                encode(image, s.format, s.jpeg_quality, &mut out)?;
                out.flush().map_err(err)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(err(e)),
        }
    }
    Err(err("demasiados archivos con el mismo nombre"))
}

impl ImageStore for DiskImageStore {
    fn save_auto(&self, image: &RasterImage, settings: &Settings) -> PortResult<PathBuf> {
        write_new(&self.directory(settings), &file_stem(&settings.file_pattern), image, settings)
    }

    fn save_to(&self, image: &RasterImage, path: &Path, quality: u8) -> PortResult<()> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        let format =
            if matches!(&*ext, "jpg" | "jpeg") { ImageFormat::Jpeg } else { ImageFormat::Png };
        // Se codifica en memoria: un fallo no deja a medias un archivo que ya existía.
        let mut bytes = Vec::new();
        encode(image, format, quality, &mut bytes)?;
        fs::write(path, bytes).map_err(err)
    }

    fn load(&self, path: &Path) -> PortResult<RasterImage> {
        let img = image::ImageReader::open(path)
            .map_err(err)?
            .with_guessed_format()
            .map_err(err)?
            .decode()
            .map_err(err)?
            .into_rgba8();
        Ok(premultiply(img.width(), img.height(), img.into_raw()))
    }

    fn directory(&self, settings: &Settings) -> PathBuf {
        settings.save_dir.clone().unwrap_or_else(|| {
            let user = directories::UserDirs::new();
            user.and_then(|u| u.picture_dir().map(Path::to_owned)).unwrap_or_default().join("bknshot")
        })
    }

    fn suggested_name(&self, settings: &Settings, format: ImageFormat) -> String {
        format!("{}.{}", file_stem(&settings.file_pattern), format.extension())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bknshot-test-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn png_roundtrip_and_never_overwrites() {
        let dir = temp("png");
        let img = RasterImage::new(2, 1, vec![10, 20, 30, 255, 0, 0, 0, 0]);
        let settings = Settings { save_dir: Some(dir.clone()), ..Default::default() };
        let a = write_new(&dir, "x", &img, &settings).unwrap();
        let b = write_new(&dir, "x", &img, &settings).unwrap();
        assert_ne!(a, b);
        assert_eq!(DiskImageStore.load(&b).unwrap(), img);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn jpeg_flattens_transparency_to_white() {
        let dir = temp("jpg");
        let path = dir.join("x.jpg");
        DiskImageStore.save_to(&RasterImage::transparent(8, 8), &path, 90).unwrap();
        assert!(DiskImageStore.load(&path).unwrap().pixels.iter().all(|&v| v > 250));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_names_cannot_escape_the_folder() {
        assert_eq!(sanitize(r"..\..\a:b"), "-..-a-b");
        assert_eq!(sanitize(" .. "), "Captura");
    }
}
