use std::path::{Path, PathBuf};
use std::sync::Arc;

use bknshot_domain::RasterImage;

use crate::ports::*;
use crate::settings::Settings;

/// Qué se puede hacer con una captura terminada. Todo ocurre en este equipo.
pub struct CaptureActions {
    pub capturer: Arc<dyn ScreenCapturer>,
    pub clipboard: Arc<dyn Clipboard>,
    pub store: Arc<dyn ImageStore>,
    pub recognizer: Arc<dyn TextRecognizer>,
    pub printer: Arc<dyn Printer>,
}

impl CaptureActions {
    pub fn copy(&self, image: &RasterImage) -> PortResult<()> {
        self.clipboard.set_image(image)
    }

    pub fn quick_save(&self, image: &RasterImage, settings: &Settings) -> PortResult<PathBuf> {
        let path = self.store.save_auto(image, settings)?;
        self.copy_after_save(image, settings);
        Ok(path)
    }

    pub fn save_as(&self, image: &RasterImage, path: &Path, settings: &Settings) -> PortResult<()> {
        self.store.save_to(image, path, settings.jpeg_quality)?;
        self.copy_after_save(image, settings);
        Ok(())
    }

    /// El archivo ya está a salvo: si el portapapeles falla, no se da por fallido el guardado.
    fn copy_after_save(&self, image: &RasterImage, settings: &Settings) {
        if settings.copy_on_save {
            let _ = self.clipboard.set_image(image);
        }
    }

    pub fn save_full_screen(&self, settings: &Settings) -> PortResult<PathBuf> {
        let screen = self.capturer.capture_active_monitor()?;
        self.quick_save(&screen.image, settings)
    }

    /// Reconoce el texto y lo deja en el portapapeles. Cadena vacía: no había texto.
    pub fn extract_text(&self, image: &RasterImage) -> PortResult<String> {
        let text = self.recognizer.recognize(image)?;
        if !text.trim().is_empty() {
            self.clipboard.set_text(&text)?;
        }
        Ok(text)
    }

    pub fn print(&self, image: &RasterImage) -> PortResult<()> {
        self.printer.print(image)
    }
}
